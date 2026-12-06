package com.example.mistaka.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.max
import kotlin.math.min

@Composable
fun FormulaNodeEditor(
    node: FormulaNode,
    onUpdate: (FormulaNode) -> Unit,
    onRemove: () -> Unit,
    slotLabel: String = "公式",
) {
    val c = LocalAppColors.current
    when (node) {
        is FormulaNode.Text -> {
            BasicTextField(
                value = node.value,
                onValueChange = { onUpdate(node.copy(value = it)) },
                singleLine = true,
                modifier = Modifier
                    .widthIn(min = 28.dp, max = 220.dp)
                    .defaultMinSize(minWidth = 28.dp)
                    .padding(horizontal = 2.dp),
                decorationBox = { inner ->
                    Box(
                        modifier = Modifier
                            .background(c.surface2, RoundedCornerShape(5.dp))
                            .border(1.dp, c.line2, RoundedCornerShape(5.dp))
                            .padding(horizontal = 4.dp, vertical = 1.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (node.value.isEmpty()) Text("输入", color = c.text3, fontSize = 10.sp)
                        inner()
                    }
                },
            )
        }

        is FormulaNode.Frac -> {
            FormulaNodeFrame(onRemove) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    FormulaNodeList(node.numerator, "分子", onUpdate = { onUpdate(node.copy(numerator = it)) })
                    Box(modifier = Modifier.fillMaxWidth().heightIn(min = 1.dp).background(c.text))
                    FormulaNodeList(node.denominator, "分母", onUpdate = { onUpdate(node.copy(denominator = it)) })
                }
            }
        }

        is FormulaNode.Sqrt -> {
            FormulaNodeFrame(onRemove) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (node.index != null) {
                        Column {
                            FormulaNodeList(node.index, "根指数", onUpdate = { onUpdate(node.copy(index = it)) })
                        }
                    }
                    Text("√", color = c.text, fontSize = 22.sp)
                    Column(modifier = Modifier.border(BorderStroke(1.dp, c.text), RoundedCornerShape(0.dp))) {
                        FormulaNodeList(node.radicand, "被开方数", onUpdate = { onUpdate(node.copy(radicand = it)) })
                    }
                }
            }
        }

        is FormulaNode.Script -> {
            FormulaNodeFrame(onRemove) {
                Row(verticalAlignment = Alignment.Bottom) {
                    FormulaNodeList(node.base, "底数", onUpdate = { onUpdate(node.copy(base = it)) })
                    Column {
                        if (node.sup != null) {
                            FormulaNodeList(node.sup, "上标", onUpdate = { onUpdate(node.copy(sup = it)) })
                        }
                        if (node.sub != null) {
                            FormulaNodeList(node.sub, "下标", onUpdate = { onUpdate(node.copy(sub = it)) })
                        }
                    }
                }
            }
        }

        is FormulaNode.Delim -> {
            val marks = when (node.delim) {
                DelimKind.PAREN -> "(" to ")"
                DelimKind.BRACKET -> "[" to "]"
                DelimKind.BRACE -> "{" to "}"
                DelimKind.BAR -> "|" to "|"
            }
            FormulaNodeFrame(onRemove) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(marks.first, color = c.text, fontSize = 20.sp)
                    FormulaNodeList(node.inner, "括号内", onUpdate = { onUpdate(node.copy(inner = it)) })
                    Text(marks.second, color = c.text, fontSize = 20.sp)
                }
            }
        }

        is FormulaNode.Matrix -> {
            FormulaNodeFrame(onRemove) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("⎛", color = c.text, fontSize = 18.sp)
                    node.rows.forEachIndexed { r, row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            row.forEachIndexed { col, cell ->
                                FormulaNodeList(cell, "矩阵元素", onUpdate = { updated ->
                                    onUpdate(node.copy(rows = node.rows.mapIndexed { ri, cells ->
                                        if (ri == r) cells.mapIndexed { ci, old -> if (ci == col) updated else old } else cells
                                    }))
                                })
                            }
                        }
                    }
                    Text("⎝", color = c.text, fontSize = 18.sp)
                    Row {
                        OutlinedButton(onClick = {
                            val cols = node.rows.firstOrNull()?.size ?: 2
                            onUpdate(node.copy(rows = node.rows + listOf(List(cols) { listOf<FormulaNode>(textNode()) })))
                        }) { Text("＋行", fontSize = 9.sp, color = c.primary) }
                        OutlinedButton(onClick = {
                            onUpdate(node.copy(rows = node.rows.map { it + listOf(listOf<FormulaNode>(textNode()) ) }))
                        }) { Text("＋列", fontSize = 9.sp, color = c.primary) }
                    }
                }
            }
        }

        is FormulaNode.BigOp -> {
            val symbol = when (node.op) {
                BigOpKind.SUM -> "∑"
                BigOpKind.INT -> "∫"
                BigOpKind.LIM -> "lim"
            }
            FormulaNodeFrame(onRemove) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(symbol, color = c.text, fontSize = 20.sp)
                    Column {
                        if (node.sup != null) FormulaNodeList(node.sup, "上限", onUpdate = { onUpdate(node.copy(sup = it)) })
                        if (node.sub != null) FormulaNodeList(node.sub, "下限", onUpdate = { onUpdate(node.copy(sub = it)) })
                    }
                }
            }
        }
    }
}

