# Mistaka · 错题管理软件

一个**本地优先、跨桌面与移动端**的错题本：录入错题、按 SM-2 变体安排复习、统计掌握情况，并可选做中文 OCR 识别。所有数据保存在本设备，不依赖账号服务器，也不需要联网。

桌面端基于 Tauri 2 + Vue 3，移动端基于 Kotlin + Jetpack Compose，两者共用同一份 Rust 业务内核（`mistaka-core`）。

> 详细的落地决策、跨端契约与验收记录见 [`docs/architecture.md`](docs/architecture.md) 和 [`docs/ACCEPTANCE.md`](docs/ACCEPTANCE.md)；需求与设计原型见根目录的 `错题管理软件设计文档.md`、`错题管理软件OCR功能设计文档.md` 及两份 UI 原型 HTML。

---

## 功能

- **今日复习**：待复习队列、翻面查看答案、四档判分（又错了 / 有点难 / 掌握了 / 太简单）、进度与用时统计。
- **错题本**：按学科 / 标签 / 收藏 / 关键词筛选，详情抽屉含重做历史时间线；支持打印 A4 自测版（隐藏答案）。
- **录入与编辑**：题干、答案、解析、错因、难度、标签；附件（拍照/相册或本地图片）；桌面端提供公式软键盘与 KaTeX 实时预览（35 个 LaTeX 片段，双端一致）。
- **统计**：学科/错因分布、薄弱知识点 Top、掌握率趋势、导出 JSON/CSV。
- **题库分空间**：本地多账号 + 学期，切换后数据自动隔离；SQLite 单文件备份 + `blobs/` 附件目录。
- **OCR（进行中）**：core 的解析契约、SQLite 存储与双端桥接已完成；桌面端有纯 Rust `ocrs-cjk` + PP-OCRv5 的引擎 spike（feature `ocr-ocrs`，默认不编译）。引擎只回传文本与坐标，字段切分、置信度阈值等口径统一在 core。**当前状态**：桌面 OCR 引擎 UI 与 Android ML Kit 接入尚未实现，见 [`docs/ACCEPTANCE.md`](docs/ACCEPTANCE.md) 的 OCR 章节。
- **安全设计**：SQL 全参数化；附件只按相对文件名访问；导出 CSV 对公式前缀做中和；WebView 严格 CSP + KaTeX `trust:false`。

---

## 仓库结构

```
crates/
  core/            纯 Rust 业务内核：领域模型、SRS、统计、OCR 解析、导出（无 I/O、无平台 SDK）
  infra-sqlite/    SQLite 实现：迁移、仓储、附件存储、备份
  bridge-tauri/    Tauri command 翻译层（含可选 OCR 引擎 feature）
  bridge-ffi/      UniFFI 翻译层（供 Android/iOS 等绑定）
  cli/             M0 冒烟命令行工具
apps/
  desktop/         Tauri 2 + Vue 3 + Pinia 桌面端
  android/         Kotlin / Jetpack Compose 移动端
scripts/           构建、模型预置、签名凭证与发布辅助脚本
docs/              架构决策、验收清单、审查报告
```

依赖方向：`apps/* → bridge-* → core ← infra-sqlite`。业务逻辑只在 core；桥接层只做 DTO 透传、错误映射与阻塞调度。

---

## 环境要求

| 组件 | 版本 / 说明 |
| --- | --- |
| Rust | `rust-version = 1.90`，stable 工具链；组件 `rustfmt`、`clippy` |
| Node.js | 桌面前端构建（Vite 6 / Vue 3），项目附带 `package-lock.json` |
| 桌面端系统库 | Linux 需 Tauri 依赖：`pkg-config libglib2.0-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev` 等（见 CI 的 rust job） |
| Android | JDK 17、Android NDK、`rustup` 三个 target（`aarch64-linux-android` / `armv7-linux-androideabi` / `x86_64-linux-android`）、`cargo-ndk`、Gradle Wrapper |
| OCR（可选） | `curl` + `python3`；模型由脚本预置，构建期不联网 |

本项目约定：**所有编译验证使用 release 配置**。

---

## 快速开始

### 1. Rust 内核与 CLI 冒烟

```bash
# 校验（全部 release）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --release -- -D warnings
cargo test --release --workspace

# CLI 冒烟：建题 → 今日待复习 → 判分
cargo run --release -p mistaka-cli -- --data-dir ./mistaka-data init
cargo run --release -p mistaka-cli -- --data-dir ./mistaka-data create \
  --subject math --title "解方程" --stem "2x+1=5" --tags 代数
cargo run --release -p mistaka-cli -- --data-dir ./mistaka-data due
```

数据目录默认 `./mistaka-data`，也可用环境变量 `MISTAKA_DATA_DIR` 覆盖。

### 2. 桌面端

