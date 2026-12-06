package com.example.mistaka.ui

import java.util.concurrent.atomic.AtomicInteger

/** 与桌面 formulaAst.ts 对齐的轻量公式 AST。 */
sealed class FormulaNode {
    abstract val id: String

    data class Text(override val id: String = nextId(), val value: String = "") : FormulaNode()
    data class Frac(
        override val id: String = nextId(),
        val numerator: List<FormulaNode> = listOf(Text()),
        val denominator: List<FormulaNode> = listOf(Text()),
    ) : FormulaNode()
    data class Sqrt(
        override val id: String = nextId(),
        val index: List<FormulaNode>? = null,
        val radicand: List<FormulaNode> = listOf(Text()),
    ) : FormulaNode()
    data class Script(
        override val id: String = nextId(),
        val base: List<FormulaNode> = listOf(Text()),
        val sup: List<FormulaNode>? = null,
        val sub: List<FormulaNode>? = null,
    ) : FormulaNode()
    data class Delim(
        override val id: String = nextId(),
        val delim: DelimKind = DelimKind.PAREN,
        val inner: List<FormulaNode> = listOf(Text()),
    ) : FormulaNode()
    data class Matrix(
        override val id: String = nextId(),
        val rows: List<List<List<FormulaNode>>> = listOf(
            listOf(listOf(Text()), listOf(Text())),
            listOf(listOf(Text()), listOf(Text())),
        ),
    ) : FormulaNode()
    data class BigOp(
        override val id: String = nextId(),
        val op: BigOpKind = BigOpKind.SUM,
        val sup: List<FormulaNode>? = listOf(Text()),
        val sub: List<FormulaNode>? = listOf(Text()),
    ) : FormulaNode()
}

sealed class DocSegment {
    abstract val id: String

    data class Text(override val id: String = nextId(), val value: String = "") : DocSegment()
    data class Math(override val id: String = nextId(), val nodes: List<FormulaNode> = emptyList()) : DocSegment()
}

enum class ScriptKind { SUP, SUB }
enum class DelimKind { PAREN, BRACKET, BRACE, BAR }
enum class BigOpKind { SUM, INT, LIM }

private val ids = AtomicInteger(0)
private fun nextId(): String = "f${ids.incrementAndGet()}"

fun textNode(value: String = "") = FormulaNode.Text(value = value)
fun fracNode() = FormulaNode.Frac()
fun sqrtNode(withIndex: Boolean = false) = FormulaNode.Sqrt(
    index = if (withIndex) listOf(textNode()) else null,
)
fun scriptNode(kind: ScriptKind, base: String = "") = FormulaNode.Script(
    base = if (base.isEmpty()) listOf(textNode()) else listOf(textNode(base)),
    sup = if (kind == ScriptKind.SUP) listOf(textNode()) else null,
    sub = if (kind == ScriptKind.SUB) listOf(textNode()) else null,
)
fun delimNode(delim: DelimKind = DelimKind.PAREN) = FormulaNode.Delim(delim = delim)
fun matrixNode(rows: Int = 2, cols: Int = 2) = FormulaNode.Matrix(
    rows = List(rows) { List(cols) { listOf(textNode()) } },
)
fun bigOpNode(op: BigOpKind) = FormulaNode.BigOp(op = op)

private val BIG_OP_LATEX = mapOf(
    BigOpKind.SUM to "\\sum",
    BigOpKind.INT to "\\int",
    BigOpKind.LIM to "\\lim",
)

private val DELIM_LATEX = mapOf(
    DelimKind.PAREN to ("\\left(" to "\\right)"),
    DelimKind.BRACKET to ("\\left[" to "\\right]"),
    DelimKind.BRACE to ("\\left\\{" to "\\right\\}"),
    DelimKind.BAR to ("\\left|" to "\\right|"),
)

fun serializeNodes(nodes: List<FormulaNode>): String = nodes.joinToString("") { node ->
    when (node) {
        is FormulaNode.Text -> node.value
        is FormulaNode.Frac -> "\\frac{${serializeNodes(node.numerator)}}{${serializeNodes(node.denominator)}}"
        is FormulaNode.Sqrt -> if (node.index == null) {
            "\\sqrt{${serializeNodes(node.radicand)}}"
        } else {
            "\\sqrt[${serializeNodes(node.index)}]{${serializeNodes(node.radicand)}}"
        }
        is FormulaNode.Script -> buildString {
            append(serializeNodes(node.base))
            if (node.sub != null) append("_{${serializeNodes(node.sub)}}")
            if (node.sup != null) append("^{${serializeNodes(node.sup)}}")
        }
        is FormulaNode.Delim -> {
            val (left, right) = DELIM_LATEX.getValue(node.delim)
            "$left${serializeNodes(node.inner)}$right"
        }
        is FormulaNode.Matrix -> {
            val body = node.rows.joinToString(" \\\\ ") { row ->
                row.joinToString(" & ") { cell -> serializeNodes(cell) }
            }
            "\\begin{pmatrix}$body\\end{pmatrix}"
        }
        is FormulaNode.BigOp -> buildString {
            append(BIG_OP_LATEX.getValue(node.op))
            if (node.sub != null) append("_{${serializeNodes(node.sub)}}")
            if (node.sup != null) append("^{${serializeNodes(node.sup)}}")
        }
    }
}

