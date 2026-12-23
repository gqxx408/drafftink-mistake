# 错题管理软件 · OCR 功能补充设计文档

| 项目 | 内容 |
| --- | --- |
| 代号 | Mistaka |
| 版本 | v0.2（OCR 增补 / 待评审） |
| 日期 | 2026-11-28 |
| 上位文档 | 《错题管理软件 技术设计文档》v0.1 |
| 影响范围 | `mistaka-core` · `mistaka-infra-sqlite` · `bridge-tauri` · `bridge-ffi` · PC 录入页 · Android 录入流程 |
| 技术基线 | Rust 2021+ / Tauri 2 / Vue 3 / Android Kotlin + Compose / UniFFI 0.29 |
| 读者 | 核心层开发、客户端开发、测试 |

> 本文只描述 **OCR 增量部分**，不重复主文档的领域模型、SRS 算法、复习调度与统计口径。凡未提及之处，一律沿用 v0.1。

---

## 0. 修订说明：对上一轮口头方案的修正

讨论阶段曾提出「在 `mistaka-core` 定义 `OcrEngine` trait，由 Kotlin 实现并通过 UniFFI 反向注入给 Rust 调用」。**本设计不采用该方案**，理由如下：

1. **违反 v0.1 §1.2 约束**：OCR 引擎是平台能力（相机、系统库、端侧模型），把它塞进 core 会让领域层间接依赖平台 API。
2. **FFI 成本被低估**：UniFFI 的 callback interface / foreign trait 确实存在 [R6]，但会引入外部对象的所有权与释放时机、调用线程与重入、注销后调用、异常映射、回调期间持锁等一整套契约；相关指引明确要求「不要在持有 Rust mutex 时调用任意外部代码」[R7]。为一次图片识别引入长期存活的双向回调，收益远小于风险。
3. **有更干净的解法**：**识别在宿主做，解析与入库在 core 做**。Kotlin / Tauri 各自调用本机 OCR，只把「纯文本 + 版面坐标」这一份平台无关的 DTO 回传；core 负责把它变成可编辑的错题草稿并落库。FFI 边界只新增一个同步方法，零回调、零生命周期管理。

> **一句话**：OCR 引擎不进 core，也不跨 FFI；跨边界的只有 `OcrPayload` 这堆数据。

---

## 1. 目标与非目标

### 1.1 目标
把「拍一张错题照片」变成 **30 秒内可校对完成的录入**，同时不破坏「本地优先、业务逻辑单一来源、学生数据默认不上网」三条底线。

| 编号 | 目标 | 验收口径 |
| --- | --- | --- |
| G1 | 中文/中英混排印刷题干可识别并预填 | golden 图集上题干召回 ≥ 85%（人工校对前） |
| G2 | 原图永久保留，识别文本可追溯、可重跑 | `ocr_runs` 有记录，重跑不覆盖原图 |
| G3 | 双端录入流程一致 | 同一份 `OcrPayload` 在 PC 与 Android 解析出逐字节相同的 `MistakeDraft` |
| G4 | 完全离线 | Android 不声明 `INTERNET`；PC 不新增网络请求；CI 可断网构建 |
| G5 | 识别失败不阻塞录入 | 任何 OCR 错误都能一键退回纯手动表单 |

### 1.2 非目标（本期不做）
- 公式自动转 LaTeX（见 §8）
- 手写体高精度识别（只做尽力而为 + 降级提示）
- 整页多题自动切分成多道错题（MVP 一次识别 = 一道题）
- 云端 OCR / 云端公式识别（与 §11 权限模型冲突，列为后续单独评审）
- 批量扫描导入、多人协作与共享收集

---

## 2. 架构决策

### 2.1 分层归属

```
┌──────────────────── PC · Tauri 2 ────────────────────┐  ┌────── Android · Kotlin ────────┐
│ Vue3 录入页                                          │  │ Compose 录入页                 │
│   └─ invoke('ocr_image') / invoke('parse_ocr_draft') │  │   └─ ML Kit 识别（本地、同步阻塞）│
│ Tauri command 层                                     │  │        └─ core.parseOcrDraft()  │
│   └─ ocr_engine_pc：Tesseract（Rust 主进程执行）      │  │           （UniFFI，单次调用）  │
└──────────────────────┬───────────────────────────────┘  └──────────────┬───────────────┘
                       │  OcrPayload (serde JSON)          │  OcrPayload (serde JSON)
                       └──────────────┬────────────────────┘
                                      ▼
                    ┌──────────────────────────────────────┐
                    │  mistaka-core::ocr  （纯 Rust，无 IO） │
                    │  parse_to_draft() · 置信度 · 字段溯源  │
                    └──────────────────┬───────────────────┘
                                       ▼
                    ┌──────────────────────────────────────┐
                    │  mistaka-infra-sqlite                 │
                    │  ocr_runs 表 + 复用 MistakeService    │
                    └──────────────────────────────────────┘
```

