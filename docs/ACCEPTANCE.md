# Mistaka 验收清单与验证摘要

验证日期：2026-11-28。全部编译类验证使用 `--release`。

## 账号体系与学期管理（M5）

- `002_accounts_terms.sql`：`accounts` / `terms` / `meta` 表，`mistakes` 增加 `account_id` / `term_id`；历史数据迁移到默认账号「我的错题本」与默认学期「2026 秋季学期」。
- 作用域在 `SqliteRepo` 内持有并从 `meta` 恢复；错题 CRUD、复习状态、日志、统计、导出全部带账号+学期过滤，避免串号。
- core 用例：`current_context` / `create_account` / `rename_account` / `delete_account` / `terms_of` / `create_term` / `update_term` / `delete_term` / `switch_context`。双端桥接同步暴露。
- UI：顶栏与侧栏显示当前账号/学期；设置页可切换账号、切换/新建/编辑/删除学期、新增/删除账号。切换后自动刷新全部业务数据。
- 定位说明：本地多账号档案，无网络认证；删除当前账号或当前学期被 core 明确拒绝。
- 新增集成测试 `accounts_and_terms_isolate_data`，验证跨账号/跨学期数据隔离与 CRUD。

## UI 重设计（依据 `错题管理软件UI原型.html`）

- 设计系统原样移植：浅/深双主题（`data-theme` + localStorage）、深色侧栏、顶栏面包屑与全局搜索、SVG 图标精灵、卡片/按钮/chip/星级/进度条/抽屉/toast 组件类。
- 五个视图按原型重做：今日复习（4 KPI + 进度 + 题目卡 + 四档判分 + 右侧队列）、错题本（筛选 + 知识点标签 + 表格 + 分页 + 详情抽屉含重做历史时间线）、录入（双栏表单 + 实时预览）、统计（纯 SVG 条形/环形/薄弱 Top5/趋势图）、设置（四宫格）。
- 原型的 mock 数据全部替换为真实 Tauri 数据：新增 `list_briefs` / `get_detail` 命令与 core `briefs()` / `detail()` 用例；统计、SRS 判分仍来自 Rust core。
- 移除 Naive UI 与 ECharts 依赖，主包从 ~336 kB 降到 ~114 kB。
- `vue-tsc --noEmit` + `vite build` + `npm run tauri:build` 全通过，MSI/NSIS 安装包重新产出。

| 里程碑 | 交付 | 状态 | 验证证据 |
| --- | --- | --- | --- |
| M0 内核 | core + infra-sqlite + CLI | ✅ | `cargo test --release`：core 9 项（SRS / 统计 / 导出）+ infra 4 项（迁移幂等、全链路、级联删除、备份）；CLI 实跑建题→due→判分→CSV 导出 |
| M1 PC 主流程 | Tauri 2 + Vue3 五页面 | ✅ | `cargo build --release -p mistaka-desktop` 通过；`npm run build`（vue-tsc + vite）通过；14 个 command 注册 |
| M2 闭环 | SRS 全状态 / 统计 / 导出 | ✅ | 连续状态机单测；`StatsDto` 聚合测试；FFI 契约测试验证 `due_at` 与错误码 |
| M3 移动端 | UniFFI + Jetpack Compose 五页面 | ✅ | 按 `错题管理软件移动端UI原型.html` 完成今日复习/错题本/录入/统计/我的五页；Kotlin 绑定从 release 宿主 DLL 重新生成，覆盖 `context`/`list_briefs`/`detail` 等新 API；`./gradlew :app:assembleRelease` BUILD SUCCESSFUL，APK 内含三 ABI `libmistaka_ffi.so` |
| M4 打磨 | 打印 / 备份 / 空态错误态 / 通知 | ✅ | `print.css` 自测版隐藏答案；SQLite Online Backup API；前端空态与错误提示；启动本地通知 |

## 移动端 UI 重设计（Jetpack Compose）

