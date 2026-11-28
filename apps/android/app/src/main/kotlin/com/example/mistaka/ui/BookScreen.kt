package com.example.mistaka.ui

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
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.example.mistaka.AppViewModel
import com.example.mistaka.DomainDict
import com.example.mistaka.MistakeDetailJson
import com.example.mistaka.TimeFmt

@Composable
fun BookScreen(vm: AppViewModel, onEdit: () -> Unit, onGoToday: () -> Unit) {
    val c = LocalAppColors.current
    val briefs by vm.briefs.collectAsState()
    val keyword by vm.bookKeyword.collectAsState()
    val subject by vm.bookSubject.collectAsState()
    val starred by vm.bookStarredOnly.collectAsState()
    val detail by vm.detail.collectAsState()
    var todayOnly by remember { mutableStateOf(false) }

    val visible = if (todayOnly) briefs.filter { TimeFmt.dueLabel(it.state.dueAt) == "今天" } else briefs

    Column(modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
        AppHeader(
            eyebrow = "学习", title = "错题本", sub = "共 ${briefs.size} 道 · 本地 SQLite",
        )

        OutlinedTextField(
            value = keyword,
            onValueChange = { vm.setBookKeyword(it) },
            modifier = Modifier.fillMaxWidth().height(44.dp),
            singleLine = true,
            placeholder = { Text("搜索题目、知识点…", color = c.text3, fontSize = 13.sp) },
            leadingIcon = { Icon(Icons.Filled.Search, contentDescription = null, tint = c.text3, modifier = Modifier.size(17.dp)) },
            shape = RoundedCornerShape(14.dp),
            colors = OutlinedTextFieldDefaults.colors(
                focusedContainerColor = c.surface,
                unfocusedContainerColor = c.surface,
                focusedTextColor = c.text,
                unfocusedTextColor = c.text,
                cursorColor = c.primary,
                focusedBorderColor = c.line2,
                unfocusedBorderColor = c.line,
            ),
        )

        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            FilterChip("全部", active = !starred && subject.isBlank() && !todayOnly) {
                todayOnly = false
                vm.setBookStarredOnly(false)
                vm.setBookSubject("")
            }
            FilterChip("★ 收藏", active = starred) {
                todayOnly = false
                vm.setBookSubject("")
                vm.setBookStarredOnly(!starred)
            }
            FilterChip("今天到期", active = todayOnly) {
                vm.setBookStarredOnly(false)
                vm.setBookSubject("")
                todayOnly = !todayOnly
            }
            DomainDict.subjects.take(6).forEach { entry ->
                val key = entry.first.first
                FilterChip(entry.first.second, active = subject == key) {
                    todayOnly = false
                    vm.setBookStarredOnly(false)
                    vm.setBookSubject(if (subject == key) "" else key)
                }
            }
        }

        SectionTitle("共 ${visible.size} 条", "按到期时间排序")
        visible.forEach { item ->
            val m = item.mistake
            AppCard(modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp)
                .clickable { vm.openDetail(m.id) }) {
                Column(modifier = Modifier.padding(14.dp, 15.dp)) {
                    Row(verticalAlignment = Alignment.Top) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(m.title, color = c.text, fontSize = 13.5.sp, fontWeight = FontWeight.Bold, lineHeight = 19.sp)
                            Text(
                                "${DomainDict.subjectLabel(m.subject)} · ${DomainDict.kindLabel(m.errorKind)} · 录入 ${TimeFmt.day(m.createdAt)}",
                                color = c.text3, fontSize = 10.5.sp, modifier = Modifier.padding(top = 3.dp),
                            )
                        }
                        Icon(
                            Icons.Filled.Star, contentDescription = "收藏",
                            tint = if (m.starred) c.primary else c.text3,
                            modifier = Modifier.size(28.dp).clickable { vm.toggleStar(m.id, !m.starred) },
                        )
                    }
                    if (m.tags.isNotEmpty()) {
                        Row(modifier = Modifier.padding(top = 10.dp, bottom = 9.dp).horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            m.tags.forEach { SoftChip("#$it") }
                        }
                    }
                    Row(modifier = Modifier.fillMaxWidth().padding(top = 10.dp)
                        .border(BorderStroke(1.dp, c.line), RoundedCornerShape(0.dp)).padding(top = 10.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        SoftChip(DomainDict.phaseLabel(item.state.phase), item.state.phase)
                        Spacer(Modifier.width(8.dp))
                        Stars(m.difficulty)
                        Spacer(Modifier.weight(1f))
                        val due = TimeFmt.dueLabel(item.state.dueAt)
                        Text("下次 $due", color = if (due == "今天") c.danger else c.text3,
                            fontSize = 10.5.sp, fontWeight = if (due == "今天") FontWeight.Bold else FontWeight.Normal)
                        Icon(Icons.Filled.KeyboardArrowRight, contentDescription = null, tint = c.text3, modifier = Modifier.size(16.dp))
                    }
                }
            }
        }
        if (visible.isEmpty()) EmptyState("没有符合条件的错题")
        InfoNote("列表数据来自 listBriefs(filterJson)，筛选与排序在 Rust core 内完成；「今天到期」是宿主侧的时间视图过滤。")
        Spacer(Modifier.height(20.dp))
    }

    detail?.let { DetailSheet(it, vm, onEdit = onEdit, onGoToday = onGoToday) }
}