fun serializeDocument(segments: List<DocSegment>): String = segments.joinToString("") { segment ->
    when (segment) {
        is DocSegment.Text -> segment.value
        is DocSegment.Math -> "$${serializeNodes(segment.nodes)}$"
    }
}

private fun isCommandAt(src: String, pos: Int, command: String): Boolean {
    if (!src.startsWith(command, pos)) return false
    val next = src.getOrNull(pos + command.length) ?: return true
    return !next.isLetter()
}

private data class Group(val content: String, val end: Int)

private fun parseGroup(src: String, pos: Int): Group? {
    if (src.getOrNull(pos) != '{') return null
    var depth = 0
    for (i in pos until src.length) {
        if (src[i] == '{' && (i == 0 || src[i - 1] != '\\')) depth++
        if (src[i] == '}' && (i == 0 || src[i - 1] != '\\')) {
            depth--
            if (depth == 0) return Group(src.substring(pos + 1, i), i + 1)
        }
    }
    return null
}

private fun parseBracket(src: String, pos: Int): Group? {
    if (src.getOrNull(pos) != '[') return null
    val end = src.indexOf(']', pos + 1)
    if (end < 0) return null
    return Group(src.substring(pos + 1, end), end + 1)
}

private fun parseDelimiter(src: String, pos: Int): Group? {
    if (src[pos] == '\\' && (src.getOrNull(pos + 1) == '{' || src.getOrNull(pos + 1) == '}')) return Group("brace", pos + 2)
    if (src[pos] == '(' || src[pos] == ')') return Group("paren", pos + 1)
    if (src[pos] == '[' || src[pos] == ']') return Group("bracket", pos + 1)
    if (src[pos] == '|') return Group("bar", pos + 1)
    if (src[pos] == '.') return Group("paren", pos + 1)
    return null
}

private fun findRightCommand(src: String, pos: Int): Int {
    var depth = 1
    var i = pos
    while (i < src.length) {
        if (isCommandAt(src, i, "\\left")) {
            depth++
            i += 4
        } else if (isCommandAt(src, i, "\\right")) {
            depth--
            if (depth == 0) return i
            i += 5
        }
        i++
    }
    return -1
}

private fun splitTopLevel(src: String, separator: String): List<String> {
    val parts = mutableListOf<String>()
    var depth = 0
    var start = 0
    var i = 0
    while (i < src.length) {
        if (src[i] == '{' && (i == 0 || src[i - 1] != '\\')) depth++
        if (src[i] == '}' && (i == 0 || src[i - 1] != '\\')) depth--
        val matches = depth == 0 && (if (separator == "&") src[i] == '&' else src.startsWith("\\\\", i))
        if (matches) {
            parts.add(src.substring(start, i))
            start = i + separator.length
            if (separator != "&") i++
        }
        i++
    }
    parts.add(src.substring(start))
    return parts
}

private fun attachScript(nodes: MutableList<FormulaNode>, marker: Char, content: String) {
    val group = parseNodes(content)
    val last = nodes.lastOrNull()
    if (last is FormulaNode.Script) {
        nodes[nodes.lastIndex] = if (marker == '^') last.copy(sup = group) else last.copy(sub = group)
        return
    }
    if (last is FormulaNode.BigOp) {
        nodes[nodes.lastIndex] = if (marker == '^') last.copy(sup = group) else last.copy(sub = group)
        return
    }
    if (last is FormulaNode.Text) nodes.removeAt(nodes.lastIndex)
    val base = if (last is FormulaNode.Text) listOf(last) else listOf(textNode(content))
    nodes.add(
        FormulaNode.Script(
            base = base,
            sup = if (marker == '^') group else null,
            sub = if (marker == '_') group else null,
        )
    )
}

private fun parseNodeScripts(src: String, start: Int): Triple<List<FormulaNode>?, List<FormulaNode>?, Int> {
    var pos = start
    var sup: List<FormulaNode>? = null
    var sub: List<FormulaNode>? = null
    while (pos < src.length && (src[pos] == '^' || src[pos] == '_') && src.getOrNull(pos + 1) == '{') {
        val group = parseGroup(src, pos + 1) ?: break
        if (src[pos] == '^') sup = parseNodes(group.content) else sub = parseNodes(group.content)
        pos = group.end
    }
    return Triple(sup, sub, pos)
}

