package com.example.mistaka.ui

import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Checkbox
import androidx.compose.material3.TextButton
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import android.Manifest
import androidx.core.content.FileProvider
import com.example.mistaka.AppViewModel
import com.example.mistaka.DomainDict
import java.io.File

@Composable
fun InboxScreen(vm: AppViewModel, onDone: () -> Unit) {
    val c = LocalAppColors.current
    val form by vm.form.collectAsState()
    val editing by vm.editingId.collectAsState()
    val images by vm.pendingImages.collectAsState()
    val busy by vm.busy.collectAsState()
    val knowledgePoints by vm.knowledgePoints.collectAsState()
    var kpNameDraft by remember { mutableStateOf("") }
    val ocr by vm.ocrState.collectAsState()
    var step by remember { mutableStateOf(1) }
    var tagDraft by remember { mutableStateOf("") }
    var showPreview by remember { mutableStateOf(true) }
    val context = LocalContext.current

    var activeMathField by remember { mutableStateOf(MathField.STEM) }
    var formulaMode by remember { mutableStateOf("visual") }
    var titleValue by remember { mutableStateOf(TextFieldValue(form.title)) }
    var stemValue by remember { mutableStateOf(TextFieldValue(form.stem)) }
    var myAnswerValue by remember { mutableStateOf(TextFieldValue(form.myAnswer)) }
    var correctAnswerValue by remember { mutableStateOf(TextFieldValue(form.correctAnswer)) }
    var analysisValue by remember { mutableStateOf(TextFieldValue(form.analysis)) }

    LaunchedEffect(form) {
        if (titleValue.text != form.title) titleValue = titleValue.copy(text = form.title)
        if (stemValue.text != form.stem) stemValue = stemValue.copy(text = form.stem)
        if (myAnswerValue.text != form.myAnswer) myAnswerValue = myAnswerValue.copy(text = form.myAnswer)
        if (correctAnswerValue.text != form.correctAnswer) correctAnswerValue = correctAnswerValue.copy(text = form.correctAnswer)
        if (analysisValue.text != form.analysis) analysisValue = analysisValue.copy(text = form.analysis)
    }

    fun valueFor(field: MathField) = when (field) {
        MathField.TITLE -> titleValue
        MathField.STEM -> stemValue
        MathField.MY_ANSWER -> myAnswerValue
        MathField.CORRECT_ANSWER -> correctAnswerValue
        MathField.ANALYSIS -> analysisValue
    }
    fun updateValue(field: MathField, value: TextFieldValue) {
        when (field) {
            MathField.TITLE -> { titleValue = value; vm.updateForm { it.copy(title = value.text) } }
            MathField.STEM -> { stemValue = value; vm.updateForm { it.copy(stem = value.text) } }
            MathField.MY_ANSWER -> { myAnswerValue = value; vm.updateForm { it.copy(myAnswer = value.text) } }
            MathField.CORRECT_ANSWER -> { correctAnswerValue = value; vm.updateForm { it.copy(correctAnswer = value.text) } }
            MathField.ANALYSIS -> { analysisValue = value; vm.updateForm { it.copy(analysis = value.text) } }
        }
    }
    fun insertMath(template: String) {
        updateValue(activeMathField, MathKeyboardSpec.insert(valueFor(activeMathField), template))
    }
    fun nextMathPlaceholder() {
        MathKeyboardSpec.nextPlaceholder(valueFor(activeMathField))?.let { updateValue(activeMathField, it) }
    }

    var cameraFile by remember { mutableStateOf<File?>(null) }
    var cameraDenied by remember { mutableStateOf(false) }
    val takePicture = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        if (ok) cameraFile?.let { file ->
            vm.addPendingImage(file.name, "image/jpeg", file.readBytes())
        }
    }
    val requestCamera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            val file = File.createTempFile("mistaka-", ".jpg", context.cacheDir)
            cameraFile = file
            val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
            takePicture.launch(uri)
        } else {
            cameraDenied = true
        }
    }
    val pickImage = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) {
            val mime = context.contentResolver.getType(uri) ?: "image/jpeg"
            val name = "photo-${System.currentTimeMillis()}"
            context.contentResolver.openInputStream(uri)?.use { stream ->
                vm.addPendingImage(name, mime, stream.readBytes())
            }
        }
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
            AppHeader(
                eyebrow = "学习", title = if (editing != null) "编辑错题" else "录入错题",
                sub = "拍照或手写，结构化后进入复习队列",
            )

            Row(modifier = Modifier.fillMaxWidth().padding(bottom = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                repeat(3) { index ->
                    Box(modifier = Modifier.weight(1f).height(4.dp).clip(RoundedCornerShape(4.dp))
                        .background(if (step >= index + 1) c.primary else c.line))
                    if (index < 2) Spacer(Modifier.width(6.dp))
                }
                Text(
                    when (step) { 1 -> "① 题目与答案"; 2 -> "② 归因标注"; else -> "③ 确认保存" },
                    color = c.text3, fontSize = 10.5.sp, modifier = Modifier.padding(start = 10.dp),
                )
            }

            if (step == 1) {
                AppCard {
                    Column(modifier = Modifier.padding(15.dp)) {
                        BlockTitle("▣", "先拍下题目")
                        Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                            PhotoButton("拍照录入", "系统相机 · 原图", modifier = Modifier.weight(1f)) {
                                requestCamera.launch(Manifest.permission.CAMERA)
                            }
                            PhotoButton("从相册选", "Photo Picker · 原图", modifier = Modifier.weight(1f)) { pickImage.launch("image/*") }
                        }
                        if (cameraDenied) {
                            Text("相机权限被拒绝：仍可从相册选择图片，或到系统设置开启相机权限。",
                                color = c.warn, fontSize = 10.5.sp, modifier = Modifier.padding(top = 6.dp))
                        }
                        if (images.isNotEmpty()) {
                            Text("已选 ${images.size} 张：${images.joinToString("、") { it.name }}",
                                color = c.text3, fontSize = 10.5.sp, modifier = Modifier.padding(top = 9.dp))
                        }
                        OutlinedButton(
                            onClick = { vm.recognizePendingImage() },
                            enabled = images.isNotEmpty() && ocr.phase != "recognizing",
                            modifier = Modifier.padding(top = 8.dp),
                        ) {
                            Text(if (ocr.phase == "recognizing") "识别中…（30 秒超时，可取消）" else "识别第一张并预填", fontSize = 11.sp)
                        }
                        Text("只预填题干与解析；我的答案 / 正确答案永远留空",
                            color = c.text3, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp))
                        if (ocr.phase != "idle") {
                            Column(
                                modifier = Modifier.padding(top = 8.dp).clip(RoundedCornerShape(10.dp))
                                    .background(if (ocr.phase == "failed") c.warnSoft else c.surface3)
                                    .border(1.dp, if (ocr.phase == "review") c.primary else c.line2, RoundedCornerShape(10.dp))
                                    .padding(10.dp),
                            ) {
                                when (ocr.phase) {
                                    "recognizing" -> {
                                        Text("正在本机识别…可取消，结果不会直接写库。", color = c.text2, fontSize = 11.sp)
                                        TextButton(onClick = { vm.clearOcr() }) { Text("取消识别", fontSize = 10.5.sp) }
                                    }
                                    "review" -> {
                                        Text("校对态 · 整体置信度 ${(ocr.confidence * 100).toInt()}%",
                                            color = c.primary, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                                        if (ocr.warnings.any { it == "formula_detected" }) {
                                            Text("检测到公式 · 用下方二维编辑器补全 $□$", color = c.warn, fontSize = 10.5.sp)
                                        }
                                        if (ocr.warnings.any { it == "multi_question_suspected" }) {
                                            Text("疑似整页多题 · 一次只录一道", color = c.warn, fontSize = 10.5.sp)
                                        }
                                        if (ocr.needsReview) {
                                            Text("黄色字段请重点核对", color = c.warn, fontSize = 10.5.sp)
                                        }
                                        if (ocr.rawText.isNotBlank()) {
                                            Text("OCR 原文：${ocr.rawText.take(180)}", color = c.text3, fontSize = 10.sp,
                                                modifier = Modifier.padding(top = 5.dp))
                                        }
                                        TextButton(onClick = { vm.clearOcr() }) { Text("清除预填结果", fontSize = 10.5.sp) }
                                    }
                                    "failed" -> {
                                        Text(ocr.error.ifBlank { "识别未完成，请手动录入。" }, color = c.warn, fontSize = 11.sp)
                                        if (ocr.rawText.isNotBlank()) {
                                            Text("OCR 原文：${ocr.rawText.take(180)}", color = c.text3, fontSize = 10.sp,
                                                modifier = Modifier.padding(top = 5.dp))
                                        }
                                        TextButton(onClick = { vm.clearOcr() }) { Text("改用手动录入", fontSize = 10.5.sp) }
                                    }
                                }
                            }
                        }
                        BlockTitle("▤", "知识点树")
                        Column(
                            modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp))
                                .background(c.surface3).border(1.dp, c.line, RoundedCornerShape(10.dp))
                                .padding(8.dp)
                        ) {
                            if (knowledgePoints.isEmpty()) {
                                Text("暂无知识点;旧标签会自动迁移为根知识点", color = c.text3, fontSize = 10.5.sp)
                            }
                            flattenKnowledge(knowledgePoints).forEach { (node, depth) ->
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(start = (depth * 12).dp, top = 2.dp, bottom = 2.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Checkbox(
                                        checked = form.knowledgePointIds.contains(node.id),
                                        onCheckedChange = { checked ->
                                            vm.updateForm {
                                                it.copy(knowledgePointIds = if (checked) it.knowledgePointIds + node.id
                                                else it.knowledgePointIds.filter { pid -> pid != node.id })
                                            }
                                        },
                                        modifier = Modifier.size(20.dp),
                                    )
                                    Text("${if (depth > 0) "└ " else ""}${node.name}",
                                        color = c.text2, fontSize = 11.5.sp,
                                        modifier = Modifier.weight(1f).clickable {
                                            vm.updateForm {
                                                it.copy(knowledgePointIds = if (it.knowledgePointIds.contains(node.id))
                                                    it.knowledgePointIds.filter { pid -> pid != node.id }
                                                else it.knowledgePointIds + node.id)
                                            }
                                        })
                                    TextButton(onClick = { vm.deleteKnowledgePoint(node.id) }) {
                                        Text("×", fontSize = 10.sp, color = c.danger)
                                    }
                                }
                            }
                            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 4.dp)) {
                                OutlinedTextField(
                                    value = kpNameDraft,
                                    onValueChange = { kpNameDraft = it },
                                    placeholder = { Text("新增根知识点", color = c.text3, fontSize = 11.sp) },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                TextButton(onClick = {
                                    if (kpNameDraft.isNotBlank()) {
                                        vm.createKnowledgePoint(kpNameDraft, null)
                                        kpNameDraft = ""
                                    }
                                }) { Text("添加", fontSize = 11.sp, color = c.primary) }
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        Field("学科 *", form.subject, { v -> vm.updateForm { it.copy(subject = v) } }, placeholder = "") {
                            Segmented(DomainDict.subjects.map { it.first.first to it.first.second }, form.subject) {
                                vm.updateForm { f -> f.copy(subject = it) }
                            }
                        }
                        Field("题目名称 *", titleValue, { updateValue(MathField.TITLE, it) }, "例：一元一次方程去分母", onFocus = { activeMathField = MathField.TITLE })
                        Column(modifier = Modifier.padding(bottom = 12.dp)) {
                            Text("题干 * · 支持公式", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.padding(bottom = 6.dp))
                            Row(modifier = Modifier.padding(bottom = 6.dp)) {
                                OutlinedButton(onClick = { formulaMode = "visual" }, modifier = Modifier.padding(end = 6.dp)) {
                                    Text("二维编辑", fontSize = 10.sp, color = if (formulaMode == "visual") c.primary else c.text2)
                                }
                                OutlinedButton(onClick = { formulaMode = "source" }) {
                                    Text("LaTeX 源码", fontSize = 10.sp, color = if (formulaMode == "source") c.primary else c.text2)
                                }
                            }
                            if (formulaMode == "visual") {
                                FormulaEditor(
                                    value = stemValue.text,
                                    onValueChange = { updateValue(MathField.STEM, TextFieldValue(it, TextRange(it.length))) },
                                    onFocus = { activeMathField = MathField.STEM },
                                )
                            } else {
                                Field("题干", stemValue, { updateValue(MathField.STEM, it) }, "粘贴 LaTeX 源码，使用 $...$ 包裹公式…", lines = 3,
                                    onFocus = { activeMathField = MathField.STEM })
                            }
                        }
                        Field("我的答案", myAnswerValue, { updateValue(MathField.MY_ANSWER, it) }, "当时写错的答案", onFocus = { activeMathField = MathField.MY_ANSWER })
                        Field("正确答案", correctAnswerValue, { updateValue(MathField.CORRECT_ANSWER, it) }, "标准答案", onFocus = { activeMathField = MathField.CORRECT_ANSWER })
                        Field("解析 / 反思", analysisValue, { updateValue(MathField.ANALYSIS, it) }, "错在哪一步？下次注意什么？", lines = 3, onFocus = { activeMathField = MathField.ANALYSIS })
                        FormulaKeyboard(onInsert = ::insertMath, onNext = ::nextMathPlaceholder)
                    }
                }
                PreviewToggle(showPreview) { showPreview = !showPreview }
                if (showPreview) {
                    AppCard {
                        Column(modifier = Modifier.padding(13.dp, 15.dp)) {
                            Box(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                                .background(c.surface2).border(1.dp, c.line, RoundedCornerShape(12.dp)).padding(12.dp)) {
                                Text(form.stem.ifBlank { "题干预览…" }, color = if (form.stem.isBlank()) c.text3 else c.text,
                                    fontSize = 13.sp, lineHeight = 22.sp)
                            }
                            Text("与「今日复习」卡片同构，避免录进去和练起来长得不一样。",
                                color = c.text3, fontSize = 10.5.sp, modifier = Modifier.padding(top = 9.dp))
                        }
                    }
                }
            }

            if (step == 2) {
                AppCard {
                    Column(modifier = Modifier.padding(15.dp)) {
                        BlockTitle("#", "给这道题打标")
                        Text("错因类型", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        Segmented(DomainDict.kinds, form.errorKind) { vm.updateForm { f -> f.copy(errorKind = it) } }
                        Spacer(Modifier.height(14.dp))
                        Text("难度", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            repeat(5) { index ->
                                Icon(
                                    Icons.Filled.Star, contentDescription = null,
                                    tint = if (index < form.difficulty) c.warn else c.line2,
                                    modifier = Modifier.size(30.dp).clickable {
                                        vm.updateForm { f -> f.copy(difficulty = index + 1) }
                                    },
                                )
                            }
                            Text("${form.difficulty}/5", color = c.text3, fontSize = 11.sp, modifier = Modifier.padding(start = 6.dp))
                        }
                        Spacer(Modifier.height(14.dp))
                        Text("知识点标签", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        Box(
                            modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp).clip(RoundedCornerShape(12.dp))
                                .background(c.surface2).border(1.dp, c.line2, RoundedCornerShape(12.dp))
                                .padding(horizontal = 9.dp, vertical = 6.dp),
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                form.tags.forEach { tag ->
                                    Row(modifier = Modifier.clip(RoundedCornerShape(8.dp)).background(c.primarySoft)
                                        .padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Text(tag, color = c.primary, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                        Icon(Icons.Filled.Close, contentDescription = "移除", tint = c.primary,
                                            modifier = Modifier.size(12.dp).clickable { vm.removeTag(tag) })
                                    }
                                    Spacer(Modifier.width(6.dp))
                                }
                                OutlinedTextField(
                                    value = tagDraft,
                                    onValueChange = { tagDraft = it },
                                    placeholder = { Text("输入后回车", color = c.text3, fontSize = 12.sp) },
                                    singleLine = true,
                                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done, keyboardType = KeyboardType.Text),
                                    keyboardActions = KeyboardActions(onDone = {
                                        vm.addTag(tagDraft)
                                        tagDraft = ""
                                    }),
                                    modifier = Modifier.weight(1f).height(44.dp),
                                    colors = OutlinedTextFieldDefaults.colors(
                                        focusedContainerColor = c.surface2, unfocusedContainerColor = c.surface2,
                                        focusedTextColor = c.text, unfocusedTextColor = c.text,
                                        focusedBorderColor = Color.Transparent, unfocusedBorderColor = Color.Transparent,
                                    ),
                                )
                            }
                        }
                    }
                }
                InfoNote("标签会进入统计的「薄弱知识点」聚合，PC 与手机口径一致。")
            }

            if (step == 3) {
                AppCard {
                    Column(modifier = Modifier.padding(15.dp)) {
                        BlockTitle("◎", "确认预览")
                        Box(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                            .background(c.surface2).border(1.dp, c.line, RoundedCornerShape(12.dp)).padding(12.dp)) {
                            Text(form.stem.ifBlank { "—" }, color = c.text, fontSize = 13.sp, lineHeight = 22.sp)
                        }
                        Spacer(Modifier.height(12.dp))
                        ConfirmRow("题目名称", form.title.ifBlank { "—" })
                        ConfirmRow("学科 / 错因", "${DomainDict.subjectLabel(form.subject)} · ${DomainDict.kindLabel(form.errorKind)}")
                        ConfirmRow("难度", "${form.difficulty} / 5")
                        ConfirmRow("知识点", form.tags.joinToString("、").ifBlank { "—" })
                        ConfirmRow("我的 / 正确答案", "${form.myAnswer.ifBlank { "—" }} → ${form.correctAnswer.ifBlank { "—" }}")
                        ConfirmRow("附件", if (images.isEmpty()) "无" else "${images.size} 张")
                    }
                }
                InfoNote("保存时 core 在单事务内写入 mistakes / tags / attachments / review_state，初始状态 New。")
            }
            Spacer(Modifier.height(18.dp))
        }

        Row(modifier = Modifier.fillMaxWidth().background(c.surface)
            .border(BorderStroke(1.dp, c.line), RoundedCornerShape(0.dp)).padding(10.dp, 18.dp),
            horizontalArrangement = Arrangement.spacedBy(9.dp)) {
            if (step > 1) {
                OutlinedButton(onClick = { step-- }, modifier = Modifier.width(84.dp)) { Text("上一步") }
            }
            Button(
                onClick = {
                    if (step < 3) step++ else {
                        vm.saveMistake()
                        onDone()
                    }
                },
                enabled = !busy,
                modifier = Modifier.weight(1f),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary),
            ) {
                Text(if (step == 1) "下一步 · 归因标注" else if (step == 2) "下一步 · 确认" else "保存并加入复习队列")
                Icon(Icons.Filled.KeyboardArrowRight, contentDescription = null, modifier = Modifier.size(16.dp))
            }
        }
    }
}

