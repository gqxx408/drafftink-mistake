package com.example.mistaka

import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import uniffi.mistaka_ffi.Grade
import uniffi.mistaka_ffi.MistakeRecord
import uniffi.mistaka_ffi.ReviewStateRecord
import java.io.File
import java.time.Instant
import java.util.Locale

@Serializable
private data class MistakeFilterJson(
    val subject: String? = null,
    val tag: String? = null,
    @SerialName("starred_only") val starredOnly: Boolean = false,
    val keyword: String? = null,
)

data class AppSettings(
    val dark: Boolean = false,
    val fontScale: Float = 1f,
    val newLimit: Int = 15,
    val masteredCheck: Boolean = false,
    val againSameDay: Boolean = true,
    val notify: Boolean = true,
)

data class DueItem(val record: MistakeRecord, val state: ReviewStateJson)

data class PendingImage(val name: String, val mime: String, val bytes: ByteArray)

@Serializable
data class AnswerVerdictJson(
    val correct: Boolean,
    val confidence: Float,
    val reason: String,
    val kind: String,
    @SerialName("normalized_expected") val normalizedExpected: String,
    @SerialName("normalized_actual") val normalizedActual: String,
)

data class OcrUiState(
    val phase: String = "idle",
    val rawText: String = "",
    val confidence: Float = 0f,
    val warnings: List<String> = emptyList(),
    val needsReview: Boolean = false,
    val error: String = "",
)

/** UniFFI 的 ReviewStateRecord 与 serde JSON DTO 字段语义一致，这里只做形态转换。 */
private fun toJsonState(r: ReviewStateRecord): ReviewStateJson = ReviewStateJson(
    mistakeId = r.mistakeId,
    phase = DomainDict.enumKey(r.phase.name),
    easeFactor = r.easeFactor,
    intervalDays = r.intervalDays.toInt(),
    repetitions = r.repetitions.toInt(),
    lapses = r.lapses.toInt(),
    dueAt = Instant.ofEpochSecond(r.dueAtUnix).toString(),
    lastReviewedAt = r.lastReviewedAtUnix?.let { Instant.ofEpochSecond(it).toString() },
)

/**
 * 所有 FFI 调用在此集中走 Dispatchers.IO；UI 只消费 StateFlow。
 * 跨边界只传 Unix 秒 / serde JSON 字符串，核心算法不在 Kotlin 复写。
 */
class AppViewModel(app: Application) : AndroidViewModel(app) {
    private val core = CoreProvider.get(app)
    private val prefs = app.getSharedPreferences("mistaka-settings", Context.MODE_PRIVATE)
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val ocrEngine by lazy { MlKitOcrEngine(app) }
    private val _ocrState = MutableStateFlow(OcrUiState())
    val ocrState: StateFlow<OcrUiState> = _ocrState.asStateFlow()
    private var ocrRequestId = 0

    private val _due = MutableStateFlow<List<DueItem>>(emptyList())
    val due: StateFlow<List<DueItem>> = _due.asStateFlow()

    private val _briefs = MutableStateFlow<List<MistakeBriefJson>>(emptyList())
    val briefs: StateFlow<List<MistakeBriefJson>> = _briefs.asStateFlow()

    private val _detail = MutableStateFlow<MistakeDetailJson?>(null)
    val detail: StateFlow<MistakeDetailJson?> = _detail.asStateFlow()

    private val _context = MutableStateFlow<AccountContextJson?>(null)
    val context: StateFlow<AccountContextJson?> = _context.asStateFlow()

    private val _stats = MutableStateFlow(StatsJson())
    val stats: StateFlow<StatsJson> = _stats.asStateFlow()