private fun parseNodes(src: String): List<FormulaNode> {
    val nodes = mutableListOf<FormulaNode>()
    val buffer = StringBuilder()
    fun flush() {
        if (buffer.isNotEmpty()) {
            nodes.add(textNode(buffer.toString()))
            buffer.clear()
        }
    }
    var pos = 0
    while (pos < src.length) {
        if (isCommandAt(src, pos, "\\frac") || isCommandAt(src, pos, "\\dfrac")) {
            val len = if (src.startsWith("\\dfrac", pos)) 6 else 5
            val num = parseGroup(src, pos + len)
            if (num != null) {
                val den = parseGroup(src, num.end)
                if (den != null) {
                    flush()
                    nodes.add(FormulaNode.Frac(numerator = parseNodes(num.content), denominator = parseNodes(den.content)))
                    pos = den.end
                    continue
                }
            }
        }
        if (isCommandAt(src, pos, "\\sqrt")) {
            val index = parseBracket(src, pos + 5)
            val radicand = parseGroup(src, index?.end ?: (pos + 5))
            if (radicand != null) {
                flush()
                nodes.add(FormulaNode.Sqrt(index = index?.let { parseNodes(it.content) }, radicand = parseNodes(radicand.content)))
                pos = radicand.end
                continue
            }
        }
        if (isCommandAt(src, pos, "\\left")) {
            val left = parseDelimiter(src, pos + 5)
            if (left != null) {
                val rightPos = findRightCommand(src, left.end)
                if (rightPos >= 0) {
                    val right = parseDelimiter(src, rightPos + 6)
                    if (right != null) {
                        flush()
                        nodes.add(
                            FormulaNode.Delim(
                                delim = when (left.content) {
                                    "bracket" -> DelimKind.BRACKET
                                    "brace" -> DelimKind.BRACE
                                    "bar" -> DelimKind.BAR
                                    else -> DelimKind.PAREN
                                },
                                inner = parseNodes(src.substring(left.end, rightPos)),
                            )
                        )
                        pos = right.end
                        continue
                    }
                }
            }
        }
        if (src.startsWith("\\begin{pmatrix}", pos)) {
            val beginEnd = pos + "\\begin{pmatrix}".length
            val endMarker = src.indexOf("\\end{pmatrix}", beginEnd)
            if (endMarker >= 0) {
                flush()
                val body = src.substring(beginEnd, endMarker)
                nodes.add(
                    FormulaNode.Matrix(
                        rows = splitTopLevel(body, "\\\\").map { row ->
                            splitTopLevel(row, "&").map { cell -> parseNodes(cell.trim()) }
                        },
                    )
                )
                pos = endMarker + "\\end{pmatrix}".length
                continue
            }
        }
        val bigOpCmd = listOf("\\sum", "\\int", "\\lim").firstOrNull { isCommandAt(src, pos, it) }
        if (bigOpCmd != null) {
            val scripts = parseNodeScripts(src, pos + bigOpCmd.length)
            flush()
            nodes.add(
                FormulaNode.BigOp(
                    op = when (bigOpCmd) {
                        "\\int" -> BigOpKind.INT
                        "\\lim" -> BigOpKind.LIM
                        else -> BigOpKind.SUM
                    },
                    sup = scripts.first,
                    sub = scripts.second,
                )
            )
            pos = scripts.third
            continue
        }
        if ((src[pos] == '^' || src[pos] == '_') && src.getOrNull(pos + 1) == '{') {
            val group = parseGroup(src, pos + 1)
            if (group != null) {
                flush()
                attachScript(nodes, src[pos], group.content)
                pos = group.end
                continue
            }
        }
        buffer.append(src[pos])
        pos++
    }
    flush()
    return nodes
}

fun parseFormula(latex: String): List<FormulaNode> = parseNodes(latex)

fun parseDocument(input: String): List<DocSegment> {
    val segments = mutableListOf<DocSegment>()
    val regex = Regex("\\$([^$\\n]+)\\$")
    var last = 0
    regex.findAll(input).forEach { match ->
        if (match.range.first > last) {
            segments.add(DocSegment.Text(value = input.substring(last, match.range.first)))
        }
        segments.add(DocSegment.Math(nodes = parseFormula(match.groupValues[1])))
        last = match.range.first + match.value.length
    }
    if (last < input.length) segments.add(DocSegment.Text(value = input.substring(last)))
    if (segments.isEmpty()) segments.add(DocSegment.Text())
    return segments
}

fun nodeFromTemplate(template: String): List<FormulaNode> {
    val normalized = template.replace("□", "")
    return when {
        normalized.startsWith("\\frac") -> listOf(fracNode())
        normalized.startsWith("\\sqrt") -> listOf(sqrtNode(normalized.contains("[")))
        normalized.startsWith("^") -> listOf(scriptNode(ScriptKind.SUP))
        normalized.startsWith("_") -> listOf(scriptNode(ScriptKind.SUB))
        else -> parseNodes(normalized)
    }
}