@Composable
private fun BlockTitle(symbol: String, text: String) {
    val c = LocalAppColors.current
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(bottom = 13.dp)) {
        Text(symbol, color = c.primary, fontSize = 14.sp, fontWeight = FontWeight.Bold)
        Text(text, color = c.text, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 8.dp))
    }
}

@Composable
private fun PhotoButton(title: String, sub: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = LocalAppColors.current
    Column(modifier = modifier.height(78.dp).clip(RoundedCornerShape(13.dp))
        .background(c.surface2).border(1.dp, c.line2, RoundedCornerShape(13.dp))
        .clickable(onClick = onClick), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center) {
        Text("▣", color = c.primary, fontSize = 22.sp)
        Text(title, color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
        Text(sub, color = c.text3, fontSize = 9.5.sp)
    }
}

@Composable
private fun Field(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    lines: Int = 1,
    extra: (@Composable () -> Unit)? = null,
) {
    val c = LocalAppColors.current
    Column(modifier = Modifier.padding(bottom = 12.dp)) {
        Text(label, color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(bottom = 6.dp))
        if (extra != null) {
            extra()
        } else {
            OutlinedTextField(
                value = value,
                onValueChange = onValueChange,
                placeholder = { Text(placeholder, color = c.text3, fontSize = 13.sp) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp),
                maxLines = lines,
                shape = RoundedCornerShape(12.dp),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = c.surface2, unfocusedContainerColor = c.surface2,
                    focusedTextColor = c.text, unfocusedTextColor = c.text,
                    cursorColor = c.primary, focusedBorderColor = c.primary, unfocusedBorderColor = c.line2,
                ),
            )
        }
    }
}

