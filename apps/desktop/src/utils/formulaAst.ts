/**
 * 题干公式的轻量 AST：只覆盖软键盘提供的 LaTeX 子集。
 * 目标是让分式、根式、上下标、括号、矩阵、大型运算符都可二维编辑。
 */

export type BigOpKind = 'sum' | 'int' | 'lim'
export type DelimKind = 'paren' | 'bracket' | 'brace' | 'bar'

export type FormulaNode =
  | { id: string; kind: 'text'; value: string }
  | { id: string; kind: 'frac'; numerator: FormulaNode[]; denominator: FormulaNode[] }
  | { id: string; kind: 'sqrt'; index: FormulaNode[] | null; radicand: FormulaNode[] }
  | {
      id: string
      kind: 'script'
      base: FormulaNode[]
      sup: FormulaNode[] | null
      sub: FormulaNode[] | null
    }
  | { id: string; kind: 'delim'; delim: DelimKind; inner: FormulaNode[] }
  | { id: string; kind: 'matrix'; rows: FormulaNode[][][] }
  | { id: string; kind: 'bigop'; op: BigOpKind; sup: FormulaNode[] | null; sub: FormulaNode[] | null }

export type DocumentSegment =
  | { id: string; kind: 'text'; value: string }
  | { id: string; kind: 'math'; nodes: FormulaNode[] }

let idCounter = 0
function nextId(): string {
  idCounter += 1
  return `f${idCounter}`
}

export function textNode(value = ''): FormulaNode {
  return { id: nextId(), kind: 'text', value }
}

export function fracNode(): FormulaNode {
  return { id: nextId(), kind: 'frac', numerator: [textNode()], denominator: [textNode()] }
}

export function sqrtNode(withIndex = false): FormulaNode {
  return {
    id: nextId(),
    kind: 'sqrt',
    index: withIndex ? [textNode()] : null,
    radicand: [textNode()],
  }
}

export function scriptNode(kind: 'sup' | 'sub', baseText = ''): FormulaNode {
  return {
    id: nextId(),
    kind: 'script',
    base: baseText ? [textNode(baseText)] : [textNode()],
    sup: kind === 'sup' ? [textNode()] : null,
    sub: kind === 'sub' ? [textNode()] : null,
  }
}

export function delimNode(delim: DelimKind = 'paren'): FormulaNode {
  return { id: nextId(), kind: 'delim', delim, inner: [textNode()] }
}

export function matrixNode(rows = 2, cols = 2): FormulaNode {
  return {
    id: nextId(),
    kind: 'matrix',
    rows: Array.from({ length: rows }, () => Array.from({ length: cols }, () => [textNode()])),
  }
}

export function bigOpNode(op: BigOpKind): FormulaNode {
  return { id: nextId(), kind: 'bigop', op, sup: [textNode()], sub: [textNode()] }
}

const BIG_OP_LATEX: Record<BigOpKind, string> = {
  sum: '\\sum',
  int: '\\int',
  lim: '\\lim',
}

const DELIM_LATEX: Record<DelimKind, [string, string]> = {
  paren: ['\\left(', '\\right)'],
  bracket: ['\\left[', '\\right]'],
  brace: ['\\left\\{', '\\right\\}'],
  bar: ['\\left|', '\\right|'],
}

export function serializeNodes(nodes: FormulaNode[]): string {
  return nodes.map((node) => {
    switch (node.kind) {
      case 'text':
        return node.value
      case 'frac':
        return `\\frac{${serializeNodes(node.numerator)}}{${serializeNodes(node.denominator)}}`
      case 'sqrt':
        return node.index === null
          ? `\\sqrt{${serializeNodes(node.radicand)}}`
          : `\\sqrt[${serializeNodes(node.index)}]{${serializeNodes(node.radicand)}}`
      case 'script': {
        let out = serializeNodes(node.base)
        if (node.sub !== null) out += `_{${serializeNodes(node.sub)}}`
        if (node.sup !== null) out += `^{${serializeNodes(node.sup)}}`
        return out
      }
      case 'delim': {
        const [left, right] = DELIM_LATEX[node.delim]
        return `${left}${serializeNodes(node.inner)}${right}`
      }
      case 'matrix': {
        const body = node.rows.map((row) => row.map((cell) => serializeNodes(cell)).join(' & ')).join(' \\\\ ')
        return `\\begin{pmatrix}${body}\\end{pmatrix}`
      }
      case 'bigop': {
        let out = BIG_OP_LATEX[node.op]
        if (node.sub !== null) out += `_{${serializeNodes(node.sub)}}`
        if (node.sup !== null) out += `^{${serializeNodes(node.sup)}}`
        return out
      }
    }
  }).join('')
}