| 层 | 允许 | 禁止 |
| --- | --- | --- |
| `mistaka-core::ocr` | serde / chrono / uuid / 纯字符串处理 | 任何 OCR 库、图像库、相机、平台路径、`std::fs` |
| `apps/desktop` 的 `ocr_engine_pc` | Tesseract 绑定、图像预处理、读随包 tessdata | 写 SQL、实现复习规则 |
| `apps/android` 的 `OcrEngine.kt` | ML Kit、CameraX、Bitmap 处理 | 改 schema、直连 SQLite、把结果直接写库 |
| `bridge-*` | DTO 转换、错误映射、阻塞调度 | 业务规则 |

> **评审门禁（新增）**：`crates/core/` 下出现 `tesseract`、`image::`、`mlkit`、`jni` 等依赖或 `use std::fs`，一律打回。

### 2.2 为什么解析逻辑必须留在 core
「哪几行是题干、哪一行是我的答案、题号要不要去掉」属于**业务口径**，不是 UI 细节。若 PC 用 JS 清洗、Android 用 Kotlin 清洗，两端同一张照片会填出不同内容，直接违反 v0.1 §10 的跨端一致性门禁。因此文本清洗、字段切分、置信度判定全部实现为 core 内的**纯函数**，可单测、可跨端比对。

---

## 3. 端到端数据流

```
① 选图/拍照
   ├─ 原图 → {data_dir}/blobs/<uuid>.jpg        （DB 只存相对路径，沿用 v0.1 §5.2）
   └─ 内存副本 → 预处理（降采样 / 旋正 / 增强）
② 端点识别（PC: Tesseract ｜ Android: ML Kit，均在非 UI 线程）
   → OcrPayload { raw_text, blocks[], engine, lang, confidence, attachment_id }
③ core::ocr::parse_to_draft(payload)
   → MistakeDraft { 各字段值 + 每字段 source/confidence + 待补公式占位 }
④ UI 进入「校对态」：可编辑、低置信字段高亮、原图缩略图常驻可放大
⑤ 用户确认 → MistakeService::create(draft)
   → 单事务写 mistakes / tags / attachments / review_state  （复用 v0.1 §8.2）
   → 同时写一条 ocr_runs 记录
```

**状态机**：`Idle → Capturing → Preprocessing → Recognizing → Reviewing → Saved`，另设 `Failed → ManualFallback`。

**硬性规则**：
- **OCR 结果绝不直接入库**。任何情况下必须经 `Reviewing` 态由用户点「保存」；`MistakeDraft` 不是 `Mistake`。
- 原图不因预处理被覆盖：预处理只在内存副本上进行。
- 重跑识别生成**新** `ocr_runs` 记录，不删旧记录，便于复盘「为什么这次识别更差」。
- 取消识别不写任何库表，只丢弃内存副本。

---

## 4. Rust core 契约

### 4.1 跨边界 DTO

```rust
// crates/core/src/ocr.rs —— 示意骨架，非可直接编译产物
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 平台 OCR 引擎的输出，跨 IPC / FFI 的唯一载体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrPayload {
    pub attachment_id: Uuid,
    pub engine: OcrEngineKind,
    pub lang: String,              // "chi_sim+eng" / "chinese"
    pub raw_text: String,
    pub blocks: Vec<OcrBlock>,
    pub confidence: f32,           // 0.0~1.0，引擎整体置信度；无则填 0.0
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineKind { Tesseract, MlKit, Mock }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrBlock {
    pub text: String,
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,  // 已旋正后的像素坐标
    pub confidence: f32,
    pub line_order: u32,           // 由引擎按阅读顺序编号，core 只消费不重排
}

/// 校对态的数据模型：字段值 + 该字段的来源与置信度
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftField {
    pub value: String,
    pub source: FieldSource,       // Ocr | User | Empty
    pub confidence: f32,
    pub needs_review: bool,        // UI 据此画黄色边框
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldSource { Ocr, User, Empty }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MistakeDraft {
    pub attachment_id: Uuid,
    pub title: DraftField,
    pub stem: DraftField,
    pub my_answer: DraftField,     // 默认 Empty，见 §4.3
    pub correct_answer: DraftField,
    pub analysis: DraftField,
    pub subject_hint: Option<String>,      // 学科猜测，仅作提示不自动选定
    pub tag_hints: Vec<String>,            // 知识点候选，UI 以 chip 形式让用户点选
    pub formula_slots: Vec<FormulaSlot>,   // 疑似公式区域
    pub overall_confidence: f32,
    pub warnings: Vec<OcrWarning>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormulaSlot {
    pub block_index: u32,
    pub snippet: String,           // 识别得很糟的原文，仅用于提示
    pub placeholder: String,       // 例如 "$□$"，写入 stem 供二维公式编辑器替换
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrWarning {
    LowConfidence, EmptyResult, FormulaDetected, MultiQuestionSuspected, HandwritingSuspected,
}
```