@Composable
private fun FilterChip(label: String, active: Boolean, onClick: () -> Unit) {
    val c = LocalAppColors.current
    Text(
        label,
        color = if (active) Color.White else c.text2,
        fontSize = 12.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.clip(RoundedCornerShape(11.dp))
            .background(if (active) c.primary else c.surface)
            .border(1.dp, if (active) c.primary else c.line, RoundedCornerShape(11.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 7.dp),
    )
}

@Composable
private fun DetailSheet(
    d: MistakeDetailJson,
    vm: AppViewModel,
    onEdit: () -> Unit,
    onGoToday: () -> Unit,
) {
    val c = LocalAppColors.current
    Dialog(onDismissRequest = { vm.closeDetail() }) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
            Column(
                modifier = Modifier.fillMaxWidth().heightIn(max = 640.dp)
                    .clip(RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)).background(c.surface),
            ) {
                Box(modifier = Modifier.fillMaxWidth().padding(top = 11.dp), contentAlignment = Alignment.Center) {
                    Box(modifier = Modifier.size(36.dp, 4.dp).clip(RoundedCornerShape(2.dp)).background(c.line2))
                }
                Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Text("▣", color = c.primary, fontSize = 18.sp)
                    Text("错题详情", color = c.text, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.padding(start = 10.dp).weight(1f))
                    Icon(Icons.Filled.Close, contentDescription = "关闭", tint = c.text3,
                        modifier = Modifier.size(24.dp).clickable { vm.closeDetail() })
                }
                Column(modifier = Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SoftChip(DomainDict.subjectLabel(d.mistake.subject), "subject")
                        Spacer(Modifier.width(5.dp))
                        SoftChip(DomainDict.kindLabel(d.mistake.errorKind))
                        Spacer(Modifier.width(5.dp))
                        SoftChip(DomainDict.phaseLabel(d.state.phase), d.state.phase)
                        Spacer(Modifier.weight(1f))
                        Stars(d.mistake.difficulty)
                    }
                    Text(d.mistake.title, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.padding(top = 12.dp, bottom = 10.dp))
                    Box(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(13.dp)).background(c.surface2)
                        .border(1.dp, c.line, RoundedCornerShape(13.dp)).padding(12.dp)) {
                        Text(d.mistake.stem, color = c.text, fontSize = 13.sp, lineHeight = 22.sp)
                    }
                    if (d.mistake.tags.isNotEmpty()) {
                        DetailLabel("知识点标签")
                        Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            d.mistake.tags.forEach { SoftChip("#$it", "subject") }
                        }
                    }
                    DetailLabel("答案对照")
                    DetailAnswerBox("我的答案", d.mistake.myAnswer, isCorrect = false)
                    DetailAnswerBox("正确答案", d.mistake.correctAnswer, isCorrect = true)
                    Box(modifier = Modifier.fillMaxWidth().padding(top = 8.dp).clip(RoundedCornerShape(12.dp))
                        .background(c.surface2).padding(11.dp, 13.dp)) {
                        Text("解析 · ${d.mistake.analysis}", color = c.text2, fontSize = 12.5.sp, lineHeight = 21.sp)
                    }
                    DetailLabel("复习状态")
                    KeyValue("当前阶段", DomainDict.phaseLabel(d.state.phase))
                    KeyValue("复习次数", "${d.state.repetitions} 次")
                    KeyValue("间隔 / 难度系数", "${d.state.intervalDays} 天 / EF ${"%.2f".format(d.state.easeFactor)}")
                    KeyValue("下次复习", TimeFmt.dueLabel(d.state.dueAt))
                    DetailLabel("重做历史")
                    d.history.forEach { h ->
                        Row(modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            Box(modifier = Modifier.size(8.dp).clip(RoundedCornerShape(4.dp)).background(c.primary))
                            Column(modifier = Modifier.padding(start = 10.dp)) {
                                Text("${DomainDict.gradeLabel(h.grade)} · ${if (h.correct) "正确" else "答错"}",
                                    color = c.text, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                                Text("${TimeFmt.dayTime(h.gradedAt)} · 用时 ${h.elapsedMs / 1000}s", color = c.text3, fontSize = 10.5.sp)
                            }
                        }
                    }
                    KeyValue("录入错题", TimeFmt.dayTime(d.mistake.createdAt))
                    Spacer(Modifier.height(18.dp))
                }
                Row(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    Button(onClick = { vm.gotoReviewFromDetail(d.mistake.id); onGoToday() },
                        modifier = Modifier.weight(1f), colors = ButtonDefaults.buttonColors(containerColor = c.primary)) {
                        Text("去今日复习")
                    }
                    OutlinedButton(onClick = {
                        vm.startEdit(d.mistake.id)
                        vm.closeDetail()
                        onEdit()
                    }, modifier = Modifier.width(88.dp)) {
                        Icon(Icons.Filled.Edit, contentDescription = null, modifier = Modifier.size(15.dp))
                    }
                }
            }
        }
    }
}

@Composable
private fun DetailLabel(text: String) {
    val c = LocalAppColors.current
    Text(text, color = c.text3, fontSize = 10.5.sp, fontWeight = FontWeight.ExtraBold,
        modifier = Modifier.fillMaxWidth().padding(top = 18.dp, bottom = 9.dp))
}

@Composable
private fun DetailAnswerBox(label: String, value: String, isCorrect: Boolean) {
    val c = LocalAppColors.current
    val tone = if (isCorrect) c.successSoft to c.success else c.dangerSoft to c.danger
    Column(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(tone.first)
        .padding(10.dp, 12.dp)) {
        Text(label, color = tone.second, fontSize = 10.5.sp, fontWeight = FontWeight.ExtraBold)
        Text(value.ifBlank { "—" }, color = c.text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun KeyValue(label: String, value: String) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label, color = c.text2, fontSize = 12.sp)
        Text(value, color = c.text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
    }
}
