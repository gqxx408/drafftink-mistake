# 贡献指南

感谢参与 Mistaka。这个项目的核心纪律只有一句话：**业务逻辑只在 core，平台层只做翻译**。下面给出开发环境、改动纪律与验收门禁。提交前请按本文件逐项自检。

---

## 1. 开发环境

| 组件 | 要求 |
| --- | --- |
| Rust | stable 工具链，`rust-version = 1.90`；组件 `rustfmt`、`clippy` |
| Node.js | 桌面前端（Vite 6 / Vue 3 / TypeScript 5.6），首次 `npm install` |
| Linux 系统库 | Tauri 相关：`pkg-config libglib2.0-dev libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`（CI 的 rust job 安装清单） |
| Android | JDK 17、Android NDK、三个 Rust target、`cargo-ndk`、Gradle Wrapper |
| OCR（可选） | `curl` + `python3`，模型由 `scripts/download-ocr-models.sh` 预置 |

**约定：所有编译验证一律使用 release 配置**（`--release` / `cargo tauri build`），不要以 debug 结果作为验收依据。

---

## 2. 架构纪律（评审会据此打回）

```
apps/desktop (Tauri + Vue) ─→ bridge-tauri ─┐
apps/android (Kotlin)      ─→ bridge-ffi   ─┼→ core ←─ infra-sqlite
crates/cli                 ─────────────────┘
```

- **core 不依赖任何平台 SDK 或数据库驱动**：只能依赖 std / serde / chrono / uuid / thiserror / tracing / serde_json；不得引入 rusqlite、tauri、jni。
- **业务逻辑只在 core**：SRS 调度、统计口径、字段切分、错误码都在 core 的纯函数里。新增功能若 core 没有对应方法，说明逻辑漏进了 UI 层。
- **桥接层只做翻译**：DTO 透传、UUID 解析、错误映射、`spawn_blocking` 调度；不写 SQL、不写复习规则。
- **路径由宿主传入**：core 不猜平台路径；附件只用相对文件名访问，禁止路径分隔符与盘符。
- **时间由注入时钟产生**：测试用 `FakeClock`，不要让 infra 自己调 `Utc::now()`。
- **跨端一致**：同一用例必须同时出现在 Tauri command 与 UniFFI 方法中，共用 core 实现；错误码走 `AppError::code()` 稳定值，错误信息不得包含密钥或 OCR 原文。
- 详细决策表见 [`docs/architecture.md`](docs/architecture.md) 的「实现决策」与「跨端用例契约」。

---

## 3. 改动规范

### Rust

- 新增领域行为 → `crates/core`，配纯函数单测（含边界：空集、除零、非法输入、跨字节字符）。
- 新增持久化 → `infra-sqlite` 的 port 实现；多语句写必须放进单事务；查询必须带 `account_id` / `term_id` 作用域。
- 迁移只追加 `004_xxx.sql` 并更新 `MIGRATIONS` 与 `user_version`，**不得修改已发布脚本**。
- 新增 command / FFI 方法 → 同步更新两个桥接层与 `bridge-ffi/tests/contract.rs`（校验 `due_at` 与错误码一致）。
- 错误一律用 `AppError` 变体；新增变体要同时更新 `code()` 与两端映射。
- 注释优先中文；标识符与文件名保持英文。

### 前端 / Android

- 桌面端不写业务逻辑；富文本必须经过 `escapeHtml`，公式用 `katex.renderToString(..., { trust: false })`，不要放宽 `tauri.conf.json` 的 CSP。
- Android 所有 FFI 调用集中在 `AppViewModel` 的 `Dispatchers.IO`；UI 只消费 StateFlow。
- serde DTO 保持 snake_case，Kotlin 侧用 `@SerialName` 映射；不要自造驼峰字段。
- 公式键盘片段若在桌面新增，须同步 `apps/android/.../ui/MathKeyboard.kt`，保持双端 parity。

### 安全红线

- SQL 全部参数化（`params!` / `params_from_iter`），不要拼接用户输入。
- 附件 `rel_path` 限定为单个普通文件名。
- CSV/Excel 导出对 `=` `+` `-` `@` 等公式前缀做中和。
- 禁止把 OCR 原文、密钥、token 写进日志或错误信息。

---

## 4. 验收门禁（本地提交前必跑）