@Composable
private fun Field(
    label: String,
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    placeholder: String,
    lines: Int = 1,
    extra: (@Composable () -> Unit)? = null,
    onFocus: () -> Unit = {},
) {
    val c = LocalAppColors.current
    Column(modifier = Modifier.padding(bottom = 12.dp)) {
        Text(label, color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(bottom = 6.dp))
        if (extra != null) {
            extra()
        } else {
            OutlinedTextField(
                value = value,
                onValueChange = onValueChange,
                placeholder = { Text(placeholder, color = c.text3, fontSize = 13.sp) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp).onFocusChanged { if (it.isFocused) onFocus() },
                maxLines = lines,
                shape = RoundedCornerShape(12.dp),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = c.surface2, unfocusedContainerColor = c.surface2,
                    focusedTextColor = c.text, unfocusedTextColor = c.text,
                    cursorColor = c.primary, focusedBorderColor = c.primary, unfocusedBorderColor = c.line2,
                ),
            )
        }
    }
}

@Composable
private fun Segmented(options: List<Pair<String, String>>, selected: String, onSelect: (String) -> Unit) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().padding(top = 7.dp).horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEach { (key, label) ->
            val active = key == selected
            Text(label, color = if (active) c.primary else c.text2, fontSize = 11.5.sp,
                fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
                modifier = Modifier.clip(RoundedCornerShape(11.dp))
                    .background(if (active) c.primarySoft else c.surface)
                    .border(1.dp, if (active) c.primary else c.line2, RoundedCornerShape(11.dp))
                    .clickable { onSelect(key) }.padding(horizontal = 12.dp, vertical = 8.dp))
        }
    }
}