- 依据 `错题管理软件移动端UI原型.html` 提取完整设计令牌：浅/深两套语义色、18dp 卡片圆角、chip / star / grade-btn 组件、底部 Tab + 中央 FAB、判分时沉浸式底栏、BottomSheet 详情、Toast。
- 五个页面：`TodayScreen`（进度环/队列横滑/翻面/四档判分）、`BookScreen`（搜索筛选/详情 BottomSheet/收藏/去复习/编辑）、`InboxScreen`（三步录入、附件拍照与相册、实时预览、编辑复用）、`StatsScreen`（区间切换、KPI、学科条形、错因环形、薄弱 Top5、掌握率趋势、导出备份）、`MeScreen`（账号/学期管理、复习策略、外观、数据与隐私、关于）。
- 数据层：`AppViewModel` 统一在 `Dispatchers.IO` 调用 `mistaka-core`；serde snake_case JSON 用 `kotlinx.serialization` 映射；UniFFI `ReviewStateRecord` 转成同语义 DTO；不引入任何 mock 业务数据。
- 账号与学期切换复用 `context()` / `switch_context()`，切换后全量刷新；主题、字号、复习策略用 `SharedPreferences` 持久化。
- 所有 FFI 调用不进 UI 线程；时间跨边界只用 Unix 秒 / RFC3339。

## Android release 签名

- `apps/android/keystore/mistaka-release.jks`：JKS / RSA 2048 / SHA256withRSA，别名 `mistaka`，有效期 10950 天（30 年）。
- `apps/android/keystore.properties`：`storeFile` / `storePassword` / `keyAlias` / `keyPassword`，由 `app/build.gradle.kts` 读取并配置 `signingConfigs.release`。
- 两个文件均不进版本库（`.gitignore`）；丢失后无法用同一身份更新已安装应用，务必离线备份。
- `./gradlew :app:assembleRelease` 产出 `app-release.apk`；`apksigner verify` 已确认 v2 签名有效，证书 SHA-256 在验收记录中。

## OCR O0：契约与存储

- 依据 `错题管理软件OCR功能设计文档.md` 完成 O0：core `ocr.rs` 定义 `OcrPayload` / `OcrBlock` / `MistakeDraft` / `DraftField` / `FormulaSlot` / `OcrWarning` 与纯函数 `parse_to_draft()`；无 OCR 库、无图像库、无 IO、无时钟依赖。
- 字段口径：去除题号/页码、软换行合并、解析段落切分；`my_answer` / `correct_answer` 在任何置信度下都留空；低置信度不预填；公式插入 `$□$` 占位（可直接进入二维编辑器）；学科/标签只给 hint。
- 错误模型追加 `OcrEngineUnavailable` / `ImageDecodeFailed` / `OcrLowConfidence` / `OcrModelNotPacked` / `OcrCancelled`，Tauri 与 UniFFI 均映射为稳定错误码。
- infra 迁移 `003_ocr.sql` 建立 `ocr_runs` + 索引（user_version 3），只追加不覆盖，删错题时随附件级联清理；`export_json()` 改为 `{ mistakes, ocr_runs }` 完整快照。
- 桥接层：`parse_ocr_draft` / `append_ocr_run` 同时出现在 Tauri command 与 UniFFI；Kotlin 绑定已重新生成。桌面 `ocrApi` 封装已就绪，但 OCR 引擎 UI（O2/O3）尚未实现。
- 验证：`cargo fmt --check` + `cargo clippy --workspace --all-targets --release -- -D warnings` + `cargo test --release --workspace`（23 passed）+ `npm run build` + `./gradlew :app:assembleRelease` 全绿。OCR 专项测试含 6 个 core 解析器用例、1 个 SQLite 追加/级联用例、1 个 FFI/core 逐字节一致性用例。

## OCR O1：PC 引擎 spike