@Composable
private fun FormulaNodeFrame(onRemove: () -> Unit, content: @Composable () -> Unit) {
    val c = LocalAppColors.current
    Column(
        modifier = Modifier
            .clip(RoundedCornerShape(7.dp))
            .background(c.surface2)
            .border(1.dp, c.line2, RoundedCornerShape(7.dp))
            .padding(horizontal = 5.dp, vertical = 3.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        OutlinedButton(onClick = onRemove, modifier = Modifier.heightIn(min = 20.dp)) {
            Text("×", fontSize = 9.sp, color = c.text3)
        }
        content()
    }
}

@Composable
private fun FormulaNodeList(
    nodes: List<FormulaNode>,
    slotLabel: String,
    onUpdate: (List<FormulaNode>) -> Unit,
) {
    val c = LocalAppColors.current
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        nodes.forEachIndexed { index, node ->
            FormulaNodeEditor(
                node = node,
                slotLabel = slotLabel,
                onUpdate = { updated -> onUpdate(nodes.map { if (it.id == updated.id) updated else it }) },
                onRemove = { onUpdate(nodes.filterNot { it.id == node.id }.ifEmpty { listOf(textNode()) }) },
            )
        }
        OutlinedButton(
            onClick = { onUpdate(nodes + textNode()) },
            modifier = Modifier.heightIn(min = 20.dp),
        ) { Text("＋", fontSize = 9.sp, color = c.primary) }
    }
}