> **边界约定**：`OcrPayload` 整体以 serde JSON 字符串过 FFI，避免为十几个字段各生成一套 `uniffi::Record`（v0.1 §9.2 的取舍点在此继续生效）。作为 JSON 载体时，`captured_at` 按 v0.1 §5.2 序列化为 **UTC RFC3339 字符串**；仅当未来把该结构拆成真正的 `uniffi::Record` 时，时间字段才必须改为 **Unix 秒 i64**。两种形态不可混用，展示层最后再转本地时区。

### 4.2 纯解析函数

```rust
pub fn parse_to_draft(p: OcrPayload) -> Result<MistakeDraft, AppError> {
    // 1. 归一化：全角空格/NBSP、软换行合并、中文标点统一、去除页码与题号前缀
    // 2. 按 line_order + 纵坐标聚合成行；行内按 x 排序
    // 3. 字段切分（规则表见 §4.3），产出 DraftField + 置信度
    // 4. 学科 / 知识点提示：关键词命中，只给 hint 不替用户决定
    // 5. 公式可疑区检测 → FormulaSlot，并在 stem 中插入占位符
    // 6. 低置信 / 空结果 / 疑似多题 → warnings
    // 全程无 IO、无时钟依赖，可注入固定 payload 做快照测试
}
```

解析器**不做语义理解、不调用任何模型**：关键词表、正则、行布局启发式即可，保证 PC 与 Android 结果完全一致且可解释。

### 4.3 字段切分规则（MVP）

| 字段 | 规则 | 默认 |
| --- | --- | --- |
| `stem` | 去掉 `1.` / `（1）` / `第3题` 前缀；合并软换行；保留 `$$?$$` 占位 | OCR 文本，标 `needs_review` |
| `title` | 取 stem 首行前 24 字，或命中「求/证明/解方程/填空」的短句 | OCR，置信度低于 stem |
| `my_answer` | **一律留空** | `FieldSource::Empty` |
| `correct_answer` | **一律留空** | `FieldSource::Empty` |
| `analysis` | 仅当识别到「解析 / 解： / 反思」段落时预填，否则留空 | 多数情况 Empty |
| `subject_hint` | 关键词：`x/方程/函数` → math，`过去完成时` → english 等 | 仅提示 |
| `tag_hints` | 与已有 `tags` 词典做前缀匹配，返回 Top 3 | 用户点选才写入 |

> **为什么答案字段强制留空**：OCR 最容易把「学生写错的答案」和「标准答案」混在一起。自动预填答案，等于把识别错误悄悄写进复习数据——这是本功能最危险的失败模式。宁可让用户多打两行字。

### 4.4 错误模型扩展

在 v0.1 §7 的 `AppError` 上追加变体，保持 `serde(tag/code)` 与 `uniffi::Error` 双导出不变：

```rust
#[derive(Debug, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "code", content = "message", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    // ... v0.1 原有变体 ...
    #[error("OCR 引擎不可用")]              OcrEngineUnavailable,
    #[error("图片解码失败: {0}")]           ImageDecodeFailed(String),
    #[error("识别置信度过低: {0}")]         OcrLowConfidence(f32),
    #[error("语言模型未随包分发: {0}")]     OcrModelNotPacked(String),
    #[error("识别已取消")]                  OcrCancelled,
}
```

约定：引擎内部异常一律映射成上述变体，**不把第三方库错误类型跨过 command / FFI 边界**；panic 仍不得越过 C ABI（v0.1 §9.5）。

---

## 5. 存储与迁移

只做 **additive 迁移**，不动主表，`PRAGMA user_version` +1（v0.1 §5.2 的迁移机制不变，仍由 infra 独家管理，Kotlin 不碰 schema）。

```sql
CREATE TABLE ocr_runs (
  id            TEXT PRIMARY KEY,
  attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
  engine        TEXT NOT NULL,          -- tesseract | mlkit | mock
  lang          TEXT NOT NULL,
  raw_text      TEXT NOT NULL,
  blocks_json   TEXT NOT NULL,         -- OcrBlock[] 的 JSON
  confidence    REAL NOT NULL,
  draft_json    TEXT,                  -- 解析快照，用于复盘
  created_at    TEXT NOT NULL          -- UTC RFC3339
);
CREATE INDEX idx_ocr_runs_attachment ON ocr_runs(attachment_id, created_at);
```

设计要点：
- `mistakes` 主表**不加** `ocr_text` 列。OCR 文本通过 `attachments → ocr_runs` 关联，避免污染领域模型；未来若删掉 OCR 功能，删表即可，主流程零改动。
- 删除错题时 `attachments` 级联删除，再级联清掉 `ocr_runs`；`blobs/` 中的原图文件由 infra 在同一事务提交后异步清理。
- `raw_text` 可能含姓名、学号等个人信息，日志中禁止打印（§11）。
- 备份/导出沿用 v0.1 §11：`export_json()` 需包含 `ocr_runs`，否则恢复后无法重跑识别。

---

## 6. PC 端实现（Tauri 2 + Tesseract）

### 6.1 引擎选型：三条路，M1 先做 spike