- `mistaka-bridge-tauri` 新增 `ocr_engine_pc` 与 feature `ocr-ocrs`：默认 feature 不编译 OCR，`ocr_image` / `rerun_ocr` 返回 `OcrEngineUnavailable`；显式开启后使用纯 Rust `ocrs-cjk 0.1.0` + RTen/ONNX。
- 已放弃 Tesseract：`tesseract-rs 0.4.2` 的 `build-tesseract` 在 build.rs 里联网下载 Leptonica/Tesseract/tessdata，不满足 G4。官方 ocrs 只支持拉丁字母，中文用 `ocrs-cjk` fork + PaddleOCR PP-OCRv5 模型。
- 模型由 `scripts/download-ocr-models.sh` 本地预置到 `apps/desktop/src-tauri/resources/models/`（detection + recognition + alphabet），`tauri.conf.json` 映射到运行时 `models/`；文件不提交，构建期零下载，缺失时返回 `OCR_MODEL_NOT_PACKED`。字典从官方 `PaddlePaddle/PP-OCRv5_server_rec/config.json` 用 Python 标准库 `json` 提取，不依赖 pyyaml；**必须追加末尾 ASCII 空格**：PP-OCRv5 字典 18383 项 + 空格 = ocrs-cjk alphabet 18384 字符，再加 CTC blank 才等于模型 18385 输出类。少这个空格时模型能初始化，但一识别就报维度不匹配。
- 预处理参数按 §10.1 写入 spike：`decode_and_downscale` 解码为 RGB，长边 > 2000 时 Lanczos3 降采样；原图不覆盖。EXIF 旋正待 O4。
- 命令纪律：`ocr_image` 只接收 `attachment_id` / `lang`；core 从 DB 取 `rel_path`，`spawn_blocking` 内完成解码与识别，返回 OcrPayload JSON，不写库。`rerun_ocr` 另写一条 `ocr_runs`，不覆盖旧记录。
- CI：`workflow_dispatch` 的 `enable_ocr` 默认开启，仓库 Variables 可设 `ENABLE_OCR=false` 显式关闭；三个桌面 job 默认先跑 `scripts/download-ocr-models.sh`，再用 `npm run tauri:build -- --features ocr-ocrs`。模型下载脚本对 huggingface.co 增加 hf-mirror.com 回退；本地开发用 `npm run tauri:build:ocr` / `npm run tauri:dev:ocr`。启用 OCR 的 Release tag 追加 `-ocr` 后缀。
- 验证：默认 feature 的 `cargo fmt --check` + `cargo clippy --workspace --all-targets --release -- -D warnings` 通过；`cargo test --release --workspace` 24 passed；`npm run build` 通过。
- `ocr-ocrs` feature 的 Rust/ONNX 代码编译通过后，仍需在本机跑 `bash scripts/download-ocr-models.sh` 并用 golden 图集验证中文召回；未完成前 O1 尚未达到「中文识别跑通」的完整验收。

## 公式软键盘

- 桌面与 Android 均提供 35 个 LaTeX 片段，分组为「常用 / 关系 / 希腊」：根式（含 n 次方根）、分式、上下标、自动缩放括号、矩阵、求和、积分、极限、关系符、希腊字母。
- 片段契约双端一致：插入时若不在 `$...$` 内自动包裹；自动选中第一个 `□` 占位符；「下一个空位」循环跳转。桌面提供 KaTeX 实时预览，Android 录入预览沿用文本展示。
- 作用域：题目名称、题干、我的答案、正确答案、解析/反思；不写入 core，不改变 FFI 契约。
- 验证：`npm run build`、`./gradlew :app:assembleRelease`、35/35 片段 parity 检查、`cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`（24 passed）全部通过。

## 二维公式编辑

- 桌面与 Android 题干录入均提供「二维编辑 / LaTeX 源码」切换，默认二维编辑。
- 轻量 AST 覆盖 `\frac`、`\sqrt`、`\sqrt[n]`、上下标、`\left...\right` 括号/绝对值、`pmatrix` 矩阵、`\sum/\int/\lim` 大型运算符；均渲染为带独立输入槽位的二维控件，节点可嵌套。编辑结果仍序列化为 `$...$` LaTeX，core/FFI 契约不变。
- 未识别的 LaTeX 退化为文本节点；源码模式可粘贴复杂公式，切回二维后已解析部分自动变成结构化控件。
- 验证：AST 10 个公式样例 + 7 个软键盘模板的解析/序列化往返 0 失败；`npm run build`、`./gradlew :app:assembleRelease`、`cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`（27 passed）通过。

