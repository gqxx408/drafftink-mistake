import katex from 'katex'

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

/** 只渲染 $...$ 行内公式；其余内容转义后按换行显示，不引入任意 HTML。 */
export function renderRichText(text: string, previewPlaceholders = false): string {
  return text.split('\n').map((line) =>
    line.split(/(\$[^$\n]+\$)/g).map((part) => {
      if (part.startsWith('$') && part.endsWith('$') && part.length > 2) {
        try {
          let expr = part.slice(1, -1)
          // 录入时的 □ 只是占位符，KaTeX 没有对应字形；预览阶段换成标准 \square。
          if (previewPlaceholders) expr = expr.replaceAll('□', '\\square')
          return katex.renderToString(expr, { throwOnError: false, trust: false })
        } catch {
          return escapeHtml(part)
        }
      }
      return escapeHtml(part)
    }).join(''),
  ).join('<br />')
}
