package com.example.mistaka.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.mistaka.AppViewModel
import com.example.mistaka.DomainDict
import com.example.mistaka.TimeFmt
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

@Composable
fun TodayScreen(vm: AppViewModel, onOpenMe: () -> Unit) {
    val c = LocalAppColors.current
    val due by vm.due.collectAsState()
    val selected by vm.selectedIndex.collectAsState()
    val revealed by vm.revealed.collectAsState()
    val verdict by vm.answerVerdict.collectAsState()
    val completed by vm.completed.collectAsState()
    val context by vm.context.collectAsState()
    val current = due.getOrNull(selected)
    val today = LocalDate.now(ZoneId.systemDefault())
        .format(DateTimeFormatter.ofPattern("yyyy年M月d日 · EEEE", Locale.CHINA))

    Column(modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
        AppHeader(
            eyebrow = today,
            title = "早上好${context?.account?.displayName?.let { "，$it" } ?: ""}",
            sub = if (due.isEmpty()) "今天没有待复习的题目" else "今天有 ${due.size} 道题等着你",
            actions = {
                Icon(Icons.Filled.Notifications, contentDescription = "提醒",
                    tint = c.text2, modifier = Modifier.size(20.dp).padding(end = 8.dp))
                Box(
                    modifier = Modifier.size(38.dp).clip(RoundedCornerShape(13.dp))
                        .background(androidx.compose.ui.graphics.Brush.linearGradient(
                            listOf(androidx.compose.ui.graphics.Color(0xFFF0A35C), androidx.compose.ui.graphics.Color(0xFFE2678A))))
                        .clickable(onClick = onOpenMe),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        (context?.account?.displayName ?: "我").take(2),
                        color = androidx.compose.ui.graphics.Color.White,
                        fontSize = 12.sp, fontWeight = FontWeight.ExtraBold,
                    )
                }
            },
        )

        AppCard {
            Row(modifier = Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                ProgressRing(done = completed, total = (due.size + completed).coerceAtLeast(0))
                Spacer(Modifier.width(15.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        if (current != null) "今天该重做这些题" else "今日任务已清空",
                        color = c.text, fontSize = 15.sp, fontWeight = FontWeight.Bold,
                    )
                    Text(
                        if (current != null) "按到期时间排序 · 由 Rust 核心统一调度"
                        else "下一批题目到期时会自动出现",
                        color = c.text3, fontSize = 11.5.sp, lineHeight = 18.sp,
                    )
                    Row(
                        modifier = Modifier.padding(top = 7.dp).clip(RoundedCornerShape(8.dp))
                            .background(c.warnSoft).padding(horizontal = 9.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("✦", color = c.warn, fontSize = 11.sp)
                        Text(" 待复习 ${due.size} 题", color = c.warn, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        SectionTitle("今日队列", "${due.size} 题 · 横向滑动")
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
                .padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            due.forEachIndexed { index, item ->
                val active = index == selected
                val isDone = index < selected
                Box(
                    modifier = Modifier.width(138.dp).clip(RoundedCornerShape(14.dp))
                        .background(if (active) c.primarySoft else c.surface)
                        .border(1.dp, if (active) c.primary else c.line, RoundedCornerShape(14.dp))
                        .clickable { vm.selectDue(index) }
                        .padding(11.dp, 12.dp),
                ) {
                    Column {
                        Text(
                            "${if (isDone) "✓" else index + 1} · ${DomainDict.subjectLabel(DomainDict.enumKey(item.record.subject.name))}",
                            color = if (isDone) c.success else c.text3,
                            fontSize = 10.sp, fontWeight = FontWeight.Bold,
                        )
                        Text(
                            item.record.title, color = c.text, fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold, lineHeight = 17.sp, maxLines = 2,
                            modifier = Modifier.height(34.dp).padding(top = 6.dp),
                        )
                        Text(
                            "◷ ${TimeFmt.dueLabel(item.state.dueAt)}",
                            color = c.text3, fontSize = 10.sp, modifier = Modifier.padding(top = 7.dp),
                        )
                    }
                }
            }
        }

        SectionTitle("复习卡", "轻点星标可收藏")

        if (current != null) {
            val id = current.record.id
            val openedAt = remember(id) { System.currentTimeMillis() }
            AppCard {
                Box(modifier = Modifier.fillMaxWidth().height(3.dp).background(c.primary))
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        SoftChip(DomainDict.subjectLabel(DomainDict.enumKey(current.record.subject.name)), "subject")
                        Spacer(Modifier.width(6.dp))
                        SoftChip(DomainDict.kindLabel(DomainDict.enumKey(current.record.errorKind.name)))
                        Spacer(Modifier.weight(1f))
                        Stars(current.record.difficulty.toInt())
                        Icon(
                            Icons.Filled.Star, contentDescription = "收藏",
                            tint = if (current.record.starred) c.primary else c.text3,
                            modifier = Modifier.size(28.dp).padding(start = 4.dp)
                                .clickable { vm.toggleStar(id, !current.record.starred) },
                        )
                    }
                    Text(
                        current.record.title, color = c.text, fontSize = 17.sp,
                        fontWeight = FontWeight.ExtraBold, lineHeight = 23.sp,
                        modifier = Modifier.padding(top = 14.dp, bottom = 11.dp),
                    )
                    Box(
                        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(13.dp))
                            .background(c.surface2).border(1.dp, c.line, RoundedCornerShape(13.dp))
                            .padding(13.dp, 15.dp),
                    ) {
                        Text(current.record.stem, color = c.text, fontSize = 15.sp, lineHeight = 29.sp)
                    }
                    if (current.record.attachments.isNotEmpty()) {
                        Row(
                            modifier = Modifier.padding(top = 8.dp).clip(RoundedCornerShape(11.dp))
                                .background(c.surface3).padding(8.dp, 11.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("▣", color = c.primary, fontSize = 16.sp)
                            Text("  题目附件 · ${current.record.attachments.size} 个", color = c.text2, fontSize = 11.sp)
                        }
                    }

                    if (revealed) {
                        Column(modifier = Modifier.padding(top = 14.dp)) {
                            AnswerBox(isCorrect = false, label = "我的答案", value = current.record.myAnswer)
                            AnswerBox(isCorrect = true, label = "正确答案", value = current.record.correctAnswer)
                            Box(
                                modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                                    .background(c.surface2).border(1.dp, c.line, RoundedCornerShape(12.dp))
                                    .padding(11.dp, 13.dp),
                            ) {
                                Text("解析 · ${current.record.analysis}", color = c.text2, fontSize = 12.5.sp, lineHeight = 22.sp)
                            }
                            verdict?.let { v ->
                                Column(
                                    modifier = Modifier.padding(top = 10.dp).clip(RoundedCornerShape(10.dp))
                                        .background(if (v.correct) c.successSoft else c.dangerSoft)
                                        .border(1.dp, if (v.correct) c.success else c.danger, RoundedCornerShape(10.dp))
                                        .padding(10.dp, 12.dp),
                                ) {
                                    Text("客观判定：${if (v.correct) "答对" else "答错"} · ${v.reason}",
                                        color = if (v.correct) c.success else c.danger, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                                    Text("把握 ${(v.confidence * 100).toInt()}% · 最终以你选择的掌握程度为准；不一致会记录为「用户覆盖」。",
                                        color = c.text3, fontSize = 10.5.sp, modifier = Modifier.padding(top = 4.dp))
                                }
                            }
                            Text(
                                "判分在底部：选一个掌握程度，Rust core 会自动算出下次复习日。",
                                color = c.text3, fontSize = 11.5.sp, modifier = Modifier.padding(top = 12.dp),
                            )
                        }
                    } else {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(top = 13.dp).height(50.dp)
                                .clip(RoundedCornerShape(14.dp)).border(1.5.dp, c.line2, RoundedCornerShape(14.dp))
                                .clickable { vm.setRevealed(true) },
                            horizontalArrangement = Arrangement.Center,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icons.Filled.Info, contentDescription = null, tint = c.text2, modifier = Modifier.size(16.dp))
                            Text(" 显示答案与解析", color = c.text2, fontSize = 13.5.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
            InfoNote("间隔规则与 PC 端完全一致：Again 10 分钟后重现 → Good 1/3 天递增 → 稳定 5 次且间隔 ≥30 天进入「已掌握」。")
        } else {
            AppCard {
                Column(modifier = Modifier.fillMaxWidth().padding(44.dp, 20.dp, 32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(modifier = Modifier.size(84.dp).clip(RoundedCornerShape(42.dp)).background(c.successSoft), contentAlignment = Alignment.Center) {
                        Icon(Icons.Filled.Check, contentDescription = null, tint = c.success, modifier = Modifier.size(42.dp))
                    }
                    Text("今日复习完成", color = c.text, fontSize = 19.sp, fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.padding(top = 18.dp))
                    Text(
                        "共完成 ${completed} 道题，掌握率又往上走了一点。下一批会在到期时自动出现。",
                        color = c.text3, fontSize = 12.5.sp, lineHeight = 21.sp,
                    )
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}

@Composable
private fun AnswerBox(isCorrect: Boolean, label: String, value: String) {
    val c = LocalAppColors.current
    val tone = if (isCorrect) c.successSoft to c.success else c.dangerSoft to c.danger
    Column(
        modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp)
            .clip(RoundedCornerShape(12.dp)).background(tone.first).padding(11.dp, 13.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(
                if (isCorrect) Icons.Filled.Check else Icons.Filled.Close,
                contentDescription = null, tint = tone.second, modifier = Modifier.size(13.dp),
            )
            Text(label, color = tone.second, fontSize = 10.5.sp, fontWeight = FontWeight.ExtraBold)
        }
        Text(value.ifBlank { "—" }, color = c.text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(top = 4.dp))
    }
}
