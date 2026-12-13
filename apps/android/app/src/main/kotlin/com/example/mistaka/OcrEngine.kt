package com.example.mistaka

import android.app.Application
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import androidx.exifinterface.media.ExifInterface
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.chinese.ChineseTextRecognizerOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.tasks.await
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import java.io.ByteArrayInputStream
import java.nio.ByteBuffer
import java.time.Instant
import java.util.UUID
import kotlin.math.max

/** 与 core::ocr::OcrBlock 的 serde 字段一一对应。 */
@Serializable
data class OcrBlockJson(
    val text: String,
    val x: Int,
    val y: Int,
    val w: Int,
    val h: Int,
    val confidence: Float = 0f,
    @SerialName("line_order") val lineOrder: Int = 0,
)

/** 与 core::ocr::OcrPayload 的 serde 字段一一对应。 */
@Serializable
data class OcrPayloadJson(
    @SerialName("attachment_id") val attachmentId: String,
    val engine: String,
    val lang: String,
    @SerialName("raw_text") val rawText: String,
    val blocks: List<OcrBlockJson> = emptyList(),
    val confidence: Float = 0f,
    @SerialName("captured_at") val capturedAt: String,
)

/** 与 core::ocr::DraftField 一一对应。 */
@Serializable
data class DraftFieldJson(
    val value: String,
    val source: String,
    val confidence: Float,
    @SerialName("needs_review") val needsReview: Boolean,
)

/** 与 core::ocr::MistakeDraft 一一对应；答案字段由 core 永远留空。 */
@Serializable
data class MistakeDraftJson(
    @SerialName("attachment_id") val attachmentId: String,
    val title: DraftFieldJson,
    val stem: DraftFieldJson,
    @SerialName("my_answer") val myAnswer: DraftFieldJson,
    @SerialName("correct_answer") val correctAnswer: DraftFieldJson,
    val analysis: DraftFieldJson,
    @SerialName("subject_hint") val subjectHint: String? = null,
    @SerialName("tag_hints") val tagHints: List<String> = emptyList(),
    @SerialName("formula_slots") val formulaSlots: List<FormulaSlotJson> = emptyList(),
    @SerialName("overall_confidence") val overallConfidence: Float,
    val warnings: List<String> = emptyList(),
)

@Serializable
data class FormulaSlotJson(
    @SerialName("block_index") val blockIndex: Int,
    val snippet: String,
    val placeholder: String,
)

/** Android 宿主 OCR 引擎：bundled 中文模型，结果只组装为 OcrPayload JSON。 */
class MlKitOcrEngine(application: Application) {
    private val recognizer = TextRecognition.getClient(ChineseTextRecognizerOptions.Builder().build())
    private val app = application.applicationContext

    suspend fun recognize(bytes: ByteArray): OcrPayloadJson = withContext(Dispatchers.IO) {
        val bitmap = decodeBitmap(bytes)
        val image = InputImage.fromBitmap(bitmap, 0)
        val text = recognizer.process(image).await()
        val blocks = text.textBlocks.mapIndexed { index, block ->
            OcrBlockJson(
                text = block.text,
                x = block.boundingBox?.left ?: 0,
                y = block.boundingBox?.top ?: 0,
                w = block.boundingBox?.width() ?: 0,
                h = block.boundingBox?.height() ?: 0,
                confidence = block.lines.firstOrNull()?.confidence ?: 0f,
                lineOrder = index,
            )
        }
        val confidence = if (blocks.isEmpty()) 0f
        else blocks.map { it.confidence }.sum() / blocks.size
        OcrPayloadJson(
            attachmentId = UUID.randomUUID().toString(),
            engine = "mlkit",
            lang = "chinese",
            rawText = text.text,
            blocks = blocks,
            confidence = confidence,
            capturedAt = Instant.now().toString(),
        )
    }

    private fun decodeBitmap(bytes: ByteArray): Bitmap {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        val sample = max(1, max(bounds.outWidth, bounds.outHeight) / 2000)
        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val raw = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            ?: throw IllegalArgumentException("图片解码失败")
        val rotation = try {
            ExifInterface(ByteArrayInputStream(bytes)).getAttributeInt(
                ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL
            )
        } catch (_: Exception) {
            ExifInterface.ORIENTATION_NORMAL
        }
        if (rotation == ExifInterface.ORIENTATION_NORMAL) return raw
        val degrees = when (rotation) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> return raw
        }
        val matrix = Matrix().apply { postRotate(degrees) }
        val rotated = Bitmap.createBitmap(raw, 0, 0, raw.width, raw.height, matrix, true)
        if (rotated !== raw) raw.recycle()
        return rotated
    }
}