export function serializeDocument(segments: DocumentSegment[]): string {
  return segments.map((segment) => segment.kind === 'text'
    ? segment.value
    : `$${serializeNodes(segment.nodes)}$`).join('')
}

function isCommandAt(src: string, pos: number, command: string): boolean {
  if (!src.startsWith(command, pos)) return false
  const next = src[pos + command.length]
  return next === undefined || !/[A-Za-z]/.test(next)
}

function parseGroup(src: string, pos: number): { content: string; end: number } | null {
  if (src[pos] !== '{') return null
  let depth = 0
  for (let i = pos; i < src.length; i += 1) {
    if (src[i] === '{' && src[i - 1] !== '\\') depth += 1
    if (src[i] === '}' && src[i - 1] !== '\\') {
      depth -= 1
      if (depth === 0) return { content: src.slice(pos + 1, i), end: i + 1 }
    }
  }
  return null
}

function parseBracket(src: string, pos: number): { content: string; end: number } | null {
  if (src[pos] !== '[') return null
  const end = src.indexOf(']', pos + 1)
  if (end < 0) return null
  return { content: src.slice(pos + 1, end), end: end + 1 }
}

function parseDelimiter(src: string, pos: number): { value: string; end: number } | null {
  if (src[pos] === '\\' && (src[pos + 1] === '{' || src[pos + 1] === '}')) return { value: 'brace', end: pos + 2 }
  if (src[pos] === '(' || src[pos] === ')') return { value: 'paren', end: pos + 1 }
  if (src[pos] === '[' || src[pos] === ']') return { value: 'bracket', end: pos + 1 }
  if (src[pos] === '|') return { value: 'bar', end: pos + 1 }
  if (src[pos] === '.') return { value: 'paren', end: pos + 1 }
  return null
}

function findRightCommand(src: string, pos: number): number {
  let depth = 1
  for (let i = pos; i < src.length; i += 1) {
    if (isCommandAt(src, i, '\\left')) {
      depth += 1
      i += 4
      continue
    }
    if (isCommandAt(src, i, '\\right')) {
      depth -= 1
      if (depth === 0) return i
      i += 5
    }
  }
  return -1
}

function splitTopLevel(src: string, separator: '&' | '\\\\'): string[] {
  const parts: string[] = []
  let depth = 0
  let start = 0
  for (let i = 0; i < src.length; i += 1) {
    if (src[i] === '{' && src[i - 1] !== '\\') depth += 1
    if (src[i] === '}' && src[i - 1] !== '\\') depth -= 1
    if (depth === 0 && (separator === '&' ? src[i] === '&' : src.startsWith('\\\\', i))) {
      parts.push(src.slice(start, i))
      start = i + separator.length
      if (separator === '\\\\') i += 1
    }
  }
  parts.push(src.slice(start))
  return parts
}

function attachScript(nodes: FormulaNode[], marker: '^' | '_', content: string): void {
  const group = parseNodes(content)
  const last = nodes[nodes.length - 1]
  if (last && last.kind !== 'text') {
    if (last.kind === 'script') {
      if (marker === '^') last.sup = group
      else last.sub = group
      return
    }
    if (last.kind === 'bigop') {
      if (marker === '^') last.sup = group
      else last.sub = group
      return
    }
  }
  const base = last && last.kind === 'text' ? [last] : [textNode(content)]
  if (last && last.kind === 'text') nodes.pop()
  nodes.push({
    id: nextId(),
    kind: 'script',
    base,
    sup: marker === '^' ? group : null,
    sub: marker === '_' ? group : null,
  })
}

function parseNodeScripts(src: string, start: number): { sup: FormulaNode[] | null; sub: FormulaNode[] | null; end: number } {
  let pos = start
  let sup: FormulaNode[] | null = null
  let sub: FormulaNode[] | null = null
  while (pos < src.length && (src[pos] === '^' || src[pos] === '_') && src[pos + 1] === '{') {
    const group = parseGroup(src, pos + 1)
    if (!group) break
    if (src[pos] === '^') sup = parseNodes(group.content)
    else sub = parseNodes(group.content)
    pos = group.end
  }
  return { sup, sub, end: pos }
}