| 方案 | 做法 | 优点 | 代价 | 结论 |
| --- | --- | --- | --- | --- |
| **A. tesseract-rs 内置编译** | `features = ["build-tesseract"]`，配合 `embed-tessdata` 与 `TESSERACT_EMBED_LANGUAGES=eng,chi_sim` [R4] | 单二进制分发，同学装完即用，无需预装 Tesseract | 构建需 C++ 编译器 / CMake，首次编译慢，交叉编译链要验证 | ✅ 主选 |
| **B. sidecar 打包 tesseract CLI** | `bundle.externalBin` 按 target triple 命名可执行文件 [R9]，Rust 侧 spawn 调用，stdout 拿 UTF-8 文本 | C++ 依赖与 Rust 构建完全隔离，出问题好换引擎 | 需 `shell:allow-execute` capability 且参数白名单收紧；要处理子进程超时/编码/退出码 | ✅ 备选（A 构建链卡住时切换） |
| **C. leptess + 系统库** | `LepTess::new(Some(tessdata_dir), "chi_sim+eng")` [R3] | 绑定成熟、API 清晰 | 要求用户机器先装 Leptonica/Tesseract，违背「给同学装了就能用」 | ❌ 不用于分发版，仅开发调试 |

> **决策点**：M1 用 2 天做 A/B 两条构建链的 spike，以「断网 CI 能产出 Windows/macOS 安装包 + 中文识别跑通」为通过标准，再定主线。不要在没验证前把 `leptess` 写进正式依赖。

### 6.2 语言数据打包与定位

- 随包分发 `chi_sim.traineddata`（+ `eng.traineddata`）；优先考虑 `tessdata_fast` 变体以压体积。
- 若走 `TESSDATA_PREFIX`，注意它指向 **tessdata 目录的父目录**，不是 tessdata 本身 [R5]——这是最常见的「明明打了包却报找不到语言」原因。
- Tauri 2 侧用 `bundle.resources` 声明资源，运行时用 `app.path().resolve("tessdata/chi_sim.traineddata", BaseDirectory::Resource)` 定位 [R8][R10]。**由 Rust 主进程直接读取，不给 WebView 开任何 fs 权限**，capabilities 保持 v0.1 §8.1 的最小集不变。
- 启动时做一次模型自检（文件存在 + 可初始化），失败返回 `OcrModelNotPacked`，UI 直接引导手动录入。

### 6.3 Command 层

```rust
// crates/bridge-tauri/src/ocr.rs —— 示意
#[tauri::command]
pub async fn ocr_image(
    state: tauri::State<'_, AppState>,
    attachment_id: String,
) -> Result<String, AppError> {           // 返回 OcrPayload 的 JSON
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        // 1. 由 data_dir + rel_path 读原图（路径来自 AppState，不来自前端）
        // 2. 预处理 → 引擎识别 → 组装 OcrPayload
        // 3. 不写库；command 层不碰 SQL
        pc_engine::recognize(&attachment_id)
    })
    .await
    .map_err(|e| AppError::Io(e.to_string()))?
}

#[tauri::command]
pub async fn parse_ocr_draft(payload_json: String) -> Result<String, AppError> {
    let p: OcrPayload = serde_json::from_str(&payload_json)
        .map_err(|e| AppError::Validation(e.to_string()))?;
    Ok(serde_json::to_string(&mistaka_core::ocr::parse_to_draft(p)?)?)
}

#[tauri::command]
pub async fn rerun_ocr(state: tauri::State<'_, AppState>, attachment_id: String, lang: String)
    -> Result<String, AppError>;   // 生成新 ocr_runs，不覆盖旧记录
```

纪律与 v0.1 §8.2 完全一致：阻塞调用放 `spawn_blocking`；command 只做 DTO 转换、错误映射、调度；**图片路径必须由 `AppState` 的 `data_dir` + DB 里的 `rel_path` 拼出，绝不接受前端传绝对路径**。

### 6.4 Vue 3 前端

`src/api/bridge.ts` 追加（Tauri 2 的 `invoke` 从 `@tauri-apps/api/core` 导入 [R11]，不要沿用 `window.__TAURI__.tauri`）：

```ts
import { invoke } from '@tauri-apps/api/core';

export const ocrApi = {
  recognize: (attachmentId: string) => invoke<string>('ocr_image', { attachmentId }),
  parse:     (payloadJson: string)   => invoke<string>('parse_ocr_draft', { payloadJson }),
  rerun:     (attachmentId: string, lang: string) =>
               invoke<string>('rerun_ocr', { attachmentId, lang }),
};
```

录入页新增三态：
1. **识别中**：进度指示 + 「取消」按钮；超时 8s 自动降级。
2. **校对态**：沿用 PC 原型的实时预览卡，每个字段右上角显示置信度徽标；`needs_review` 字段黄色边框；`$$?$$` 占位符高亮并提示「这里像公式，请用 `$...$` 补全」；原图缩略图固定在预览卡上方，点击放大对照。
3. **失败态**：展示 `raw_text` 原文 + 「仍用手动录入」按钮，不弹裸错误码。

