// Both the editor menu and the Agent suggestions use these defaults.
export const aiActions = {
  ask: { title: '询问 Agent', alias: 'ask', prompt: '' },
  polish: { title: '润色文字', alias: 'rs', prompt: '润色文字，保留原意，让表达更自然流畅。' },
  summary: {
    title: '总结笔记',
    alias: 'zj',
    prompt: '总结笔记的主要内容，提炼关键信息。',
    selection: '总结所选文字，提炼关键信息。',
  },
  continue: { title: '继续写作', alias: 'xx', prompt: '沿用当前的语气和风格，续写下一段。' },
  explain: {
    title: '解释文件结构',
    alias: 'js',
    prompt: '请解释文件结构和各部分的用途。',
    selection: '请解释所选内容及其用途。',
  },
  check: {
    title: '检查格式',
    alias: 'jc',
    prompt: '请检查文件格式，指出可能有误的行并给出修改建议。',
    selection: '请检查所选内容的格式。',
  },
}

export function actionPrompt(action, overrides, selected) {
  const base = aiActions[action]
  return overrides[action] ?? (selected ? base.selection : undefined) ?? base.prompt
}
