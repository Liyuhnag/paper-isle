import { parser, GFM } from '@lezer/markdown'
import { isolateHistory } from '@codemirror/commands'

const markdown = parser.configure(GFM)

// Delay resolving the location until upload completes. An undo, a changed
// destination or a copy of the literal Markdown inside code must be respected.
export function uploadEdit(text, local, url) {
  let change
  markdown.parse(text).iterate({
    enter(node) {
      if (change || node.name !== 'Image') return
      const dest = node.node.getChild('URL')
      if (dest && text.slice(dest.from, dest.to) === local)
        change = { from: dest.from, to: dest.to, insert: url }
    },
  })
  return change
}
export function applyUpload(view, local, url, samePaste) {
  const change = uploadEdit(view.state.doc.toString(), local, url)
  if (!change) return
  // Compose the provisional and final destinations into one undo step only
  // while the paste is still the latest edit. Never group unrelated typing.
  view.dispatch({
    changes: change,
    userEvent: samePaste ? 'input.type.compose' : 'input.upload',
    annotations: isolateHistory.of('after'),
  })
}