    private val _knowledgePoints = MutableStateFlow<List<KnowledgePointJson>>(emptyList())
    val knowledgePoints: StateFlow<List<KnowledgePointJson>> = _knowledgePoints.asStateFlow()
    private val _knowledgeStats = MutableStateFlow<List<KnowledgePointStatJson>>(emptyList())
    val knowledgeStats: StateFlow<List<KnowledgePointStatJson>> = _knowledgeStats.asStateFlow()
    private val _importSummary = MutableStateFlow<ImportSummary?>(null)
    val importSummary: StateFlow<ImportSummary?> = _importSummary.asStateFlow()
    private val _personalReport = MutableStateFlow<PersonalReportJson?>(null)
    val personalReport: StateFlow<PersonalReportJson?> = _personalReport.asStateFlow()
    private val _shadowCompare = MutableStateFlow<ShadowCompareJson?>(null)
    val shadowCompare: StateFlow<ShadowCompareJson?> = _shadowCompare.asStateFlow()

    private val _selectedIndex = MutableStateFlow(0)
    val selectedIndex: StateFlow<Int> = _selectedIndex.asStateFlow()

    private val _revealed = MutableStateFlow(false)
    val revealed: StateFlow<Boolean> = _revealed.asStateFlow()

    private val _completed = MutableStateFlow(0)
    val completed: StateFlow<Int> = _completed.asStateFlow()

    private val _busy = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = _busy.asStateFlow()

    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message.asStateFlow()

    private val _bookKeyword = MutableStateFlow("")
    val bookKeyword: StateFlow<String> = _bookKeyword.asStateFlow()

    private val _bookSubject = MutableStateFlow("")
    val bookSubject: StateFlow<String> = _bookSubject.asStateFlow()

    private val _bookStarredOnly = MutableStateFlow(false)
    val bookStarredOnly: StateFlow<Boolean> = _bookStarredOnly.asStateFlow()

    private val _statsDays = MutableStateFlow(30)
    val statsDays: StateFlow<Int> = _statsDays.asStateFlow()

    private val _form = MutableStateFlow(InboxForm())
    val form: StateFlow<InboxForm> = _form.asStateFlow()

    private val _editingId = MutableStateFlow<String?>(null)
    val editingId: StateFlow<String?> = _editingId.asStateFlow()

    private val _pendingImages = MutableStateFlow<List<PendingImage>>(emptyList())
    val pendingImages: StateFlow<List<PendingImage>> = _pendingImages.asStateFlow()

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    init {
        refreshAll()
    }

