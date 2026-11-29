package com.example.mistaka.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

enum class MathField { TITLE, STEM, MY_ANSWER, CORRECT_ANSWER, ANALYSIS }

data class MathSnippet(val label: String, val template: String, val title: String)

/** 双端共享的 LaTeX 片段契约：顺序与标签须与桌面 FormulaKeyboard.vue 一致。 */
object MathKeyboardSpec {
    val groups: List<Pair<String, List<MathSnippet>>> = listOf(
        "常用" to listOf(
            MathSnippet("√", "\\sqrt{□}", "平方根"),
            MathSnippet("ⁿ√", "\\sqrt[□]{□}", "n 次方根"),
            MathSnippet("a/b", "\\frac{□}{□}", "分式"),
            MathSnippet("xⁿ", "^{□}", "上标"),
            MathSnippet("xₙ", "_{□}", "下标"),
            MathSnippet("( )", "\\left(□\\right)", "自动缩放括号"),
            MathSnippet("[ ]", "\\left[□\\right]", "自动缩放方括号"),
            MathSnippet("{ }", "\\left\\{□\\right\\}", "自动缩放花括号"),
            MathSnippet("| |", "\\left|□\\right|", "绝对值"),
            MathSnippet("⎛⎞", "\\begin{pmatrix}□ & □ \\\\ □ & □\\end{pmatrix}", "矩阵"),
            MathSnippet("∑", "\\sum_{□}^{□}", "求和"),
            MathSnippet("∫", "\\int_{□}^{□}", "积分"),
            MathSnippet("lim", "\\lim_{□ \\to □}", "极限"),
        ),
        "关系" to listOf(
            MathSnippet("≤", "\\leq ", "小于等于"),
            MathSnippet("≥", "\\geq ", "大于等于"),
            MathSnippet("≠", "\\neq ", "不等于"),
            MathSnippet("≈", "\\approx ", "约等于"),
            MathSnippet("±", "\\pm ", "正负号"),
            MathSnippet("∞", "\\infty ", "无穷"),
            MathSnippet("→", "\\to ", "推出/趋于"),
            MathSnippet("∈", "\\in ", "属于"),
            MathSnippet("⊂", "\\subset ", "子集"),
            MathSnippet("⊥", "\\perp ", "垂直"),
            MathSnippet("∥", "\\parallel ", "平行"),
        ),
        "希腊" to listOf(
            MathSnippet("α", "\\alpha ", "alpha"),
            MathSnippet("β", "\\beta ", "beta"),
            MathSnippet("γ", "\\gamma ", "gamma"),
            MathSnippet("Δ", "\\Delta ", "Delta"),
            MathSnippet("θ", "\\theta ", "theta"),
            MathSnippet("λ", "\\lambda ", "lambda"),
            MathSnippet("μ", "\\mu ", "mu"),
            MathSnippet("π", "\\pi ", "pi"),
            MathSnippet("σ", "\\sigma ", "sigma"),
            MathSnippet("φ", "\\varphi ", "varphi"),
            MathSnippet("Ω", "\\Omega ", "Omega"),
        ),
    )

    private fun insideMath(text: String, caret: Int): Boolean {
        var count = 0
        for (i in 0 until caret.coerceAtMost(text.length)) {
            if (text[i] == '$' && (i == 0 || text[i - 1] != '\\')) count++
        }
        return count % 2 == 1
    }

    fun insert(value: TextFieldValue, template: String): TextFieldValue {
        val text = value.text
        val start = value.selection.start.coerceIn(0, text.length)
        val end = value.selection.end.coerceIn(start, text.length)
        val wrap = !insideMath(text, start) && !text.substring(start, end).contains('$')
        val inserted = if (wrap) "$$template$" else template
        val next = text.substring(0, start) + inserted + text.substring(end)
        val placeholder = next.indexOf('□', start)
        val selection = if (placeholder >= 0) {
            TextRange(placeholder, placeholder + 1)
        } else {
            val caret = start + inserted.length
            TextRange(caret, caret)
        }
        return value.copy(text = next, selection = selection)
    }

    fun nextPlaceholder(value: TextFieldValue): TextFieldValue? {
        val text = value.text
        var pos = text.indexOf('□', value.selection.end.coerceAtMost(text.length))
        if (pos < 0) pos = text.indexOf('□')
        if (pos < 0) return null
        return value.copy(selection = TextRange(pos, pos + 1))
    }
}

@Composable
fun FormulaKeyboard(onInsert: (String) -> Unit, onNext: () -> Unit) {
    val c = LocalAppColors.current
    var activeGroup by remember { mutableStateOf(0) }
    Column(
        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(c.surface2).border(1.dp, c.line2, RoundedCornerShape(12.dp)).padding(10.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
            MathKeyboardSpec.groups.forEachIndexed { index, (name, _) ->
                OutlinedButton(
                    onClick = { activeGroup = index },
                    modifier = Modifier.padding(end = 6.dp),
                ) { Text(name, fontSize = 11.sp, color = if (activeGroup == index) c.primary else c.text2) }
            }
            OutlinedButton(onClick = onNext) { Text("下一个空位", fontSize = 11.sp) }
        }
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(top = 8.dp)) {
            MathKeyboardSpec.groups[activeGroup].second.forEach { snippet ->
                OutlinedButton(
                    onClick = { onInsert(snippet.template) },
                    modifier = Modifier.padding(end = 6.dp),
                ) { Text(snippet.label, fontSize = 14.sp, color = c.text) }
            }
        }
        Text(
            "先点需要编辑的输入框，再点按键；插入后会自动选中第一个 □，直接输入即可替换。",
            color = c.text3, fontSize = 10.sp, modifier = Modifier.padding(top = 8.dp),
        )
    }
}