## KaTeX 题干预览

- 录入区是 LaTeX 源码 `textarea`，不可直接渲染；题干输入框下方新增「学生看到的效果」实时预览卡片，明确区分源码与最终效果。
- 预览时把公式里的录入占位符 `□` 转换为 `\square`，避免 KaTeX 对 Unicode 字符的警告；复习卡、错题详情和草稿预览均启用该转换。
- 验证：`npm run build`、`cargo fmt --all -- --check`、`cargo test --release --workspace`（27 passed）通过。

## M5 FSRS-like 影子模式

- core 新增 `fsrs.rs`：指数遗忘曲线 `R = exp(-elapsed / stability)`、稳定性/难度更新与 `schedule_shadow`；**默认排期仍为 `srs::schedule`(SM-2 简化变体)**，影子算法绝不改写 `due_at` / `phase` / `ease_factor`。
- `006_fsrs_shadow.sql` 持久化 `fsrs_stability / fsrs_difficulty / fsrs_retrievability / fsrs_interval_days / fsrs_repetitions / fsrs_lapses`，迁移幂等。
- `shadow_compare` 回放当前账号学期的全部复习日志，输出 Brier、目标保留率下的高把握正确率、实际正确率与建议；仅当样本充分且校准稳定时才建议评估切换。
- 桌面设置页与 Android 统计页展示影子模式对比指标与算法说明。
- 验证：FSRS 单测、影子持久化与历史回放集成测试、release 全量验证通过。

## M4 纯个人学期报告与 PDF

- 产品定位明确为**纯个人本地版**:报告只统计当前账号+学期自己的数据,不含班级对比、百分位、教师端或跨用户排名。
- core 新增 `report.rs` 与 `PersonalReport` DTO:总览、学科/错因分布、薄弱知识点 Top 10、每周趋势、个人复习建议。
- 桌面通过原生保存对话框选择路径,由 `printpdf` 在 Tauri 主进程生成中文 PDF(自动查找系统 CJK 字体,可用 `MISTAKA_PDF_FONT` 覆盖);Android 统计页展示个人学期报告摘要。
- 验证:个人报告单测、中文 PDF 生成测试(设置 `MISTAKA_PDF_FONT` 时实际落盘)、release 全量验证通过。

## M3 导入与去重

- 导出 JSON 快照升级为 `schema_version: 1`，包含 `mistakes`、`ocr_runs`、`knowledge_points`；旧版无版本号快照按 v1 兼容读取。
- core 新增 `import` 模块：标题+题干归一化（数学片段走 `norm_latex`）、字符二元组 Jaccard 相似度、精确/疑似重复判定；支持 JSON/CSV 解析与 `skip` / `merge` / `replace` 冲突策略。
- 导入应用按名称/父节点映射知识点到当前账号学期，复用已有节点；`merge` 只补空字段并合并标签/知识点，`replace` 用导入内容覆盖。
- 桌面设置页支持选择 JSON/CSV → 预览重复候选 → 选择策略 → 应用；Android 设置页提供导入入口并展示最近导入摘要（默认 merge），同时修复原"恢复数据"误调 `exportJson()` 的问题。
- 验证：core 去重与 CSV 解析单测、SQLite 导入集成测试（预览/跳过/合并/替换/新增）通过；release 全量验证通过。
- 边界：JSON/CSV 导入恢复错题与知识点树，不恢复图片字节、复习日志与 OCR 运行记录；完整数据库级恢复仍需另行实现。

## M2 知识点树

- schema 迁移 `005_knowledge_points.sql`：`knowledge_points` 按账号/学期隔离,`parent_id` 级联删除；`mistake_knowledge_points` 关联错题；旧平铺 tag 自动迁移为根知识点并关联原错题。
- `Mistake` / `MistakeInput` 新增 `knowledge_point_ids`；`MistakeFilter` 新增 `knowledge_point_id`；core 提供知识点 CRUD、循环父节点检测、错题关联与按掌握率排序的薄弱点统计。
- 桌面/Android 录入页均支持树形选择与管理,错题本可按知识点筛选,统计页展示薄弱知识点 Top 10。
- 验证：知识点树集成测试（迁移、父子、循环检测、筛选、统计、级联删除）通过；release 全量验证通过。