---

## 7. Android 实现（Kotlin + ML Kit）

### 7.1 依赖与关键坑

```kotlin
// app/build.gradle.kts
dependencies {
    // 捆绑式：模型随 APK 打包，安装后即可离线识别
    implementation("com.google.mlkit:text-recognition-chinese:16.0.1")
    // 基础包提供 TextRecognizerOptions 等配置类；中文包本身已含简体中文 + 拉丁模型 [R1][R2]
    implementation("com.google.mlkit:text-recognition:16.0.1")
    // 相机与选图
    implementation("androidx.camera:camera-camera2:1.3.4")
    implementation("androidx.camera:camera-lifecycle:1.3.4")
    implementation("androidx.camera:camera-view:1.3.4")
}
```

四条必须写进 code review 清单：

1. **只用 `com.google.mlkit:*` 捆绑依赖，不要误用 `com.google.android.gms:play-services-mlkit-*`**：后者是 unbundled，模型需经 Google Play 服务下载，离线首开和国内环境都不可用 [R2][R12]。
2. **必须显式指定 `ChineseTextRecognizerOptions.Builder().build()`**，否则默认只识别拉丁字母，中文题干会整片丢失 [R13]。
3. **体积**：bundled 模型会显著增大 APK（不同来源实测约 +15 MB 量级 [R14]，iOS 侧官方给出每脚本 SDK 约 38 MB [R15]）。以本项目三 ABI 实测为准，纳入发布检查项。
4. **相册用 Photo Picker，不申请 `READ_MEDIA_IMAGES`**；拍照才申请 `CAMERA`（§11）。

### 7.2 调用骨架

```kotlin
// OcrEngine.kt —— 示意
class MlKitOcrEngine(private val app: Application) {
    private val recognizer = TextRecognition.getClient(
        ChineseTextRecognizerOptions.Builder().build()
    )

    suspend fun recognize(bitmap: Bitmap): String = withContext(Dispatchers.IO) {
        val rotated = EXIF.rotateToUpright(bitmap)          // 先旋正，否则 block 坐标全错
        val image = InputImage.fromBitmap(rotated, 0)
        val text = recognizer.process(image).await()
        val blocks = text.textBlocks.mapIndexed { i, b ->
            OcrBlock(
                text = b.text, x = b.boundingBox?.left ?: 0, y = b.boundingBox?.top ?: 0,
                w = b.boundingBox?.width() ?: 0, h = b.boundingBox?.height() ?: 0,
                confidence = b.lines.firstOrNull()?.confidence ?: 0f, lineOrder = i.toUInt()
            )
        }
        // OcrBlock 是 Kotlin 本地 data class，仅用于拼 JSON，不是 UniFFI 生成类型
        // 组装 OcrPayload → JSON，回传 core（不写库、不建表）
        payloadJson(engine = "mlkit", lang = "chinese", raw = text.text, blocks = blocks)
    }
}
```

```kotlin
// InboxViewModel.kt
fun onOcrResult(json: String) = viewModelScope.launch(Dispatchers.IO) {
    // UniFFI 同步阻塞调用，必须在 IO 线程；Mutex 持锁不跨 await（v0.1 §9.5）
    val draftJson = core.parseOcrDraft(json)
    withContext(Dispatchers.Main) { _draft.value = Draft.fromJson(draftJson) }
}
```

**UniFFI 侧只新增两个同步纯数据方法**，无 callback、无 foreign trait：

```rust
#[uniffi::export]
impl MistakaCore {
    pub fn parse_ocr_draft(&self, payload_json: String) -> Result<String, CoreError>;
    pub fn append_ocr_run(&self, run_json: String) -> Result<(), CoreError>;
}
```

> Android 的 OCR **完全不经过 Rust**。`libmistaka_ffi.so` 里没有 Tesseract、没有 ML Kit、没有图像库，`cargo ndk` 三 ABI 编译链零改动——这正是 §0 修正带来的最大工程收益。

---

## 8. 公式识别策略

### 8.1 现实约束
普通 OCR 对分式、上下标、根号、矩阵这类**二维结构**基本无能为力，Tesseract 类工具在公式上的准确率远低于专用模型 [R16]。ML Kit 会把 `\frac{2x+1}{3}` 这类分式读成几个散落的数字和横线段。因此**本期不做自动 LaTeX**。

### 8.2 MVP 做法：占位 + 原图 + 人工补
- core 用启发式（连续数字/字母 + 分数线特征 + 上下标高度差 + `^ _ √ ∫` 密度）标出疑似公式区，产出 `FormulaSlot`。
- `stem` 中插入 `$$?$$` 占位符；校对页高亮提示「这里像公式，点开原图，用 `$...$` 手写补全」，补完由 KaTeX 实时预览（PC 原型与移动端原型都已支持 `$...$` 示意）。
- **原图永久保留**是这个功能的安全网：即便公式识别全错，学生仍能照着原图重做。

