export interface MathInsertion {
  text: string
  selectionStart: number
  selectionEnd: number
}

/** 统计光标前的未转义 $，奇数表示已经在 $...$ 公式内部。 */
export function insideMath(text: string, caret: number): boolean {
  let count = 0
  for (let i = 0; i < caret; i += 1) {
    if (text[i] === '$' && text[i - 1] !== '\\') count += 1
  }
  return count % 2 === 1
}

/** 在光标处插入 LaTeX 片段；不在公式内时自动包 $...$，并选中首个 □ 占位符。 */
export function insertMathSnippet(
  text: string,
  start: number,
  end: number,
  template: string,
): MathInsertion {
  const wrap = !insideMath(text, start) && !text.slice(start, end).includes('$')
  const inserted = wrap ? `$${template}$` : template
  const next = text.slice(0, start) + inserted + text.slice(end)
  const placeholder = next.indexOf('□', start)
  if (placeholder >= 0) {
    return { text: next, selectionStart: placeholder, selectionEnd: placeholder + 1 }
  }
  const caret = start + inserted.length
  return { text: next, selectionStart: caret, selectionEnd: caret }
}

/** 跳到下一个 □；没有后续占位符时回到第一个，形成循环。 */
export function nextPlaceholder(text: string, caret: number): MathInsertion | null {
  let pos = text.indexOf('□', caret)
  if (pos < 0) pos = text.indexOf('□', 0)
  if (pos < 0) return null
  return { text, selectionStart: pos, selectionEnd: pos + 1 }
}
