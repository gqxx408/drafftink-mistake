package com.example.mistaka.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.List
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.ThumbUp
import androidx.compose.material3.Badge
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.mistaka.DomainDict

enum class TopTab { Today, Book, Stats, Me }

@Composable
fun AppCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalAppColors.current
    Card(
        modifier = modifier,
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = c.surface),
        border = BorderStroke(1.dp, c.line),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
        content = content,
    )
}

@Composable
fun AppHeader(
    eyebrow: String,
    title: String,
    sub: String = "",
    actions: @Composable RowScope.() -> Unit = {},
) {
    val c = LocalAppColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(eyebrow, color = c.text3, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            Text(title, color = c.text, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, lineHeight = 27.sp)
            if (sub.isNotBlank()) Text(sub, color = c.text3, fontSize = 11.5.sp)
        }
        Row(verticalAlignment = Alignment.CenterVertically, content = actions)
    }
}

@Composable
fun SectionTitle(title: String, trailing: String = "") {
    val c = LocalAppColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 2.dp, end = 2.dp, top = 15.dp, bottom = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, color = c.text, fontSize = 13.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.weight(1f))
        if (trailing.isNotBlank()) Text(trailing, color = c.text3, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
fun SoftChip(text: String, tone: String = "tag") {
    val c = LocalAppColors.current
    val (bg, fg) = when (tone) {
        "subject" -> c.primarySoft to c.primary
        "new" -> c.infoSoft to c.info
        "learning" -> c.warnSoft to c.warn
        "reviewing" -> c.primarySoft to c.primary
        "mastered" -> c.successSoft to c.success
        "lapsed" -> c.dangerSoft to c.danger
        else -> c.surface3 to c.text2
    }
    Text(
        text = text,
        color = fg,
        fontSize = 11.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.clip(RoundedCornerShape(9.dp)).background(bg).padding(horizontal = 10.dp, vertical = 4.dp),
    )
}

@Composable
fun Stars(value: Int, max: Int = 5) {
    val c = LocalAppColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(1.dp)) {
        repeat(max) { index ->
            Icon(
                imageVector = Icons.Filled.Star,
                contentDescription = null,
                tint = if (index < value) c.warn else c.line2,
                modifier = Modifier.size(12.dp),
            )
        }
    }
}

@Composable
fun InfoNote(text: String) {
    val c = LocalAppColors.current
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 12.dp)
            .clip(RoundedCornerShape(13.dp)).background(c.surface2)
            .border(1.dp, c.line, RoundedCornerShape(13.dp)).padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("✦", color = c.primary, fontSize = 14.sp)
        Text(text, color = c.text3, fontSize = 11.sp, lineHeight = 19.sp)
    }
}

@Composable
fun ProgressRing(done: Int, total: Int) {
    val c = LocalAppColors.current
    val fraction = if (total == 0) 1f else (done.toFloat() / total.toFloat()).coerceIn(0f, 1f)
    Box(modifier = Modifier.size(66.dp), contentAlignment = Alignment.Center) {
        androidx.compose.foundation.Canvas(modifier = Modifier.size(66.dp)) {
            val stroke = 7.dp.toPx()
            val inset = stroke / 2
            val arcSize = androidx.compose.ui.geometry.Size(size.width - stroke, size.height - stroke)
            drawArc(
                color = c.line,
                startAngle = 0f,
                sweepAngle = 360f,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = stroke),
            )
            drawArc(
                color = c.primary,
                startAngle = -90f,
                sweepAngle = 360f * fraction,
                useCenter = false,
                topLeft = Offset(inset, inset),
                size = arcSize,
                style = Stroke(width = stroke, cap = StrokeCap.Round),
            )
        }
        Text("$done/$total", color = c.primary, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold)
    }
}

