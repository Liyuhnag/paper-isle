// A code span can contain backticks. Its delimiter must be longer than any run inside it.
export function codeDelimiters(text) {
  const width = (text.match(/`+/g) || []).reduce((n, run) => Math.max(n, run.length + 1), 1)
  const ticks = '`'.repeat(width)
  const pad = text.startsWith('`') || text.endsWith('`') || hasCodePadding(text)
  return pad ? { before: ticks + ' ', after: ' ' + ticks } : { before: ticks, after: ticks }
}

// Markdown strips a single space on each side unless the whole span consists of spaces.
export function hasCodePadding(text) {
  return text.startsWith(' ') && text.endsWith(' ') && /[^ ]/.test(text)
}