### 8.3 后续选项（需单独评审，不进本期）

| 方案 | 形态 | 优点 | 与现有约束的冲突 |
| --- | --- | --- | --- |
| pix2tex / LaTeX-OCR [R17][R18] | 本地 PyTorch 模型，MIT | 离线、免费、印刷体公式效果好 | 需引入 Python/PyTorch 运行时或 ONNX 移植，与纯 Rust 单二进制分发冲突，包体与构建链大幅变重 |
| Mathpix OCR API [R19] | 商业云 API | 准确率最高，支持手写与化学 | **联网**，直接违反 v0.1 §12「Android 不声明 INTERNET、CSP 收紧」；必须做成显式开关 + 隐私告知 + 单独版本 |
| 系统能力（HarmonyOS 等） | 平台文字识别 | 无额外包体 | 语种由系统决定，结果不可控，跨端一致性无法保证 |

> 若将来开启云端公式识别，需同步修订：权限声明、隐私说明、导出范围、离线降级路径，并重跑 §12 的一致性测试。不得悄悄打开。

---

## 9. 跨端契约表（接续 v0.1 §10）

| 用例 | Tauri command | UniFFI 方法 | core | 备注 |
| --- | --- | --- | --- | --- |
| 图片落盘 | `attach_image` | `putAttachment(bytes)` | `AttachmentStore::put()` | 复用 v0.1 §10 的附件路径；命令名若尚未定义，本文一并补齐，DB 只存相对路径 |
| 执行 OCR | `ocr_image` | **无**（Kotlin 侧 ML Kit） | **无** | 平台能力，不跨 FFI |
| OCR 结果解析 | `parse_ocr_draft` | `parseOcrDraft(json)` | `ocr::parse_to_draft()` | ✅ 双端必须一致 |
| 记录识别运行 | `append_ocr_run` | `appendOcrRun(json)` | `ocr::append_run()` | 写 `ocr_runs` |
| 从草稿建错题 | `create_mistake` | `createMistake(json)` | `MistakeService::create()` | 复用，单事务 |
| 重跑识别 | `rerun_ocr` | 无（Kotlin 侧重跑后调 `appendOcrRun`） | 同上 | 新增记录不覆盖 |

**评审门禁（OCR 专项）**：
1. `crates/core/` 出现 OCR 引擎依赖 → 打回（§2.1）。
2. 任何一侧新增 OCR 相关功能而 core 没有对应纯函数 → 说明业务口径漏进 UI，打回。
3. 存在「识别完成即写 mistakes」的代码路径 → 打回（§3）。
4. UniFFI 新增 callback / foreign trait 用于 OCR → 打回（§0）。

---

## 10. 置信度、降级与图像预处理

### 10.1 预处理（两端共用同一套参数，写在 core 的配置常量里）

| 步骤 | 参数 | 原因 |
| --- | --- | --- |
| 降采样 | 长边 ≤ 2000 px | 控制耗时与内存，ML Kit / Tesseract 对超大图无额外收益 |
| EXIF 旋正 | 先旋转再识别 | 否则 `OcrBlock` 坐标与阅读顺序全错 |
| 灰度 + 可选自适应二值化 | 低光/阴影场景开启 | 提升印刷体召回；对手写可能反效果，故可关 |
| 裁边 | 去掉明显空白/手指/桌面 | 减少无关文本块 |
| 原图保留 | 不覆盖 `blobs/<uuid>.jpg` | 校对与重跑的依据 |

### 10.2 置信度分级

| 区间 | 行为 |
| --- | --- |
| ≥ 0.80 且非空 | 预填 `stem` / `title`，`needs_review = false` |
| 0.60 ~ 0.80 | 预填但标黄 `needs_review = true`，提示重点核对 |
| < 0.60 / 空文本 / 超时 | **不自动填任何字段**，只展示 `raw_text` 原文 + 原图，引导手动录入或重拍 |
| 检测到 `FormulaSlot` | 追加 `FormulaDetected` 警告，公式位保留占位符 |
| 疑似多题（多个题号前缀） | 追加 `MultiQuestionSuspected`，提示「一次只录一道题」 |

- 整体 `confidence` 由引擎给的块置信度加权平均；引擎不提供时填 `0.0`，此时一律走低置信分支（保守优于误填）。
- `my_answer` / `correct_answer` **任何置信度下都不自动填**（§4.3）。
- 超时：PC 8s、Android 10s，可取消；取消映射 `AppError::OcrCancelled`，不写库。

### 10.3 线程纪律（沿用 v0.1 §9.5）
- Tauri：`spawn_blocking`，绝不阻塞异步运行时。
- Kotlin：`Dispatchers.IO`，绝不主线程；`MistakaCore` 单例 `Arc` 长驻，不每条识别重新 `open()`。
- 识别期间 `Mutex<AppCore>` 不跨 `await`；识别结果回传与落库分两次调用，避免持锁做图像 IO。

---

## 11. 隐私、权限与打包