@Composable
fun GradeBar(onGrade: (String) -> Unit) {
    val c = LocalAppColors.current
    Column(
        modifier = Modifier.fillMaxWidth().background(c.surface)
            .border(BorderStroke(1.dp, c.line), RoundedCornerShape(0.dp))
            .padding(start = 14.dp, end = 14.dp, top = 10.dp, bottom = 16.dp),
    ) {
        Text(
            "这次做对了吗？选一个，核心自动算出下次复习日",
            color = c.text3, fontSize = 10.5.sp,
            modifier = Modifier.fillMaxWidth().padding(bottom = 9.dp),
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            DomainDict.grades.forEach { entry ->
                val key = entry.first.first
                val label = entry.first.second
                val interval = entry.second
                val tone = when (key) {
                    "again" -> c.dangerSoft to c.danger
                    "hard" -> c.warnSoft to c.warn
                    "good" -> c.primarySoft to c.primary
                    else -> c.successSoft to c.success
                }
                Column(
                    modifier = Modifier.weight(1f).height(58.dp)
                        .clip(RoundedCornerShape(12.dp)).background(tone.first)
                        .clickable { onGrade(key) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Text(label, color = tone.second, fontSize = 12.5.sp, fontWeight = FontWeight.ExtraBold)
                    Text(interval, color = c.text3, fontSize = 9.sp)
                }
            }
        }
    }
}

@Composable
fun AppBottomTabs(
    selected: TopTab,
    dueCount: Int,
    onSelect: (TopTab) -> Unit,
    onAdd: () -> Unit,
) {
    val c = LocalAppColors.current
    Row(
        modifier = Modifier.fillMaxWidth().background(c.surface)
            .border(BorderStroke(1.dp, c.line), RoundedCornerShape(0.dp))
            .padding(start = 6.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.Top,
    ) {
        TabCell(
            label = "今日", icon = Icons.Filled.DateRange, active = selected == TopTab.Today,
            badge = dueCount, modifier = Modifier.weight(1f), onClick = { onSelect(TopTab.Today) },
        )
        TabCell(
            label = "错题本", icon = Icons.Filled.List, active = selected == TopTab.Book,
            modifier = Modifier.weight(1f), onClick = { onSelect(TopTab.Book) },
        )
        Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.TopCenter) {
            FloatingActionButton(
                onClick = onAdd,
                containerColor = c.primary,
                contentColor = Color.White,
                shape = RoundedCornerShape(17.dp),
                modifier = Modifier.offset(y = (-16).dp).size(52.dp),
            ) { Icon(Icons.Filled.Add, contentDescription = "录入错题", modifier = Modifier.size(25.dp)) }
        }
        TabCell(
            label = "统计", icon = Icons.Filled.ThumbUp, active = selected == TopTab.Stats,
            modifier = Modifier.weight(1f), onClick = { onSelect(TopTab.Stats) },
        )
        TabCell(
            label = "我的", icon = Icons.Filled.Person, active = selected == TopTab.Me,
            modifier = Modifier.weight(1f), onClick = { onSelect(TopTab.Me) },
        )
    }
}

@Composable
private fun TabCell(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    active: Boolean,
    modifier: Modifier = Modifier,
    badge: Int = 0,
    onClick: () -> Unit,
) {
    val c = LocalAppColors.current
    Column(
        modifier = modifier.clip(RoundedCornerShape(10.dp)).clickable(onClick = onClick)
            .padding(vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box {
            Icon(icon, contentDescription = label, tint = if (active) c.primary else c.text3, modifier = Modifier.size(21.dp))
            if (badge > 0) {
                Badge(
                    containerColor = c.danger,
                    contentColor = Color.White,
                    modifier = Modifier.offset(x = 16.dp, y = (-4).dp),
                ) { Text("$badge", fontSize = 9.sp, fontWeight = FontWeight.ExtraBold) }
            }
        }
        Text(label, color = if (active) c.primary else c.text3, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
fun ToastBubble(text: String) {
    val c = LocalAppColors.current
    Box(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 94.dp),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Text(
            text,
            color = c.bg,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.clip(RoundedCornerShape(13.dp)).background(c.text).padding(11.dp, 14.dp),
        )
    }
}

@Composable
fun EmptyState(text: String) {
    val c = LocalAppColors.current
    Column(
        modifier = Modifier.fillMaxWidth().padding(44.dp, 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("◇", color = c.text3, fontSize = 34.sp)
        Text(text, color = c.text3, fontSize = 12.5.sp)
    }
}

@Composable
fun KpiCard(icon: String, value: String, unit: String, label: String, tone: String) {
    val c = LocalAppColors.current
    val tint = when (tone) {
        "green" -> c.successSoft to c.success
        "orange" -> c.warnSoft to c.warn
        "blue" -> c.infoSoft to c.info
        else -> c.primarySoft to c.primary
    }
    AppCard(modifier = Modifier.fillMaxWidth().height(108.dp)) {
        Column(modifier = Modifier.padding(13.dp, 14.dp)) {
            Box(modifier = Modifier.size(29.dp).clip(RoundedCornerShape(9.dp)).background(tint.first), contentAlignment = Alignment.Center) {
                Text(icon, color = tint.second, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
            Spacer(Modifier.height(7.dp))
            Row(verticalAlignment = Alignment.Bottom) {
                Text(value, color = c.text, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold, lineHeight = 24.sp)
                Text(unit, color = c.text3, fontSize = 11.sp, modifier = Modifier.padding(start = 2.dp, bottom = 2.dp))
            }
            Text(label, color = c.text3, fontSize = 10.5.sp)
        }
    }
}

@Composable
fun BarRow(label: String, value: Int, max: Int, color: Color) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().padding(bottom = 11.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = c.text2, fontSize = 11.5.sp, modifier = Modifier.width(40.dp))
        Box(modifier = Modifier.weight(1f).height(8.dp).clip(RoundedCornerShape(7.dp)).background(c.surface3)) {
            Box(
                modifier = Modifier.fillMaxWidth((value.toFloat() / max.coerceAtLeast(1)).coerceIn(0f, 1f))
                    .height(8.dp).clip(RoundedCornerShape(7.dp)).background(color),
            )
        }
        Text("$value", color = c.text, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, modifier = Modifier.width(24.dp))
    }
}

@Composable
fun DonutChart(items: List<Pair<String, Int>>, colors: List<Color>, centerValue: Int) {
    val c = LocalAppColors.current
    val total = items.sumOf { it.second }.coerceAtLeast(1)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(modifier = Modifier.size(116.dp), contentAlignment = Alignment.Center) {
            androidx.compose.foundation.Canvas(modifier = Modifier.size(116.dp)) {
                val stroke = 14.dp.toPx()
                val inset = stroke / 2
                val size = androidx.compose.ui.geometry.Size(this.size.width - stroke, this.size.height - stroke)
                drawArc(color = c.surface3, startAngle = 0f, sweepAngle = 360f, useCenter = false, topLeft = Offset(inset, inset), size = size, style = Stroke(width = stroke))
                var angle = -90f
                items.forEachIndexed { index, item ->
                    val sweep = 360f * item.second / total
                    drawArc(
                        color = colors[index % colors.size],
                        startAngle = angle,
                        sweepAngle = sweep,
                        useCenter = false,
                        topLeft = Offset(inset, inset),
                        size = size,
                        style = Stroke(width = stroke),
                    )
                    angle += sweep
                }
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text("$centerValue", color = c.text, fontSize = 19.sp, fontWeight = FontWeight.ExtraBold)
                Text("总错题", color = c.text3, fontSize = 9.sp)
            }
        }
        Spacer(Modifier.width(16.dp))
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(7.dp)) {
            items.forEachIndexed { index, item ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(7.dp).clip(RoundedCornerShape(3.dp)).background(colors[index % colors.size]))
                    Spacer(Modifier.width(7.dp))
                    Text(item.first, color = c.text2, fontSize = 11.sp, modifier = Modifier.weight(1f))
                    Text("${item.second}", color = c.text, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

@Composable
fun TrendChart(rates: List<Float>, labels: List<String>) {
    val c = LocalAppColors.current
    Column {
        androidx.compose.foundation.Canvas(modifier = Modifier.fillMaxWidth().height(132.dp)) {
            val w = size.width
            val h = size.height
            val left = 18.dp.toPx()
            val right = w - 14.dp.toPx()
            val top = 24.dp.toPx()
            val bottom = h - 24.dp.toPx()
            listOf(24f, 52f, 80f, 108f).forEach { yDp ->
                val y = yDp.dp.toPx()
                drawLine(c.line, Offset(left, y), Offset(right, y), strokeWidth = 1.dp.toPx())
            }
            if (rates.size >= 2) {
                val step = (right - left) / (rates.size - 1)
                val points = rates.mapIndexed { i, r ->
                    Offset(left + step * i, bottom - (bottom - top) * r.coerceIn(0f, 1f))
                }
                val area = Path().apply {
                    moveTo(points.first().x, bottom)
                    points.forEach { lineTo(it.x, it.y) }
                    lineTo(points.last().x, bottom)
                    close()
                }
                drawPath(area, c.primarySoft)
                val line = Path().apply {
                    moveTo(points.first().x, points.first().y)
                    points.drop(1).forEach { lineTo(it.x, it.y) }
                }
                drawPath(line, c.primary, style = Stroke(width = 2.4.dp.toPx(), cap = StrokeCap.Round))
                points.forEach { p ->
                    drawCircle(c.surface, radius = 3.4.dp.toPx(), center = p)
                    drawCircle(c.primary, radius = 2.dp.toPx(), center = p)
                }
            }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            labels.forEach { Text(it, color = c.text3, fontSize = 9.sp) }
        }
    }
}

@Composable
fun SettingRow(
    iconText: String,
    title: String,
    subtitle: String,
    trailing: @Composable () -> Unit,
    onClick: (() -> Unit)? = null,
) {
    val c = LocalAppColors.current
    Row(
        modifier = Modifier.fillMaxWidth().heightIn(min = 54.dp)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier.size(30.dp).clip(RoundedCornerShape(9.dp)).background(c.surface3),
            contentAlignment = Alignment.Center,
        ) { Text(iconText, color = c.primary, fontSize = 13.sp) }
        Spacer(Modifier.width(11.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = c.text, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
            Text(subtitle, color = c.text3, fontSize = 10.5.sp, lineHeight = 15.sp)
        }
        trailing()
    }
}