## M1 客观判分

- `drafftink-contracts` 新增 `answer_judge`：数值（分数/小数/百分比/单位）、LaTeX（归一 + 数值等价）、文本（全角/标点/大小写归一）三类判定，纯函数、零 IO。
- core 新增 `judge_answer` 与 `submit_review_with_source`；`review_logs` 迁移 `004_answer_judge.sql` 增加 `grade_source`，默认 `self` 保持历史数据兼容。
- 桌面/Android 揭示答案后显示客观判定建议；用户最终掌握程度仍可自评，与客观判定不一致时记录 `overridden`。
- 验证：contracts release 56 passed；workspace `cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`、`npm run build`、Android `:app:assembleRelease` 通过。

## OCR UI 与 Android ML Kit（O2/O3）

- 桌面录入页新增 OCR 三态骨架：识别中（可取消，无前端硬超时）、校对态（字段置信度徽标 + `needs_review` 黄框 + OCR 原文对照）、失败态（保留原图与手动录入）；识别前先调 `ocr_self_check`，缺引擎/缺模型直接显示可操作提示，而不是误报超时。`ocr_pending_image` 命令识别尚未保存的内存图片，只返回 payload、不写库。
- Android 使用 bundled `text-recognition-chinese`（不声明 INTERNET、不依赖 Play 服务下载）+ `ChineseTextRecognizerOptions` + EXIF 旋正；拍照申请 CAMERA、相册走 Photo Picker；识别在 `Dispatchers.IO`，组装 `OcrPayload` JSON 调 `core.parseOcrDraft`。
- 两端 OCR 只预填题干/题目名称/解析；`my_answer` / `correct_answer` 任何置信度都留空；公式位统一为 `$□$`，可直接进入二维公式编辑器。
- Android 识别加 30 秒超时与请求序号，取消识别后旧结果不会回填；桌面取消同样按请求序号丢弃旧结果。
- 验证：`npm run build`、Android `:app:assembleRelease`、`cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`（30 passed）通过；`cargo check -p mistaka-desktop --release --features ocr-ocrs` 通过；`cargo test -p mistaka-bridge-tauri --release --features ocr-ocrs packed_models_initialize` 通过。

## LaTeX 归一化契约

- `latex_norm::norm_latex` 的唯一 Rust 实现位于工作目录上层的统一 `drafftink-contracts` crate，逐条对齐 WSL `mistaka_dataset/tools/latex_norm.py` v3 稳定版；正则用 `once_cell` 预编译，纯函数无 IO。本仓库通过 `drafftink-contracts = { path = "../drafftink-contracts" }` 引用，不再保留本地副本。
- `FormulaSlot` 契约已存在于 `mistaka-core::ocr`，按方案说明跳过 `formula_slot.rs`。
- `bridge-tauri` 暴露 `normalize_latex` 命令，前端 `api.normalizeLatex(latex)` 可调用；无需 AppState。
- 验证：统一 `drafftink-contracts` crate `cargo test --release` 27 passed；`scripts/check-latex-norm-parity.py` 19 条样例输出逐行对比 0 失败；`cargo fmt --check`、`cargo clippy --all-targets --release -- -D warnings`（统一 crate）、`cargo clippy --workspace --all-targets --release -- -D warnings`（本仓库）、`cargo test --release --workspace`（30 passed）、`npm run build` 通过。
- 3075 条评测回归：统一 `latex_norm.py` 后 EM=46.24%、ED=0.0713、ED<0.1=75.7%、err=0；`pred_raw` 与历史缓存逐字节一致，说明旧基线 47.25% 来自已删除的 eval 内置 norm，不是模型或环境漂移。WSL `BASELINE.md` 已将 46.24% 记为当前基线并保留历史记录。