| 项 | 本期状态 | 说明 |
| --- | --- | --- |
| 网络 | **Android 不声明 `INTERNET`；PC CSP 不变** | 全链路离线；ML Kit 推理、Tesseract 推理都在本机 [R12][R13] |
| 相机 | Android 新增 `CAMERA`（仅拍照时） | 相册走 Photo Picker，不申请读存储权限 |
| 训练数据 | PC 随包分发 `chi_sim` / `eng` | 运行时不下载；缺文件返回 `OcrModelNotPacked` |
| 图片路径 | 只由宿主注入 `data_dir` + DB `rel_path` | 不接受前端/Kotlin 传绝对路径（v0.1 §9.5 第 3 条） |
| 日志 | 只打 `run_id / engine / confidence / 耗时 / error code` | **禁止打印 `raw_text`**（可能含姓名、学号等个人信息） |
| 导出 | `export_json()` / 备份 zip 需包含 `ocr_runs` + `blobs/` | 否则恢复后不能重跑识别 |
| 删除 | 删错题级联删 `ocr_runs` 与原图文件 | 不留孤儿数据 |
| 云端公式识别 | 未开启 | 开启需单独评审（§8.3） |

**安装包体积检查项**：PC 记录 tessdata 体积；Android 记录 bundled ML Kit 带来的 APK 增量（按三 ABI 分别记）。若增量影响同学下载意愿，评估改为按需功能模块或换更轻引擎，但**不得换成需要联网下载的 unbundled 模型**。

---

## 12. 测试与 CI

| 层次 | 手段 |
| --- | --- |
| core 解析器 | `FakeOcrPayload` 固定文本做快照测试；覆盖题号前缀、软换行、中英混排、答案段落、公式占位、空文本、低置信、疑似多题 |
| core 一致性 | 同一 `OcrPayload` JSON 分别喂 Tauri command 与 UniFFI，`MistakeDraft` JSON **逐字节比对**（延续 v0.1 §13 的跨端一致性专项） |
| infra | `:memory:` SQLite 验 v1→v2 迁移可重复执行、级联删除、`ocr_runs` 不覆盖旧记录 |
| PC 引擎 | golden 图集（印刷中文 / 中英混排 / 倾斜 / 低光 / 含公式 / 手写 / 密集小题）跑召回基准；断网 CI 验证随包模型可初始化 |
| Android | instrumented test 验 `.so` 加载 + 一次真实图片识别；确认 `ChineseTextRecognizerOptions` 生效（中文不丢） |
| 前端 | Vitest 测 `ocrApi` 封装与校对态字段渲染；低置信必须显示黄色边框 |
| 降级 | 强制注入各 `AppError` 变体，断言 UI 都能退回手动录入且不留半成品记录 |
| 体积 | CI 输出 PC 安装包 / Android 三 ABI APK 体积报告，超阈值告警 |

> golden 图集只存**脱敏**样题（不含真实姓名、学号），随仓库 `tests/fixtures/ocr/` 提交。

---

## 13. 里程碑

| 阶段 | 交付 | 验收标准 |
| --- | --- | --- |
| **O0 契约** | core `ocr.rs` + `ocr_runs` 迁移 + Mock 引擎 | 固定 payload 能产出可校对草稿；v1 DB 可平滑升级 |
| **O1 PC spike** | A/B 两条构建链验证 + 中文识别跑通 | 断网 CI 产出安装包，中文题干识别成功，模型自检通过 |
| **O2 PC 集成** | Tauri command + Vue 校对态 + 原图对照 | 拍照 → 识别 → 校对 → 保存完整闭环；失败可退回手动 |
| **O3 Android** | ML Kit + CameraX + UniFFI 两个新方法 | 离线首开可用；中文不丢；同一 payload 解析结果与 PC 一致 |
| **O4 打磨** | 置信度分级、超时/取消、重跑、体积优化 | golden 集通过；体积报告达标；可交同学试用 |
| **O5 探索** | 公式识别预研（不承诺交付） | 输出一份可行性结论，不改动权限模型 |

建议 **O1 单独留 2 天做构建 spike**，不要和 O2 并行——PC 的 C++ 依赖链是整个 OCR 功能最容易卡住的地方。

---

## 14. 风险与取舍

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| PC 的 C++/CMake 构建链跨平台失败 | 安装包出不来、同学装不上 | O1 spike 先验证；备选 sidecar 方案；CI 三平台构建 |
| `TESSDATA_PREFIX` 指向错层级 [R5] | 明明打了包却报语言缺失 | 启动自检 + 用 `resolve(..., BaseDirectory::Resource)` 直接定位 [R8] |
| 误用 unbundled ML Kit 依赖 | 离线首开无法识别 | code review 清单第 1 条 + CI 检查依赖坐标 |
| 忘设 `ChineseTextRecognizerOptions` | 中文题干整片丢失 [R13] | instrumented test 断言中文召回 |
| APK / 安装包体积膨胀 [R14][R15] | 同学下载意愿下降 | 体积报告纳入发布门禁；必要时换轻量引擎，不换联网模型 |
| 公式被识别成乱码后直接入库 | 复习数据被污染 | 占位符 + 强制校对态 + 答案字段永不自动填 |
| OCR 结果绕过校对直接写库 | 脏数据且无法追溯 | §3 硬性规则 + §9 门禁 + 代码路径审查 |
| 双向 FFI 回调复杂度 | 崩溃、重入、泄漏 | §0 已规避，OCR 不跨 FFI 反向调用 |
| EXIF 未旋正 | block 坐标错乱、行序颠倒 | 预处理统一旋正；golden 图集含旋转样张 |
| `raw_text` 进入日志 | 泄露姓名/学号等个人信息 | 日志白名单 + code review |
| 手写体/低光准确率低 | 体验落差 | 明确的低置信降级与「重拍/手动」引导，不假装识别成功 |

