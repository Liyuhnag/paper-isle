// File names, never their contents, determine the editor and download format.
export const formats = {
  markdown: { name: 'Markdown', extensions: ['.md', '.markdown', '.mdown', '.mkd'], mime: 'text/markdown' },
  yaml: { name: 'YAML', extensions: ['.yaml', '.yml'], mime: 'application/yaml' },
  xml: { name: 'XML', extensions: ['.xml'], mime: 'application/xml' },
}
const byExtension = new Map(
  Object.entries(formats).flatMap(([type, format]) => format.extensions.map((ext) => [ext, type])),
)
export function fileType(filename) {
  const dot = filename?.lastIndexOf('.')
  if (dot >= 0) return byExtension.get(filename.slice(dot).toLowerCase())
}
export function extension(filename) {
  return fileType(filename) ? filename.slice(filename.lastIndexOf('.')) : ''
}
export function stem(filename) {
  return filename.slice(0, filename.length - extension(filename).length)
}
export function withExtension(name, ext) {
  return fileType(name) ? name : name + ext
}
export function downloadBlob(file) {
  const text = file.eol && file.eol !== '\n' ? file.text.replaceAll('\n', file.eol) : file.text
  return new Blob([file.bom ? '\ufeff' : '', text], {
    type: formats[fileType(file.filename)].mime + ';charset=utf-8',
  })
}