private fun flattenKnowledge(
    nodes: List<com.example.mistaka.KnowledgePointJson>,
): List<Pair<com.example.mistaka.KnowledgePointJson, Int>> {
    val byParent = nodes.groupBy { it.parentId }
    val seen = mutableSetOf<String>()
    val out = mutableListOf<Pair<com.example.mistaka.KnowledgePointJson, Int>>()
    fun walk(parentId: String?, depth: Int) {
        for (node in byParent[parentId].orEmpty().sortedBy { it.sortOrder }) {
            if (!seen.add(node.id)) continue
            out.add(node to depth)
            walk(node.id, depth + 1)
        }
    }
    walk(null, 0)
    nodes.filterNot { it.id in seen }.forEach { out.add(it to 0) }
    return out
}

@Composable
private fun PreviewToggle(expanded: Boolean, onClick: () -> Unit) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.surface)
        .border(1.dp, c.line, RoundedCornerShape(14.dp)).clickable(onClick = onClick)
        .padding(13.dp, 15.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("◎", color = c.primary, fontSize = 15.sp)
        Text("实时预览复习卡", color = c.text2, fontSize = 12.5.sp, fontWeight = FontWeight.Bold,
            modifier = Modifier.padding(start = 8.dp).weight(1f))
        Icon(Icons.Filled.KeyboardArrowRight, contentDescription = null, tint = c.text3,
            modifier = Modifier.size(16.dp))
    }
}

@Composable
private fun ConfirmRow(label: String, value: String) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label, color = c.text2, fontSize = 12.sp)
        Text(value, color = c.text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
    }
}