---

## 15. 待评审问题

1. **公式占位符语法**：`$$?$$`、`【公式待补】` 还是直接留空？会影响 `stem` 的 KaTeX 渲染与「未补完不允许保存」的校验规则。
2. **训练数据范围**：PC 是否同时带 `chi_sim` + `eng`？是否用 `tessdata_fast` 变体压体积（需实测中文识别掉点多少）。
3. **原始文本保留策略**：`ocr_runs.raw_text` 长期保留便于复盘，但会增长 DB；是否设置「仅保留最近 3 次识别」的清理策略？
4. **一次多题**：同学最常拍的是整页作业。MVP 一次一题是否够用？若呼声高，O5 之后可考虑「按题号切分 → 生成多个草稿 → 逐个校对」。
5. **OCR 开关**：是否在设置里提供「关闭 OCR 以减小安装包」？Android 需 dynamic feature，复杂度不低，建议本期不做。
6. **云端公式识别**：是否纳入长期路线？若纳入，需先修订 v0.1 §12 的权限与隐私基线。

---

## 附录 A：术语

- **OCR**：Optical Character Recognition，光学字符识别
- **MFR**：Math Formula Recognition，数学公式识别，二维结构转 LaTeX
- **bundled / unbundled**：ML Kit 模型随 APK 打包 / 经 Google Play 服务动态下载
- **golden 图集**：脱敏的固定测试图片集，用于回归识别质量
- **校对态**：OCR 结果到入库之间强制存在的可编辑中间状态
- **DraftField**：字段值 + 来源 + 置信度，让 UI 能精确标出「哪块不可信」

## 附录 B：参考资料

| 编号 | 来源 |
| --- | --- |
| R1 | Google ML Kit · 识别图片中的文本（Android）依赖清单 https://developers.google.cn/ml-kit/vision/text-recognition/android?hl=zh-cn |
| R2 | ML Kit 中文 OCR 依赖对比：bundled vs play-services https://www.misterma.com/archives/970/ |
| R3 | `leptess` crate 文档（LepTess / tessdata 路径） https://docs.rs/leptess/latest/leptess/ |
| R4 | `tesseract-rs`：内置编译与 `embed-tessdata` https://github.com/cafercangundogdu/tesseract-rs |
| R5 | `chi_sim.traineddata` 与 `TESSDATA_PREFIX` 路径约定 https://tsight.io/articles/16672329 |
| R6 | UniFFI Callback Interfaces 示例 https://thunderbiscuit.github.io/uniffi-examples/examples/callbacks.html |
| R7 | UniFFI Async / Lifetimes / Callbacks 注意事项（所有权、线程、重入、持锁） |
| R8 | Tauri 2 · Embedding Additional Files (Resources) 与 `BaseDirectory::Resource` |
| R9 | Tauri 2 · `bundle.externalBin` sidecar 与 target triple 命名 |
| R10 | Tauri v2 路径解析：`app.path()` / `resolve(..., BaseDirectory::Resource)` |
| R11 | Tauri 2 · 从前端调用 Rust：`@tauri-apps/api/core` 的 `invoke` https://www.tauri.net.cn/272.html |
| R12 | ML Kit bundled / unbundled 交付与离线首开差异 |
| R13 | ML Kit 文字识别需显式 `ChineseTextRecognizerOptions` https://www.bbccb.com/html/0916/48368.html |
| R14 | ML Kit 中文 OCR 捆绑式 APK 体积实测对比 http://www.hqwc.cn/a/216937.html |
| R15 | ML Kit iOS SDK 体积（每脚本约 38 MB） https://developers.google.cn/ml-kit/vision/text-recognition/ios?hl=zh-tw |
| R16 | 数学公式识别综述：通用 OCR 在公式上的局限与专用模型对比 https://cloud.baidu.com/article/4657392 |
| R17 | LaTeX-OCR / pix2tex 项目 https://github.com/lukas-blecher/LaTeX-OCR |
| R18 | LaTeX OCR 工具全景（Mathpix / pix2tex / Nougat） https://skillmd.com/skills/brycewang-stanford/latex-ocr-guide |
| R19 | Mathpix OCR API https://mathpix.com/ |