## GitCode 镜像发布

- Release job 在 GitHub Release 完成后，把同一 commit/tag 推送到 GitCode 镜像，并在 GitCode 创建 Release、上传全部安装包/APK 资产。
- 默认仓库：`git@gitcode.com:gcw_NQzkwjK0/drafftink-mistakes.git`；可用仓库变量 `GITCODE_REPO_URL` / `GITCODE_BRANCH` / `GITCODE_API_BASE` 覆盖。
- 认证：优先使用 `GITCODE_SSH_KEY` 走 SSH；未提供时用 `GITCODE_TOKEN` 走 HTTPS。创建 Release 与上传资产始终需要 `GITCODE_TOKEN`（GitCode v5 API，`access_token` 查询参数）。密钥只从 GitHub Secrets 读取。
- 脚本：`scripts/push-gitcode-tag.sh`、`scripts/publish-gitcode-release.py`；资产筛选后缀 `.apk/.appimage/.deb/.dmg/.exe/.msi/.rpm/.tar.gz/.zip`，已存在资产会跳过。
- 验证：workflow YAML 解析、两个脚本语法、SSH/HTTPS URL 解析、资产发现、本地模拟 GitCode API 的创建 Release + 两个资产 PUT 上传均通过，且 token 未出现在输出中。

## GitHub Actions CI / Release

- Release job 现在同步发布到 GitCode 镜像 `https://gitcode.com/gcw_NQzkwjK0/drafftink-mistakes.git`：同一个 tag 先 push 到镜像，再调用 GitCode v5 API 创建/复用 Release 并上传产物。
- 需要仓库 Secret `GITCODE_TOKEN`（GitCode 用户访问令牌，具备仓库写权限）。可选 Variables：`GITCODE_REPO_URL`、`GITCODE_API_BASE`。token 只经环境变量与 HTTP 参数传递，不落到产物或日志。
- `nightly` 通道映射 GitCode `pre`，`stable` 映射 `latest`；Release tag 与 GitHub 保持一致，格式为 `nightly-YYMMDD-N` / `stable-YYMMDD-N`，不再带 `-ocr` 后缀。