```bash
# 全部 release
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --release -- -D warnings
cargo test --release --workspace
cargo build --release --workspace

# 桌面前端（含 vue-tsc 类型检查）
cd apps/desktop && npm install && npm run build

# 按需：Android 全链路（需 NDK / cargo-ndk / JDK 17）
bash scripts/build-android.sh

# 按需：CLI 冒烟
cargo run --release -p mistaka-cli -- --data-dir /tmp/mistaka-smoke init
cargo run --release -p mistaka-cli -- --data-dir /tmp/mistaka-smoke create \
  --subject math --title "smoke" --stem "2x+1=5"
cargo run --release -p mistaka-cli -- --data-dir /tmp/mistaka-smoke due
```

判定标准：clippy 零 warning（`-D warnings`）、测试全绿、前端类型检查与构建通过、涉及双端的改动要验证 FFI 契约测试。已知且记录在案的边界不算失败，但需在 PR 描述中引用出处。

---

## 5. 提交与 PR

- 分支：从 `main` 切出功能分支；提交信息简洁说明动机与影响范围。
- 发布通道可用 commit message 的 `[stable]` / `[nightly]` 标记（详见 [`README.md`](README.md) 的「CI 与发布」）。
- PR 描述建议包含：
  1. 改动目的与涉及层（core / infra / bridge / UI）；
  2. 是否新增或修改 core API，双端是否同步；
  3. 验证命令与实际结果（附 release 测试输出摘要）；
  4. 数据迁移或兼容性影响（如 `user_version` 变化）；
  5. 安全相关改动的风险说明。
- 不要提交：签名密钥（`apps/android/keystore/`、`keystore.properties`）、OCR 模型文件、本地数据库与 `blobs/`、生成的构建产物。清单见 `.gitignore`。

---

## 6. 发布与凭证（维护者）

- Android release 签名：`apps/android/keystore/mistaka-release.jks` + `keystore.properties` 不进仓库；CI 用 Secrets `MISTAKA_KEYSTORE_BASE64` / `MISTAKA_KEYSTORE_PROPERTIES_B64` 还原，本机用 `bash scripts/print-ci-secrets.sh` 生成。
- GitCode 镜像：需要 Secret `GITCODE_TOKEN`（可选用 `GITCODE_SSH_KEY`），变量 `GITCODE_REPO_URL` / `GITCODE_BRANCH` / `GITCODE_API_BASE`。
- RPM 签名：可选 Secrets `RPM_GPG_PRIVATE_KEY` / `RPM_GPG_NAME` / `RPM_GPG_PASSPHRASE`。
- 凭证只经环境变量与 HTTP 参数传递，不得出现在日志、产物或提交中。
- 更多细节见 [`docs/ACCEPTANCE.md`](docs/ACCEPTANCE.md) 的 CI / Release 章节。

---

## 7. 问题反馈

提 issue 时请附上：平台与版本、复现步骤、期望与实际行为、相关日志（注意自行脱敏，勿贴密钥或 OCR 原文）。涉及数学口径（SRS 间隔、统计百分比）的问题，请给出具体输入与期望输出，便于写单测复现。

---

## 8. CI 门禁

CI 入口是 `.github/workflows/ci.yml`，与第 4 节的本地验收口径一致，全部编译均为 release。PR 必须通过这些 job；configure 好的签名 / 镜像 Secrets 只影响发布 job，不影响门禁结果。

| Job | CI 实际执行的命令 |
| --- | --- |
| `rust` | `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --release -- -D warnings`；`cargo test --release --workspace`；`cargo build --release --workspace`；CLI 冒烟：`cargo run --release -p mistaka-cli` 依次执行 `init`、`create`、`due` |
| `desktop-linux` / `desktop-macos` / `desktop-windows` | `npm ci --no-audit --no-fund`、`npm run build`（均在 `apps/desktop`）；随后 `npm run tauri:build`（默认 release；`ENABLE_OCR=true` 时追加 `--features ocr-ocrs`） |
| `android` | `bash scripts/build-android.sh`（脚本内部为三 ABI `cargo ndk ... build --release -p mistaka-bridge-ffi`、宿主 `cargo build --release -p mistaka-bridge-ffi`、UniFFI Kotlin 绑定生成与 Gradle `assembleRelease`）；配置签名 Secrets 后另跑 `apksigner verify --verbose` |
| `release` | 依赖上述全部 job，汇总产物并打 tag / 发布；它不是代码门禁 |

因此提交前至少复现第 4 节的 release 命令；改动任一桥接层时还要跑 `bridge-ffi/tests/contract.rs`，改动移动端 UI 或双端用例时按第 3 节同步桌面端。CI 失败时以对应 job 的实际命令为复现入口，不要用 debug 结果代替 release 结论。