function parseNodes(src: string): FormulaNode[] {
  const nodes: FormulaNode[] = []
  let buffer = ''
  let pos = 0
  const flush = () => {
    if (!buffer) return
    nodes.push(textNode(buffer))
    buffer = ''
  }

  while (pos < src.length) {
    if (isCommandAt(src, pos, '\\frac') || isCommandAt(src, pos, '\\dfrac')) {
      const commandLength = src.startsWith('\\dfrac', pos) ? 6 : 5
      const num = parseGroup(src, pos + commandLength)
      if (num) {
        const den = parseGroup(src, num.end)
        if (den) {
          flush()
          nodes.push({
            id: nextId(),
            kind: 'frac',
            numerator: parseNodes(num.content),
            denominator: parseNodes(den.content),
          })
          pos = den.end
          continue
        }
      }
    }

    if (isCommandAt(src, pos, '\\sqrt')) {
      const index = parseBracket(src, pos + 5)
      const radicand = parseGroup(src, index ? index.end : pos + 5)
      if (radicand) {
        flush()
        nodes.push({
          id: nextId(),
          kind: 'sqrt',
          index: index ? parseNodes(index.content) : null,
          radicand: parseNodes(radicand.content),
        })
        pos = radicand.end
        continue
      }
    }

    if (isCommandAt(src, pos, '\\left')) {
      const left = parseDelimiter(src, pos + 5)
      if (left) {
        const rightPos = findRightCommand(src, left.end)
        if (rightPos >= 0) {
          const right = parseDelimiter(src, rightPos + 6)
          if (right) {
            flush()
            nodes.push({
              id: nextId(),
              kind: 'delim',
              delim: left.value as DelimKind,
              inner: parseNodes(src.slice(left.end, rightPos)),
            })
            pos = right.end
            continue
          }
        }
      }
    }

    if (src.startsWith('\\begin{pmatrix}', pos)) {
      const beginEnd = pos + '\\begin{pmatrix}'.length
      const endMarker = src.indexOf('\\end{pmatrix}', beginEnd)
      if (endMarker >= 0) {
        flush()
        const body = src.slice(beginEnd, endMarker)
        nodes.push({
          id: nextId(),
          kind: 'matrix',
          rows: splitTopLevel(body, '\\\\').map((row) => splitTopLevel(row, '&').map((cell) => parseNodes(cell.trim()))),
        })
        pos = endMarker + '\\end{pmatrix}'.length
        continue
      }
    }

    const bigOp = (['\\sum', '\\int', '\\lim'] as const).find((cmd) => isCommandAt(src, pos, cmd))
    if (bigOp) {
      const scripts = parseNodeScripts(src, pos + bigOp.length)
      flush()
      nodes.push({
        id: nextId(),
        kind: 'bigop',
        op: bigOp.slice(1) as BigOpKind,
        sup: scripts.sup,
        sub: scripts.sub,
      })
      pos = scripts.end
      continue
    }

    if ((src[pos] === '^' || src[pos] === '_') && src[pos + 1] === '{') {
      const group = parseGroup(src, pos + 1)
      if (group) {
        flush()
        attachScript(nodes, src[pos] as '^' | '_', group.content)
        pos = group.end
        continue
      }
    }

    buffer += src[pos]
    pos += 1
  }
  flush()
  return nodes
}

export function parseFormula(latex: string): FormulaNode[] {
  return parseNodes(latex)
}

export function parseDocument(input: string): DocumentSegment[] {
  const segments: DocumentSegment[] = []
  const pattern = /\$([^$\n]+)\$/g
  let last = 0
  let match: RegExpExecArray | null
  while ((match = pattern.exec(input)) !== null) {
    if (match.index > last) {
      segments.push({ id: nextId(), kind: 'text', value: input.slice(last, match.index) })
    }
    segments.push({ id: nextId(), kind: 'math', nodes: parseFormula(match[1]) })
    last = match.index + match[0].length
  }
  if (last < input.length) {
    segments.push({ id: nextId(), kind: 'text', value: input.slice(last) })
  }
  if (segments.length === 0) segments.push({ id: nextId(), kind: 'text', value: '' })
  return segments
}

export function nodeFromTemplate(template: string): FormulaNode[] {
  const normalized = template.replaceAll('□', '')
  if (normalized.startsWith('\\frac')) return [fracNode()]
  if (normalized.startsWith('\\sqrt')) return [sqrtNode(normalized.includes('['))]
  if (normalized.startsWith('^')) return [scriptNode('sup')]
  if (normalized.startsWith('_')) return [scriptNode('sub')]
  return parseNodes(normalized)
}
