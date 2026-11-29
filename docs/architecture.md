# Mistaka 工程实现说明

本文件记录相对 `../错题管理软件设计文档.md` 的落地决策与偏差，作为评审门禁的补充。

## 分层与依赖

```
apps/desktop (Tauri + Vue) ─→ bridge-tauri ─┐
apps/android (Kotlin)      ─→ bridge-ffi   ─┼→ core ←─ infra-sqlite
crates/cli (M0 冒烟)       ─────────────────┘
```

- `core` 只依赖 std / serde / chrono / uuid / thiserror / tracing / serde_json；无 rusqlite、tauri、jni。
- `infra-sqlite` 实现 core 的 `MistakeRepo` / `AttachmentStore`；迁移脚本只属于 infra。
- 桥接层只做 DTO 透传、UUID 解析、错误映射与阻塞调度；不写 SQL、不写复习规则。
- 所有路径由宿主传入：`AppState::open(app_data_dir)` / `AppCore::open(db_path, data_dir)`。core 不猜平台路径。

## 实现决策（含理由）

| 议题 | 决策 | 理由 |
| --- | --- | --- |
| 依赖版本 | tauri 2.12.7 / rusqlite 0.43 / uniffi 0.33 | 设计文档中的 0.32 / 0.29 已过时；统一用当前稳定版，`rusqlite` 开启 `bundled + backup` |
| 统计的 SQL 位置 | infra 做原始投影 `StatsRaw`，core 做排序、TopN、百分比 | core 不能依赖 rusqlite；口径仍只在 core 一份，两端结果一致 |
| 时间注入 | `Clock` 放在 `ports.rs`，`FakeClock` 公开 | SRS 单测与跨端 fixture 共用同一时钟，避免 `sleep` |
| `set_starred` | Port 增加 `now: DateTime<Utc>` 参数 | 时间戳必须来自注入时钟，不能让 infra 自己调 `Utc::now()`，否则假时钟测试失真 |
| 导出 CSV | 学科/错因列写中文 label，JSON 保持 snake_case wire value | 导出给人看；JSON 保持机器可读 |
| 备份 | `SqliteRepo::backup_to()` 使用 SQLite Online Backup API | 直接 `fs::copy` 在 WAL 模式下可能拿到不一致快照；目标已存在时拒绝覆盖 |
| 桌面附件读取 | WebView `<input type="file">` 读字节 + command 回传 | 避免为读任意用户图片给 Tauri `fs` 通配权限；dialog 只用于保存路径 |
| 桌面提醒 | 启动时由前端检查权限并调用 notification 插件 | 不做常驻后台服务；由于只传 due 数量，逻辑仍在 core |
| Android JVM target | Java/Kotlin 统一 17 | 否则 AGP 8.3 下 Java 1.8 与 Kotlin 21 冲突，Kotlin 编译失败 |
| Kotlin 绑定生成 | `android = true` + Android 版 JNA（`jna:5.17.0@aar`） | 默认 JVM 绑定依赖 `sun.misc.Unsafe`，Android 不可用；Android cleaner 用 `SystemCleaner` |
| 绑定元数据来源 | 从宿主 DLL 生成绑定，不从交叉编译的 `.so` | `cargo ndk` 的 release `.so` 被 strip，无 UniFFI 元数据；元数据与 ABI 无关 |
| Tauri command 位置 | 收在 `bridge-tauri::commands` 子模块，main.rs 用完整路径注册 | Tauri 2 对 pub command 会 `#[macro_export]`；Rust 1.99 下在 crate 根定义会被判为宏重复定义 |
| Tauri 参数命名 | 不写 `rename_all` | Tauri 2 command 参数默认即 camelCase（已在 `tauri-macros` 源码确认），显式标注反而易误导 |
| command 调度 | `tauri::async_runtime::spawn_blocking` | SQLite 同步 I/O 不阻塞异步运行时 |
| 错误边界 | `AppError` 直接作为 command / FFI 错误类型 | serde adjacent tag 产出 `{code,message}`；FFI 侧由 UniFFI 映射 |
| 移动端架构 | 单 `AppViewModel` + `StateFlow`，UI 全部无状态(composable 局部状态除外) | FFI 是同步阻塞；集中到 `Dispatchers.IO` 可避免每个页面重复线程处理，并保证切账号后全量刷新一致 |
| JSON DTO 命名 | serde snake_case 原样映射，`@SerialName` 只在 Kotlin 侧改名 | core 的 serde 未配置 `rename_all = camelCase`；Kotlin 自己造驼峰会解析失败 |
| `ReviewStateRecord` | 不经 JSON，写 `toJsonState()` 做形态转换 | UniFFI 已生成强类型 Record；重复走 serde 反而多一次序列化 |
| 图标依赖 | 只用 `material-icons-core`，自绘 Canvas 图表 | 原型图标是自定义 SVG；不引入体积巨大的 `material-icons-extended` |
| 拍照临时文件 | `FileProvider` + `cache-path`，选中后立刻读 `ByteArray` | core 只接收字节和相对路径，不猜 Android 沙盒；临时文件不进 blobs/ |
| Release 发布 | `v*` tag 触发 `release` job，汇总多平台 artifact 后由 `softprops/action-gh-release` 创建 | 保持 CI 分支构建与发布解耦；release job 单独授予 `contents: write` |

## 跨端用例契约（唯一真相）

| 用例 | Tauri command | UniFFI 方法 | core |
| --- | --- | --- | --- |
| 今日待复习 | `list_due` | `listDue(now)` | `AppCore::list_due()` |
| 新建/编辑 | `create_mistake` / `update_mistake` | `createMistake(json)` | `AppCore::create()` / `update()` |
| 提交重做 | `submit_review` | `submitReview(id, grade, ms)` | `srs::schedule()` + `MistakeRepo::append_review()` |
| 统计 | `get_stats` | `stats(from, to)` | `stats::aggregate()` |
| 导出/备份 | `export_data` / `export_to` / `backup_db` | `exportJson()` | `export::*` + infra backup |

新增功能若 core 没有对应方法，说明业务逻辑漏进了 UI 层，评审应打回。

| OCR 增量 | 实现位置 | 理由 |
| --- | --- | --- |
| PC OCR 引擎 | `mistaka-bridge-tauri::ocr_engine_pc` + `ocr-ocrs` feature；默认 feature 不编译 OCR | `ocrs-cjk 0.1.0` 是纯 Rust + RTen/ONNX 的 CJK 分支，无 C++ 依赖；模型文件由 `scripts/download-ocr-models.sh` 本地预置到 `resources/models/`，构建期零下载，断网 CI 默认 feature 可构建 |
| PC 命令 | `ocr_image` / `rerun_ocr` / `parse_ocr_draft` / `append_ocr_run` | 图片路径由 `AppState` 的 data_dir + DB rel_path 拼出，前端只传 attachment_id |
| Android OCR | Kotlin ML Kit → `OcrPayload` JSON → `parseOcrDraft` | 不跨 FFI 传图像或引擎对象，三 ABI 编译链零改动 |

## 待评审问题的本期答案

1. 标签：本期允许自由输入，core 做 trim + 去重；内置标签树留待后续。
2. `Mastered`：本期移出今日队列，但保留在错题本与统计中；低频抽检留待后续。
3. 互导：本期提供单文件 `.db` 备份 + `blobs/` 附件目录说明；`.zip` 打包留待后续。

## 验证命令

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --release -- -D warnings
cargo test --release
cargo build --release -p mistaka-desktop
cd apps/desktop && npm run build
./target/release/mistaka-cli --data-dir /tmp/mistaka-smoke init
```
