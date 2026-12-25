package com.example.mistaka

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Rust core 的 DTO 用 serde snake_case 输出；这里只做反序列化映射，
 * 业务数据仍由 core 生产，Kotlin 不在这里造任何 mock。
 */
@Serializable
data class AttachmentJson(
    val id: String,
    @SerialName("rel_path") val relPath: String,
    val mime: String,
)

@Serializable
data class MistakeJson(
    val id: String,
    val subject: String,
    val title: String,
    val stem: String,
    @SerialName("my_answer") val myAnswer: String = "",
    @SerialName("correct_answer") val correctAnswer: String = "",
    val analysis: String = "",
    @SerialName("error_kind") val errorKind: String = "unknown",
    val difficulty: Int = 1,
    val tags: List<String> = emptyList(),
    val attachments: List<AttachmentJson> = emptyList(),
    val starred: Boolean = false,
    @SerialName("created_at") val createdAt: String = "",
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class ReviewStateJson(
    @SerialName("mistake_id") val mistakeId: String,
    val phase: String,
    @SerialName("ease_factor") val easeFactor: Double,
    @SerialName("interval_days") val intervalDays: Int,
    val repetitions: Int,
    val lapses: Int,
    @SerialName("due_at") val dueAt: String,
    @SerialName("last_reviewed_at") val lastReviewedAt: String? = null,
)

@Serializable
data class MistakeBriefJson(
    val mistake: MistakeJson,
    val state: ReviewStateJson,
)

@Serializable
data class ReviewLogJson(
    val id: String,
    @SerialName("mistake_id") val mistakeId: String,
    @SerialName("graded_at") val gradedAt: String,
    val grade: String,
    val correct: Boolean,
    @SerialName("elapsed_ms") val elapsedMs: Long,
)

@Serializable
data class MistakeDetailJson(
    val mistake: MistakeJson,
    val state: ReviewStateJson,
    val history: List<ReviewLogJson> = emptyList(),
)

@Serializable
data class CountJson(
    val key: String,
    val label: String,
    val count: Int,
)

@Serializable
data class TagStatJson(
    val tag: String,
    val count: Int,
    val mastered: Int,
    val rate: Double,
)

@Serializable
data class MasteryPointJson(
    val week: String,
    val reviews: Int,
    val correct: Int,
    val rate: Double,
)

@Serializable
data class StatsJson(
    val total: Int = 0,
    @SerialName("due_today") val dueToday: Int = 0,
    val mastered: Int = 0,
    @SerialName("by_subject") val bySubject: List<CountJson> = emptyList(),
    @SerialName("by_error_kind") val byErrorKind: List<CountJson> = emptyList(),
    @SerialName("weak_tags_top10") val weakTags: List<TagStatJson> = emptyList(),
    @SerialName("mastery_series") val masterySeries: List<MasteryPointJson> = emptyList(),
)

@Serializable
data class AccountJson(
    val id: String,
    @SerialName("display_name") val displayName: String,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class TermJson(
    val id: String,
    @SerialName("account_id") val accountId: String,
    val name: String,
    @SerialName("start_date") val startDate: String,
    @SerialName("end_date") val endDate: String,
    @SerialName("created_at") val createdAt: String = "",
)

@Serializable
data class AccountContextJson(
    val account: AccountJson,
    val term: TermJson,
    val terms: List<TermJson> = emptyList(),
    val accounts: List<AccountJson> = emptyList(),
)

/** 录入表单跨步骤持有；保存时转为 core 的 MistakeInput JSON。 */
@Serializable
data class InboxForm(
    val subject: String = "math",
    val title: String = "",
    val stem: String = "",
    @SerialName("my_answer") val myAnswer: String = "",
    @SerialName("correct_answer") val correctAnswer: String = "",
    val analysis: String = "",
    @SerialName("error_kind") val errorKind: String = "careless",
    val difficulty: Int = 3,
    val tags: List<String> = emptyList(),
    @SerialName("knowledge_point_ids") val knowledgePointIds: List<String> = emptyList(),
)

@Serializable
data class KnowledgePointJson(
    val id: String,
    val name: String,
    @SerialName("parent_id") val parentId: String? = null,
    @SerialName("sort_order") val sortOrder: Int = 0,
)

@Serializable
data class KnowledgePointStatJson(
    val point: KnowledgePointJson,
    val count: Long,
    val mastered: Long,
    val rate: Double,
)

@Serializable
data class ImportPreviewJson(
    val total: Int,
    @SerialName("new_count") val newCount: Int,
    @SerialName("duplicate_count") val duplicateCount: Int,
    @SerialName("exact_count") val exactCount: Int,
    @SerialName("likely_count") val likelyCount: Int,
)

@Serializable
data class ImportResultJson(
    val inserted: Int,
    val updated: Int,
    val skipped: Int,
    @SerialName("knowledge_points_added") val knowledgePointsAdded: Int,
)

@Serializable
data class CountItemJson(
    val key: String,
    val label: String,
    val count: Long,
)

@Serializable
data class PersonalReportJson(
    @SerialName("account_name") val accountName: String,
    @SerialName("term_name") val termName: String,
    @SerialName("generated_at") val generatedAt: String,
    @SerialName("total_mistakes") val totalMistakes: Long,
    @SerialName("new_mistakes") val newMistakes: Long,
    val mastered: Long,
    @SerialName("due_today") val dueToday: Long,
    @SerialName("review_count") val reviewCount: Long,
    @SerialName("correct_count") val correctCount: Long,
    val accuracy: Double,
    @SerialName("by_subject") val bySubject: List<CountItemJson> = emptyList(),
    @SerialName("by_error_kind") val byErrorKind: List<CountItemJson> = emptyList(),
    @SerialName("weak_knowledge_points") val weakKnowledgePoints: List<KnowledgePointStatJson> = emptyList(),
    val weekly: List<MasteryPointJson> = emptyList(),
    val suggestions: List<String> = emptyList(),
)

@Serializable
data class ShadowCompareJson(
    val reviews: Long,
    @SerialName("calibrated_reviews") val calibratedReviews: Long,
    @SerialName("fsrs_brier") val fsrsBrier: Double,
    @SerialName("fsrs_calibrated_accuracy") val fsrsCalibratedAccuracy: Double,
    @SerialName("actual_accuracy") val actualAccuracy: Double,
    @SerialName("target_retention") val targetRetention: Double,
    val recommendation: String,
)

data class ImportSummary(
    val total: Int,
    val newCount: Int,
    val duplicates: Int,
    val inserted: Int,
    val updated: Int,
    val skipped: Int,
    val knowledgePointsAdded: Int,
)

@Serializable
data class TermInputJson(
    val name: String,
    @SerialName("start_date") val startDate: String,
    @SerialName("end_date") val endDate: String,
)

/** 文档字典：与 crates/core/src/model.rs 的 snake_case 值一致。 */
object DomainDict {
    /** UniFFI 枚举名是 PascalCase（ConceptGap），core serde key 是 snake_case。 */
    fun enumKey(name: String): String =
        name.replace(Regex("([a-z0-9])([A-Z])"), "$1_$2").lowercase(Locale.US)

    val subjects = listOf(
        "math" to "数学" to "5B5BD6",
        "chinese" to "语文" to "E05C5C",
        "english" to "英语" to "3B8FD9",
        "physics" to "物理" to "16A97A",
        "chemistry" to "化学" to "E39B32",
        "biology" to "生物" to "16A97A",
        "other" to "其他" to "9AA3B5",
    )

    val kinds = listOf(
        "careless" to "粗心",
        "concept_gap" to "概念不清",
        "calculation" to "计算错误",
        "misread" to "审题失误",
        "unknown" to "未归类",
    )

    val phases = listOf(
        "new" to "新题",
        "learning" to "学习中",
        "reviewing" to "复习中",
        "mastered" to "已掌握",
        "lapsed" to "已遗忘",
    )

    val grades = listOf(
        "again" to "又错了" to "10 分钟后",
        "hard" to "有点难" to "1 天后",
        "good" to "掌握了" to "3 天后",
        "easy" to "太简单" to "7 天后",
    )

    fun subjectLabel(key: String) = subjects.firstOrNull { it.first.first == key }?.first?.second ?: "其他"
    fun subjectColor(key: String) = subjects.firstOrNull { it.first.first == key }?.second ?: "9AA3B5"
    fun kindLabel(key: String) = kinds.firstOrNull { it.first == key }?.second ?: "未归类"
    fun phaseLabel(key: String) = phases.firstOrNull { it.first == key }?.second ?: "新题"
    fun gradeLabel(key: String) = grades.firstOrNull { it.first.first == key }?.first?.second ?: key
    fun gradeInterval(key: String) = grades.firstOrNull { it.first.first == key }?.second ?: ""
}

/** 跨语言只传 Unix 秒 / RFC3339，显示格式在宿主侧处理。 */
object TimeFmt {
    private val zone = ZoneId.systemDefault()
    private val md = DateTimeFormatter.ofPattern("MM-dd", Locale.CHINA)
    private val mdHm = DateTimeFormatter.ofPattern("MM-dd HH:mm", Locale.CHINA)

    fun rfc3339ToEpoch(value: String): Long = runCatching { Instant.parse(value).epochSecond }.getOrDefault(0L)

    fun day(value: String): String = runCatching {
        Instant.parse(value).atZone(zone).format(md)
    }.getOrDefault(value.take(10))

    fun dayTime(value: String): String = runCatching {
        Instant.parse(value).atZone(zone).format(mdHm)
    }.getOrDefault(value.take(16))

    /** 列表/详情里的「下次」文案，与到期时刻严格对应。 */
    fun dueLabel(value: String): String {
        val seconds = rfc3339ToEpoch(value)
        if (seconds == 0L) return "—"
        val dueDay = Instant.ofEpochSecond(seconds).atZone(zone).toLocalDate()
        val today = LocalDate.now(zone)
        return when {
            dueDay.isBefore(today) -> "已逾期 · ${md.format(dueDay)}"
            dueDay == today -> "今天"
            dueDay == today.plusDays(1) -> "明天"
            else -> md.format(dueDay)
        }
    }
}