    private fun loadSettings(): AppSettings = AppSettings(
        dark = prefs.getBoolean("dark", false),
        fontScale = prefs.getFloat("fontScale", 1f),
        newLimit = prefs.getInt("newLimit", 15),
        masteredCheck = prefs.getBoolean("masteredCheck", false),
        againSameDay = prefs.getBoolean("againSameDay", true),
        notify = prefs.getBoolean("notify", true),
    )

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        val next = transform(_settings.value)
        _settings.value = next
        prefs.edit()
            .putBoolean("dark", next.dark)
            .putFloat("fontScale", next.fontScale)
            .putInt("newLimit", next.newLimit)
            .putBoolean("masteredCheck", next.masteredCheck)
            .putBoolean("againSameDay", next.againSameDay)
            .putBoolean("notify", next.notify)
            .apply()
    }

    fun clearMessage() { _message.value = null }

    private fun notifyError(e: Throwable, fallback: String) {
        _message.value = e.message?.takeIf { it.isNotBlank() } ?: fallback
    }

    /** 一次性拉齐上下文、待复习、错题本、统计。切账号/学期后也复用它。 */
    fun refreshAll() = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val ctx = json.decodeFromString<AccountContextJson>(core.context())
            val now = System.currentTimeMillis() / 1000
            val dueRecords = core.listDue(now)
            val dueItems = dueRecords.map { record ->
                val state = toJsonState(core.reviewState(record.id))
                DueItem(record, state)
            }.sortedBy { it.state.dueAt }
            _context.value = ctx
            _due.value = dueItems
            _selectedIndex.value = 0
            _revealed.value = false
            _completed.value = 0
            currentOpenedAt = System.currentTimeMillis()
            loadBriefsUnsafe()
            loadStatsUnsafe(_statsDays.value, ctx)
        }.onFailure { notifyError(it, "读取数据失败") }
    }

    private fun loadBriefsUnsafe() {
        val filter = MistakeFilterJson(
            subject = _bookSubject.value.ifBlank { null },
            starredOnly = _bookStarredOnly.value,
            keyword = _bookKeyword.value.ifBlank { null },
        )
        _briefs.value = json.decodeFromString<List<MistakeBriefJson>>(
            core.listBriefs(json.encodeToString(filter))
        )
    }

    private fun loadStatsUnsafe(days: Int, ctx: AccountContextJson? = _context.value) {
        val now = System.currentTimeMillis() / 1000
        val from = if (days == 0 && ctx != null) {
            TimeFmt.rfc3339ToEpoch(ctx.term.startDate + "T00:00:00Z").takeIf { it > 0 }
                ?: now - 30 * 86400L
        } else {
            now - days * 86400L
        }
        _stats.value = json.decodeFromString<StatsJson>(core.stats(from, now))
    }

    fun reloadBriefs() = viewModelScope.launch(Dispatchers.IO) {
        runCatching { loadBriefsUnsafe() }.onFailure { notifyError(it, "读取错题本失败") }
    }

    fun setBookKeyword(value: String) {
        _bookKeyword.value = value
        reloadBriefs()
    }

    fun setBookSubject(value: String) {
        _bookSubject.value = value
        reloadBriefs()
    }

    fun setBookStarredOnly(value: Boolean) {
        _bookStarredOnly.value = value
        reloadBriefs()
    }

    fun setStatsDays(days: Int) {
        _statsDays.value = days
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { loadStatsUnsafe(days) }.onFailure { notifyError(it, "读取统计失败") }
        }
    }

    private val _answerVerdict = MutableStateFlow<AnswerVerdictJson?>(null)
    val answerVerdict: StateFlow<AnswerVerdictJson?> = _answerVerdict.asStateFlow()

    private var currentOpenedAt = System.currentTimeMillis()

    fun selectDue(index: Int) {
        _selectedIndex.value = index.coerceIn(0, (_due.value.size - 1).coerceAtLeast(0))
        _revealed.value = false
        _answerVerdict.value = null
        currentOpenedAt = System.currentTimeMillis()
    }

    fun setRevealed(value: Boolean) {
        _revealed.value = value
        if (!value || _answerVerdict.value != null) return
        val item = _due.value.getOrNull(_selectedIndex.value) ?: return
        val expected = item.record.correctAnswer
        val actual = item.record.myAnswer
        if (expected.isBlank() || actual.isBlank()) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                _answerVerdict.value = json.decodeFromString<AnswerVerdictJson>(
                    core.judgeAnswer(expected, actual)
                )
            }.onFailure { _answerVerdict.value = null }
        }
    }

    fun gradeCurrent(gradeKey: String) = viewModelScope.launch(Dispatchers.IO) {
        val item = _due.value.getOrNull(_selectedIndex.value) ?: return@launch
        val elapsedMs = (System.currentTimeMillis() - currentOpenedAt).toInt().coerceAtLeast(0)
        currentOpenedAt = System.currentTimeMillis()
        _busy.value = true
        runCatching {
            val grade = Grade.valueOf(gradeKey.uppercase(Locale.US))
            val verdict = _answerVerdict.value
            val userCorrect = gradeKey.equals("good", true) || gradeKey.equals("easy", true)
            val source = when {
                verdict == null -> "self"
                verdict.correct == userCorrect -> "objective"
                else -> "overridden"
            }
            val next = core.submitReviewWithSource(item.record.id, grade, elapsedMs.toUInt(), source)
            val local = java.time.Instant.ofEpochSecond(next.dueAtUnix)
                .atZone(java.time.ZoneId.systemDefault())
                .format(java.time.format.DateTimeFormatter.ofPattern("MM-dd HH:mm"))
            _message.value = "下次复习：$local · ${when (source) { "objective" -> "客观判定一致"; "overridden" -> "已覆盖客观判定"; else -> "自评" }}"
            _revealed.value = false
            _answerVerdict.value = null
            _completed.value = _completed.value + 1
            refreshAllUnsafe()
        }.onFailure { notifyError(it, "提交判分失败") }
        _busy.value = false
    }

    private fun refreshAllUnsafe() {
        val ctx = json.decodeFromString<AccountContextJson>(core.context())
        val now = System.currentTimeMillis() / 1000
        val dueItems = core.listDue(now).map { record ->
            val state = toJsonState(core.reviewState(record.id))
            DueItem(record, state)
        }.sortedBy { it.state.dueAt }
        _context.value = ctx
        _due.value = dueItems
        _selectedIndex.value = 0
        currentOpenedAt = System.currentTimeMillis()
        loadBriefsUnsafe()
        loadStatsUnsafe(_statsDays.value, ctx)
        loadKnowledgeUnsafe()
        loadPersonalReportUnsafe()
    }

    private fun loadPersonalReportUnsafe() {
        runCatching {
            _personalReport.value = json.decodeFromString<PersonalReportJson>(core.personalReport())
            _shadowCompare.value = json.decodeFromString<ShadowCompareJson>(core.shadowCompare())
        }.onFailure { _personalReport.value = null; _shadowCompare.value = null }
    }

    private fun loadKnowledgeUnsafe() {
        runCatching {
            _knowledgePoints.value = json.decodeFromString<List<KnowledgePointJson>>(core.listKnowledgePoints())
            _knowledgeStats.value = json.decodeFromString<List<KnowledgePointStatJson>>(core.knowledgePointStats())
        }.onFailure { _knowledgePoints.value = emptyList(); _knowledgeStats.value = emptyList() }
    }

    fun reloadKnowledge() = viewModelScope.launch(Dispatchers.IO) {
        runCatching { loadKnowledgeUnsafe() }.onFailure { notifyError(it, "读取知识点失败") }
    }

    fun createKnowledgePoint(name: String, parentId: String?) = viewModelScope.launch(Dispatchers.IO) {
        val input = buildJsonObject {
            put("name", JsonPrimitive(name.trim()))
            if (parentId != null) put("parent_id", JsonPrimitive(parentId))
            put("sort_order", JsonPrimitive(0))
        }.toString()
        runCatching { core.createKnowledgePoint(input) }
            .onSuccess { reloadKnowledge() }
            .onFailure { notifyError(it, "添加知识点失败") }
    }

    fun importData(content: String, format: String, policy: String = "merge") =
        viewModelScope.launch(Dispatchers.IO) {
            _busy.value = true
            runCatching {
                val preview = json.decodeFromString<ImportPreviewJson>(core.importPreview(content, format))
                val result = json.decodeFromString<ImportResultJson>(core.applyImport(content, format, policy))
                _importSummary.value = ImportSummary(
                    total = preview.total,
                    newCount = preview.newCount,
                    duplicates = preview.duplicateCount,
                    inserted = result.inserted,
                    updated = result.updated,
                    skipped = result.skipped,
                    knowledgePointsAdded = result.knowledgePointsAdded,
                )
                reloadKnowledge()
                refreshAllUnsafe()
                _message.value = "导入完成：新增 ${result.inserted}，更新 ${result.updated}，跳过 ${result.skipped}"
            }.onFailure { notifyError(it, "导入失败") }
            _busy.value = false
        }

    fun deleteKnowledgePoint(id: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching { core.deleteKnowledgePoint(id) }
            .onSuccess {
                updateForm { it.copy(knowledgePointIds = it.knowledgePointIds.filter { pid -> pid != id }) }
                reloadKnowledge()
            }
            .onFailure { notifyError(it, "删除知识点失败") }
    }

    fun toggleStar(id: String, starred: Boolean) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            core.setStarred(id, starred)
            loadBriefsUnsafe()
            val current = _due.value.find { it.record.id == id }
            if (current != null) {
                _due.value = _due.value.map { item ->
                    if (item.record.id == id) item.copy(record = item.record.copy(starred = starred)) else item
                }
            }
        }.onFailure { notifyError(it, "收藏失败") }
    }

    fun openDetail(id: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching { _detail.value = json.decodeFromString(core.detail(id)) }
            .onFailure { notifyError(it, "读取详情失败") }
    }

    fun closeDetail() { _detail.value = null }

    fun gotoReviewFromDetail(id: String) {
        closeDetail()
        viewModelScope.launch(Dispatchers.IO) {
            val index = _due.value.indexOfFirst { it.record.id == id }
            if (index >= 0) {
                withContext(Dispatchers.Main) { _selectedIndex.value = index }
            } else {
                _message.value = "这道题当前不在今日队列"
            }
        }
    }

    // ---------------- 录入 / 编辑 ----------------

    fun updateForm(transform: (InboxForm) -> InboxForm) {
        _form.value = transform(_form.value)
    }

    fun addTag(raw: String) {
        val tag = raw.trim()
        if (tag.isEmpty()) return
        if (tag !in _form.value.tags) updateForm { it.copy(tags = it.tags + tag) }
    }

    fun removeTag(tag: String) = updateForm { it.copy(tags = it.tags - tag) }

    fun addPendingImage(name: String, mime: String, bytes: ByteArray) {
        _pendingImages.value = _pendingImages.value + PendingImage(name, mime, bytes)
    }

    fun removePendingImage(name: String) {
        _pendingImages.value = _pendingImages.value.filterNot { it.name == name }
    }

    fun clearOcr() {
        ocrRequestId += 1
        _ocrState.value = OcrUiState()
    }

    fun recognizePendingImage() = viewModelScope.launch(Dispatchers.IO) {
        val image = _pendingImages.value.firstOrNull()
        if (image == null) {
            _ocrState.value = OcrUiState(phase = "failed", error = "请先选择一张题目图片。")
            return@launch
        }
        val requestId = ++ocrRequestId
        _ocrState.value = OcrUiState(phase = "recognizing")
        try {
            val payload = withTimeout(30_000) { ocrEngine.recognize(image.bytes) }
            if (requestId != ocrRequestId) return@launch
            val draft = json.decodeFromString<MistakeDraftJson>(core.parseOcrDraft(json.encodeToString(payload)))
            if (requestId != ocrRequestId) return@launch
            if (draft.title.value.isNotBlank()) updateForm { it.copy(title = draft.title.value) }
            if (draft.stem.value.isNotBlank()) updateForm { it.copy(stem = draft.stem.value) }
            if (draft.analysis.value.isNotBlank()) updateForm { it.copy(analysis = draft.analysis.value) }
            val low = draft.overallConfidence < 0.6f || draft.warnings.any { it == "low_confidence" || it == "empty_result" }
            _ocrState.value = OcrUiState(
                phase = if (low) "failed" else "review",
                rawText = payload.rawText,
                confidence = draft.overallConfidence,
                warnings = draft.warnings,
                needsReview = draft.stem.needsReview || draft.title.needsReview || draft.analysis.needsReview,
                error = if (low) "识别置信度较低，已保留原文供对照。请核对原图后手动填写，或重拍一张。" else "",
            )
        } catch (e: TimeoutCancellationException) {
            if (requestId == ocrRequestId) {
                _ocrState.value = OcrUiState(phase = "failed", error = "识别超过 30 秒，已停止等待。原图仍可用，请手动录入或重拍更清晰的图片。")
            }
        } catch (e: Exception) {
            if (requestId == ocrRequestId) {
                _ocrState.value = OcrUiState(phase = "failed", error = "识别未完成，原图仍可用。请手动录入或稍后重试。")
            }
        }
    }

    fun startEdit(id: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val d = json.decodeFromString<MistakeDetailJson>(core.detail(id))
            _form.value = InboxForm(
                subject = d.mistake.subject,
                title = d.mistake.title,
                stem = d.mistake.stem,
                myAnswer = d.mistake.myAnswer,
                correctAnswer = d.mistake.correctAnswer,
                analysis = d.mistake.analysis,
                errorKind = d.mistake.errorKind,
                difficulty = d.mistake.difficulty.coerceIn(1, 5),
                tags = d.mistake.tags,
            )
            _editingId.value = id
            _pendingImages.value = emptyList()
        }.onFailure { notifyError(it, "载入编辑内容失败") }
    }

    fun resetForm() {
        _form.value = InboxForm()
        _editingId.value = null
        _pendingImages.value = emptyList()
    }

    fun saveMistake() = viewModelScope.launch(Dispatchers.IO) {
        val form = _form.value
        if (form.title.isBlank() || form.stem.isBlank()) {
            _message.value = "题目名称与题干不能为空"
            return@launch
        }
        _busy.value = true
        runCatching {
            val editing = _editingId.value
            val saved = if (editing == null) {
                core.createMistake(json.encodeToString(form))
            } else {
                core.updateMistake(editing, json.encodeToString(form))
            }
            _pendingImages.value.forEach { core.addImage(saved.id, it.mime, it.bytes) }
            _message.value = if (editing == null) "已录入《${saved.title}》，今天进入复习队列" else "已更新《${saved.title}》"
            resetForm()
            refreshAllUnsafe()
        }.onFailure { notifyError(it, "保存失败") }
        _busy.value = false
    }

    // ---------------- 账号与学期 ----------------

    fun createAccount(name: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val account = json.decodeFromString<AccountJson>(core.createAccount(name.trim()))
            val terms = json.decodeFromString<List<TermJson>>(core.listAccountTerms(account.id))
            if (terms.isNotEmpty()) {
                json.decodeFromString<AccountContextJson>(core.switchContext(account.id, terms[0].id))
            }
            refreshAllUnsafe()
            _message.value = "已创建账号「${account.displayName}」"
        }.onFailure { notifyError(it, "创建账号失败") }
    }

    fun createTerm(input: TermInputJson) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val term = json.decodeFromString<TermJson>(core.createTerm(json.encodeToString(input)))
            refreshAllUnsafe()
            _message.value = "已创建学期「${term.name}」"
        }.onFailure { notifyError(it, "创建学期失败") }
    }

    fun switchContext(accountId: String, termId: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            json.decodeFromString<AccountContextJson>(core.switchContext(accountId, termId))
            refreshAllUnsafe()
            _message.value = "已切换数据空间"
        }.onFailure { notifyError(it, "切换失败") }
    }

    fun switchAccount(accountId: String) = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val terms = json.decodeFromString<List<TermJson>>(core.listAccountTerms(accountId))
            if (terms.isEmpty()) throw IllegalStateException("该账号没有可用学期")
            json.decodeFromString<AccountContextJson>(core.switchContext(accountId, terms[0].id))
            refreshAllUnsafe()
            _message.value = "已切换账号"
        }.onFailure { notifyError(it, "切换账号失败") }
    }

    // ---------------- 导出与备份 ----------------

    private fun exportDir(): File = File(getApplication<Application>().filesDir, "exports").apply { mkdirs() }

    fun exportJson() = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val text = core.exportJson()
            val file = File(exportDir(), "mistaka-${System.currentTimeMillis()}.json")
            file.writeText(text)
            _message.value = "已导出 JSON：${file.name}"
        }.onFailure { notifyError(it, "导出失败") }
    }

    fun exportCsv() = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val text = core.exportCsv()
            val file = File(exportDir(), "mistaka-${System.currentTimeMillis()}.csv")
            file.writeText(text)
            _message.value = "已导出 CSV：${file.name}"
        }.onFailure { notifyError(it, "导出失败") }
    }

    fun backup() = viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val file = File(exportDir(), "mistaka-backup-${System.currentTimeMillis()}.db")
            core.backup(file.absolutePath)
            _message.value = "已备份数据库：${file.name}"
        }.onFailure { notifyError(it, "备份失败") }
    }
}
