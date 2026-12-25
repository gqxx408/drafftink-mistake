package com.example.mistaka.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.mistaka.AppViewModel
import com.example.mistaka.DomainDict
import com.example.mistaka.TimeFmt
import java.lang.String.format

@Composable
fun StatsScreen(vm: AppViewModel) {
    val c = LocalAppColors.current
    val stats by vm.stats.collectAsState()
    val days by vm.statsDays.collectAsState()
    val weakPoints by vm.knowledgeStats.collectAsState()
    val personalReport by vm.personalReport.collectAsState()
    val shadowCompare by vm.shadowCompare.collectAsState()

    val reviews = stats.masterySeries.sumOf { it.reviews }
    val correct = stats.masterySeries.sumOf { it.correct }
    val accuracy = if (reviews == 0) 0 else (correct * 100 / reviews)
    val donutColors = listOf(c.primary, c.success, c.warn, c.danger, c.info, c.text3)
    val trend = stats.masterySeries.takeLast(6)
    val labels = if (trend.size == 1) listOf(TimeFmt.day(trend[0].week)) else trend.map { TimeFmt.day(it.week) }

    Column(modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
        AppHeader(eyebrow = "管理", title = "统计分析", sub = "聚合由 Rust core 完成")

        Row(modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(c.surface3)
            .padding(3.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            listOf(7 to "近 7 天", 30 to "近 30 天", 0 to "本学期").forEach { (value, label) ->
                Text(label, color = if (days == value) c.primary else c.text2,
                    fontSize = 11.5.sp, fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f).clip(RoundedCornerShape(9.dp))
                        .background(if (days == value) c.surface else Color.Transparent)
                        .clickable { vm.setStatsDays(value) }
                        .padding(vertical = 8.dp), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            }
        }
        Spacer(Modifier.height(12.dp))

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(modifier = Modifier.weight(1f)) {
                KpiCard("▤", "${stats.total}", "题", "累计错题", "purple")
            }
            Column(modifier = Modifier.weight(1f)) {
                KpiCard("✓", "${stats.mastered}", "题", "已掌握 · ${pct(stats.mastered, stats.total)}", "green")
            }
        }
        Spacer(Modifier.height(10.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(modifier = Modifier.weight(1f)) {
                KpiCard("◷", "${stats.dueToday}", "题", "今日到期", "orange")
            }
            Column(modifier = Modifier.weight(1f)) {
                KpiCard("↗", "$accuracy", "%", "近期重做正确率", "blue")
            }
        }

        SectionTitle("学科分布", "按错题数量")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                val max = stats.bySubject.maxOfOrNull { it.count } ?: 1
                stats.bySubject.forEach { s ->
                    BarRow(s.label, s.count, max, parseColor(DomainDict.subjectColor(s.key), c.primary))
                }
                if (stats.bySubject.isEmpty()) Text("暂无数据", color = c.text3, fontSize = 12.sp)
            }
        }

        SectionTitle("错因分布", "粗心 vs 概念不清")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                DonutChart(
                    items = stats.byErrorKind.map { it.label to it.count },
                    colors = donutColors,
                    centerValue = stats.total,
                )
            }
        }

        SectionTitle("薄弱知识点 Top 5", "错误最多，优先安排练习")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                val weak = stats.weakTags.take(5)
                val max = weak.maxOfOrNull { it.count } ?: 1
                weak.forEachIndexed { index, w ->
                    Row(modifier = Modifier.padding(bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(modifier = Modifier.size(19.dp).clip(RoundedCornerShape(6.dp))
                            .background(if (index == 0) c.dangerSoft else c.surface3),
                            contentAlignment = Alignment.Center) {
                            Text("${index + 1}", color = if (index == 0) c.danger else c.text3,
                                fontSize = 10.sp, fontWeight = FontWeight.Bold)
                        }
                        Text(w.tag, color = c.text2, fontSize = 11.sp,
                            modifier = Modifier.padding(start = 8.dp).weight(1f))
                        Box(modifier = Modifier.size(80.dp, 7.dp).clip(RoundedCornerShape(4.dp)).background(c.surface3)) {
                            Box(modifier = Modifier.fillMaxWidth(w.count.toFloat() / max.coerceAtLeast(1))
                                .height(7.dp).clip(RoundedCornerShape(4.dp)).background(c.danger))
                        }
                        Text("${w.count}", color = c.text, fontSize = 10.5.sp, fontWeight = FontWeight.Bold)
                    }
                }
                if (weak.isEmpty()) Text("暂无数据", color = c.text3, fontSize = 12.sp)
            }
        }

        SectionTitle("掌握率趋势", "按周统计 · mastery_series")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                TrendChart(rates = trend.map { it.rate.toFloat() }, labels = labels)
            }
        }

        personalReport?.let { report ->
            SectionTitle("个人学期报告 · ${report.termName}", "只看自己的数据，不含班级对比")
            AppCard {
                Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                    Text("错题 / 新题 / 已掌握：${report.totalMistakes} / ${report.newMistakes} / ${report.mastered}",
                        color = c.text2, fontSize = 12.sp)
                    Text("复习次数 / 正确率：${report.reviewCount} / ${"%.1f".format(report.accuracy)}%",
                        color = c.text2, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp))
                    report.suggestions.forEach { tip ->
                        Text("· $tip", color = c.text3, fontSize = 11.sp, modifier = Modifier.padding(top = 4.dp))
                    }
                }
            }
        }

        shadowCompare?.let { s ->
            SectionTitle("FSRS-like 影子模式", "默认仍为 SM-2，影子模型仅做对比")
            AppCard {
                Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                    Text("复习记录 / 可校准：${s.reviews} / ${s.calibratedReviews}",
                        color = c.text2, fontSize = 12.sp)
                    Text("Brier：${"%.4f".format(s.fsrsBrier)} · 目标保留率 ${(s.targetRetention * 100).toInt()}%",
                        color = c.text2, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp))
                    Text("高把握正确率 ${"%.1f".format(s.fsrsCalibratedAccuracy)}% · 实际正确率 ${"%.1f".format(s.actualAccuracy)}%",
                        color = c.text2, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp))
                    Text(s.recommendation, color = c.text3, fontSize = 11.sp, modifier = Modifier.padding(top = 6.dp))
                }
            }
        }

        SectionTitle("薄弱知识点 Top 10", "按掌握率排序，辅助复习与组卷")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                if (weakPoints.isEmpty()) {
                    Text("暂无知识点数据", color = c.text3, fontSize = 11.5.sp)
                }
                weakPoints.take(10).forEach { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(row.point.name, color = c.text, fontSize = 12.sp,
                            modifier = Modifier.weight(1f))
                        Text("${row.mastered}/${row.count} 已掌握", color = c.text3, fontSize = 10.5.sp)
                        Text("${row.rate.toInt()}%", color = c.primary, fontSize = 12.sp,
                            fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 8.dp))
                    }
                }
            }
        }

        SectionTitle("导出与备份", "数据始终归你所有")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { vm.exportJson() }, modifier = Modifier.weight(1f)) { Text("JSON", fontSize = 12.sp) }
                    OutlinedButton(onClick = { vm.exportCsv() }, modifier = Modifier.weight(1f)) { Text("CSV", fontSize = 12.sp) }
                }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { vm.backup() }, modifier = Modifier.weight(1f)) { Text("备份数据库", fontSize = 12.sp) }
                    OutlinedButton(onClick = { vm.exportJson() }, modifier = Modifier.weight(1f)) { Text("导出分享", fontSize = 12.sp) }
                }
            }
        }
        Spacer(Modifier.height(20.dp))
    }
}

private fun pct(part: Int, total: Int): String =
    if (total == 0) "0%" else "${part * 100 / total}%"

private fun parseColor(hex: String, fallback: Color): Color = runCatching {
    Color(android.graphics.Color.parseColor("#$hex"))
}.getOrDefault(fallback)