- `.github/workflows/ci.yml`：push 到 `main`/`master`、PR 与手动触发；`rust` + Linux / Windows 桌面端 + Android 全部按 release 验证；macOS 从 `.github/workflows/macos.yml` 单独手动触发。
- 桌面端分平台产物：Linux 出 `deb` / `rpm` / `AppImage`；macOS 出 `dmg` + `.app`；Windows 出 NSIS `exe` + `msi`。
- 仅手动 `workflow_dispatch` 会发布；push 与 PR 只构建不发布。
- 版本号格式：`<channel>-<YYMMDD>-<SEQ>`，例如 `nightly-261222-1`。`SEQ` 每天从 1 开始，同一天多次发布递增；nightly 为 prerelease，stable 为正式版。
- 自定义：手动触发时必须选择 `channel`（nightly/stable）；不再使用 `base_version`、commit 标记或仓库变量选择通道。
- Release 由 `softprops/action-gh-release` 创建，上传 `exe / msi / deb / rpm / dmg / AppImage / apk`。
- 曾尝试额外产出 Flatpak，但已按用户要求取消，移除 `scripts/build-flatpak.sh`、`packaging/flatpak/` 及对应 CI/发布步骤。
- `rust` job：`cargo fmt --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`、`cargo test --release --workspace`、CLI release 冒烟。
- `android` job：JDK 17 + Rust Android targets + cargo-ndk，执行 `scripts/build-android.sh`（按宿主平台选择 UniFFI 元数据库），上传 release APK。
- `rust` job 也必须安装 Tauri 的 Linux 系统依赖（`pkg-config` / `libglib2.0-dev` / `libwebkit2gtk-4.1-dev` 等）：`--workspace` 会连 `bridge-tauri`、`src-tauri` 一起 clippy，缺库时 `gobject-sys` / `glib-sys` 的 pkg-config 探测会直接失败。
- 根 `Cargo.toml` 为 `mistaka-bridge-ffi` 关闭 release `strip`：UniFFI 元数据是 `#[no_mangle] pub static UNIFFI_META_*`，strip 会从动态符号表删掉，Linux 宿主 `.so` 因此报 `No UniFFI metadata found`。
- `bundle.icon` 同时列出 `icons/icon.ico`、`icons/icon.icns`、`icons/icon.png`（1024×1024 正方形）：只有 `.ico` 时 AppImage 找不到正方形图标，macOS 则报 `No matching IconType`。`.icns` 由 128/256/512/1024 四种 PNG 条目组成。
- `workspace.package.license` 已由所有成员 crate 以 `license.workspace = true` 继承，消除 manifest 警告。
- APK 签名凭证不进仓库：本机运行 `bash scripts/print-ci-secrets.sh`，把输出分别存为 Repository Secrets `MISTAKA_KEYSTORE_BASE64`、`MISTAKA_KEYSTORE_PROPERTIES_B64`。CI 还原后用 `apksigner verify` 验签；发布运行（push main/master 或手动触发）缺少这两个 Secret 会直接失败，避免发布未签名 APK，PR 验证仍可继续。
- RPM 签名：Tauri 不会自动签 RPM。若要签名，额外配置 Secrets `RPM_GPG_PRIVATE_KEY`（armored 私钥的 base64，或直接粘贴 armored 文本）、`RPM_GPG_NAME`（签名者 UID）、`RPM_GPG_PASSPHRASE`（可为空）；CI 自动识别两种密钥格式，通过 `gpg-agent` loopback pinentry 缓存口令，用 `rpmsign --addsign`（新版 `--key-id`，旧版 `%_gpg_name`）签名；验证前在临时 rpm DB 中 `rpm --import` 签名者公钥，再 `rpm --checksig`，否则会误报 `SIGNATURES NOT OK`。新版 rpm 已无 `--passphrase-file` 选项。未配置则 RPM 保持未签名并在日志中给出 notice。
- 生成 base64（Git Bash）：`base64 -w0 apps/android/keystore/mistaka-release.jks`；PowerShell：`[Convert]::ToBase64String([IO.File]::ReadAllBytes("apps\android\keystore\mistaka-release.jks"))`。

## 静态检查

- `cargo fmt --all -- --check`：通过
- `cargo clippy --workspace --all-targets --release -- -D warnings`：通过
- `cargo test --release`：15 passed / 0 failed（core 9 + infra 5 + FFI 契约 1）
- 前端 `npm run build`：通过（已移除 ECharts / Naive UI，主包约 114 kB）

## 运行

```bash
# CLI 冒烟
./target/release/mistaka-cli --data-dir ./mistaka-data init
./target/release/mistaka-cli --data-dir ./mistaka-data create --subject math --title "解方程" --stem "2x+1=5" --tags 代数
./target/release/mistaka-cli --data-dir ./mistaka-data due

# 桌面开发（先起 Vite，再起 Tauri）
cd apps/desktop && npm run dev
cargo tauri dev --config apps/desktop/src-tauri/tauri.conf.json

# Android 全链路（NDK + cargo-ndk + 本地 Gradle）
bash scripts/build-android.sh
```

## 已知边界

- Android release 产物为已签名 `app-release.apk`（v2 scheme，证书别名 `mistaka`）。签名密钥位于 `apps/android/keystore/mistaka-release.jks`，密码与别名在 `apps/android/keystore.properties`；两者均已加入 `.gitignore`，换机器构建需自行备份并恢复。
- 移动端已覆盖五页与真实 FFI 数据链路；拍照/相册附件通过 `ByteArray` 传入 `add_image()`，导出写入应用私有 `filesDir/exports`，未接入系统分享面板。
- Android 定时提醒（WorkManager）未实现；桌面端仅启动时提醒。
- 统计「本学期」区间用 `context.term.start_date` 推算；错题本「今天到期」是宿主侧时间视图过滤，其余筛选由 core 完成。
- 设计文档附录的待评审项按 `docs/architecture.md` 的本期答案执行。