@Composable
fun FormulaEditor(
    value: String,
    onValueChange: (String) -> Unit,
    onFocus: () -> Unit,
    placeholder: String = "输入题干，点击“分式/根式”插入二维公式…",
) {
    val c = LocalAppColors.current
    var segments by remember { mutableStateOf(parseDocument(value)) }
    var activeTextIndex by remember { mutableStateOf(-1) }
    var caret by remember { mutableStateOf(0) }

    LaunchedEffect(value) {
        if (serializeDocument(segments) != value) segments = parseDocument(value)
    }

    fun commit() = onValueChange(serializeDocument(segments))

    fun insertNodes(nodes: List<FormulaNode>) {
        var index = activeTextIndex
        if (index < 0 || segments.getOrNull(index) !is DocSegment.Text) {
            index = segments.indexOfLast { it is DocSegment.Text }
        }
        if (index < 0) {
            segments = segments + DocSegment.Text()
            index = segments.lastIndex
        }
        val segment = segments[index] as DocSegment.Text
        val pos = caret.coerceIn(0, segment.value.length)
        val next = segments.toMutableList()
        next[index] = DocSegment.Text(value = segment.value.substring(0, pos))
        next.add(index + 1, DocSegment.Math(nodes = nodes))
        next.add(index + 2, DocSegment.Text(value = segment.value.substring(pos)))
        segments = next
        commit()
        activeTextIndex = index + 2
        caret = 0
    }

    fun insert(kind: String) {
        insertNodes(
            when (kind) {
                "frac" -> listOf(fracNode())
                "sqrt" -> listOf(sqrtNode())
                "sqrt-index" -> listOf(sqrtNode(true))
                "sup" -> listOf(scriptNode(ScriptKind.SUP))
                "sub" -> listOf(scriptNode(ScriptKind.SUB))
                "paren" -> listOf(delimNode(DelimKind.PAREN))
                "bracket" -> listOf(delimNode(DelimKind.BRACKET))
                "brace" -> listOf(delimNode(DelimKind.BRACE))
                "bar" -> listOf(delimNode(DelimKind.BAR))
                "matrix" -> listOf(matrixNode())
                "sum" -> listOf(bigOpNode(BigOpKind.SUM))
                "int" -> listOf(bigOpNode(BigOpKind.INT))
                "lim" -> listOf(bigOpNode(BigOpKind.LIM))
                else -> listOf(textNode())
            }
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(c.surface)
            .border(1.dp, c.line2, RoundedCornerShape(12.dp))
            .padding(10.dp),
    ) {
        Row(modifier = Modifier.horizontalScroll(rememberScrollState())) {
            Text("二维公式", color = c.text3, fontSize = 10.sp, modifier = Modifier.padding(end = 8.dp, top = 7.dp))
            listOf(
                "frac" to "分式", "sqrt" to "根式", "sqrt-index" to "n次根",
                "sup" to "上标", "sub" to "下标", "paren" to "( )", "brace" to "{ }",
                "matrix" to "矩阵", "sum" to "∑", "int" to "∫", "lim" to "lim",
            ).forEach { (key, label) ->
                OutlinedButton(onClick = { insert(key) }, modifier = Modifier.padding(end = 4.dp)) {
                    Text(label, fontSize = 10.sp, color = c.text2)
                }
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 8.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(c.surface3)
                .horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            segments.forEachIndexed { index, segment ->
                when (segment) {
                    is DocSegment.Text -> {
                        BasicTextField(
                            value = TextFieldValue(segment.value, TextRange(caret.coerceIn(0, segment.value.length))),
                            onValueChange = {
                                caret = it.selection.start
                                activeTextIndex = index
                                onFocus()
                                segments = segments.toMutableList().also { list -> list[index] = segment.copy(value = it.text) }
                                commit()
                            },
                            modifier = Modifier
                                .widthIn(min = 90.dp, max = 360.dp)
                                .heightIn(min = 34.dp)
                                .background(c.surface2, RoundedCornerShape(7.dp))
                                .padding(6.dp),
                            decorationBox = { inner ->
                                if (segment.value.isEmpty() && index == 0) Text(placeholder, color = c.text3, fontSize = 11.sp)
                                inner()
                            },
                        )
                    }
                    is DocSegment.Math -> {
                        Column(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(c.surface2)
                                .border(1.dp, c.line2, RoundedCornerShape(8.dp))
                                .padding(4.dp),
                        ) {
                            OutlinedButton(onClick = {
                                segments = segments.filterIndexed { i, _ -> i != index }
                                commit()
                            }) { Text("×", fontSize = 9.sp, color = c.text3) }
                            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                segment.nodes.forEach { node ->
                                    FormulaNodeEditor(
                                        node = node,
                                        onUpdate = { updated ->
                                            segments = segments.toMutableList().also { list ->
                                                list[index] = segment.copy(nodes = segment.nodes.map { if (it.id == updated.id) updated else it })
                                            }
                                            commit()
                                        },
                                        onRemove = {
                                            segments = segments.toMutableList().also { list ->
                                                list[index] = segment.copy(nodes = segment.nodes.filterNot { it.id == node.id })
                                            }
                                            commit()
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
        Text(
            "分子、分母、被开方数都是独立输入框；切回源码可粘贴 LaTeX。",
            color = c.text3, fontSize = 10.sp, modifier = Modifier.padding(top = 8.dp),
        )
    }
}