```bash
cd apps/desktop
npm install
npm run dev          # Vite 开发服务器（仅前端）
npm run build        # vue-tsc --noEmit && vite build
npm run tauri:build  # 打包桌面安装包
```

开发调试 Tauri 窗口（在项目根目录）：

```bash
cargo tauri dev --config apps/desktop/src-tauri/tauri.conf.json
```

> 若首次 `npm run build` 时旧的 `dist/` 目录引发文件删除限制，先手动移走 `apps/desktop/dist` 再构建。

### 3. Android

```bash
# 前置：JDK 17、ANDROID_NDK_HOME 指向 NDK、安装三个 Rust target 与 cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk --locked

bash scripts/build-android.sh
```

脚本依次完成：三 ABI release 构建 → 从宿主动态库生成 Kotlin 绑定（Android 版 cleaner + JNA）→ `./gradlew :app:assembleRelease`。产物在 `apps/android/app/build/outputs/apk/release/app-release.apk`。

**release 签名**：签名密钥不进仓库。本机创建 `apps/android/keystore/mistaka-release.jks` 与 `apps/android/keystore.properties`（两者均在 `.gitignore` 中），否则产出的是未签名 APK。换机器构建前请务必离线备份这两个文件——丢失后无法用同一身份更新已安装应用。

### 4. 打开中文 OCR（可选）

默认 feature 不含 OCR 引擎，`ocr_image` / `rerun_ocr` 返回 `OCR_ENGINE_UNAVAILABLE`。启用方式：

```bash
# 1) 预置模型（需联网，仅此步骤联网；构建期零下载）
bash scripts/download-ocr-models.sh

# 2) 带 feature 构建桌面端
cd apps/desktop && npm run tauri:build -- --features ocr-ocrs
```

模型落在 `apps/desktop/src-tauri/resources/models/`（不提交），运行时映射到 `models/`。缺模型时返回 `OCR_MODEL_NOT_PACKED`。CI 可在手动触发时勾选 `enable_ocr`，或设置仓库变量 `ENABLE_OCR=true`；带 OCR 的 Release tag 会追加 `-ocr` 后缀。

---

## 数据与隐私

- 所有数据保存在本机：桌面端在 Tauri `app_data_dir`（`mistaka.db` + `blobs/`），Android 在应用私有目录。
- 无网络认证、无云端同步；多账号只是本机数据空间隔离。
- 导出 JSON 是完整快照（`mistakes` + `ocr_runs`），恢复时请连同 `blobs/` 附件目录一起保存。
- 备份使用 SQLite Online Backup API，目标文件已存在时拒绝覆盖（WAL 模式下直接复制文件可能得到不一致快照）。
- OCR 原文属于隐私内容，禁止写入日志；错误信息中不含密钥。

---

## CI 与发布

`.github/workflows/ci.yml`：push 到 `main`/`master`、PR、手动触发均运行；`rust` + Linux/macOS/Windows 桌面 + Android 全部按 release 验证。

- 每次 push 到 `main`/`master` 或手动触发都会发布；PR 只构建不发布。
- 版本号：`v<BASE>-<channel>.<YYMMDD>.<SEQ>`，如 `v0.1.0-nightly.261128.1`；`SEQ` 当天递增。
- 通道选择优先级：手动输入 > commit message 中的 `[stable]` / `[nightly]` > 仓库变量 `RELEASE_CHANNEL` / `BASE_VERSION` > 默认 `nightly`。
- GitHub Release 后会同步推送到 GitCode 镜像并上传资产；需要 Secret `GITCODE_TOKEN`，可选 `GITCODE_SSH_KEY`、变量 `GITCODE_REPO_URL` / `GITCODE_BRANCH` / `GITCODE_API_BASE`。
- Android 发布运行缺少 `MISTAKA_KEYSTORE_BASE64` / `MISTAKA_KEYSTORE_PROPERTIES_B64` 会直接失败，避免发布未签名 APK；本机用 `bash scripts/print-ci-secrets.sh` 生成。
- RPM 签名可选配置 `RPM_GPG_PRIVATE_KEY` / `RPM_GPG_NAME` / `RPM_GPG_PASSPHRASE`。

---

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [`docs/architecture.md`](docs/architecture.md) | 分层依赖、实现决策、跨端用例契约、验证命令 |
| [`docs/ACCEPTANCE.md`](docs/ACCEPTANCE.md) | 里程碑验收清单、验证摘要、已知边界 |
| [`docs/代码审查-数学与安全.md`](docs/代码审查-数学与安全.md) | 数学逻辑与安全审查报告 |
| `错题管理软件设计文档.md` | 产品与技术方案 |
| `错题管理软件OCR功能设计文档.md` | OCR 增量契约与字段口径 |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | 开发环境、改动纪律、验收门禁 |

---

## 许可

见 [`LICENSE`](LICENSE)。
