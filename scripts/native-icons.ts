// NSH embeds the generated SVG strings at compile time. Only regeneration needs npm.
import { readFile, writeFile } from 'node:fs/promises'
import * as icons from 'lucide-static'

const names = [
  'LibraryBig',
  'Compass',
  'Import',
  'BookPlus',
  'KeyRound',
  'PlugZap',
  'CircleAlert',
  'Info',
  'Lightbulb',
  'Star',
  'TriangleAlert',
  'OctagonAlert',
  'CircleCheck',
  'Logo',
  'Plane',
  'Codex',
  'ChevronDown',
  'ChevronRight',
  'ChevronLeft',
  'PanelLeft',
  'PanelLeftClose',
  'PanelRightClose',
  'Search',
  'Settings2',
  'Moon',
  'Sun',
  'Folder',
  'FolderOpen',
  'FolderInput',
  'RefreshCw',
  'FileText',
  'FileType',
  'FileSliders',
  'FileCode2',
  'Image',
  'Ellipsis',
  'BookOpen',
  'PencilLine',
  'Sparkles',
  'Code2',
  'Minimize',
  'Maximize',
  'Plus',
  'History',
  'ShieldCheck',
  'ListFilter',
  'WandSparkles',
  'PenLine',
  'ArrowUpRight',
  'ArrowUp',
  'ArrowDown',
  'AtSign',
  'Brain',
  'Cloud',
  'Eye',
  'Square',
  'X',
  'Asterisk',
  'Check',
  'Save',
  'Download',
  'FilePlus2',
  'Columns3',
  'ArrowRight',
  'ArrowLeft',
  'RotateCcw',
  'Upload',
  'Palette',
  'Type',
  'CaseSensitive',
  'Languages',
  'Bot',
  'Images',
  'BookMarked',
  'Bookmark',
  'BookmarkCheck',
  'Minus',
  'ZoomIn',
  'ZoomOut',
  'Copy',
  'Trash2',
  'Undo2',
  'Redo2',
  'Highlighter',
  'Underline',
  'UnderlineWave',
  'NotebookPen',
  'MessageSquare',
  'Quote',
  'TextQuote',
  'FolderPlus',
  'Pencil',
  'List',
  'ListOrdered',
  'SquareCheckBig',
  'SquareCode',
  'Table2',
  'Text',
  'ListTodo',
  'Bold',
  'Italic',
  'Strikethrough',
  'Table',
  'Link',
  'Link2',
  'Scissors',
  'TextCursorInput',
  'Blend',
  'PanelsTopLeft',
  'Heading1',
  'Heading2',
  'Heading3',
  'Heading4',
  'Heading5',
  'Heading6',
  'CheckCheck',
  'AlignLeft',
  'AlignCenter',
  'AlignRight',
  'Clipboard',
  'TextSelect',
  'BookText',
  'ScanText',
  'PanelRight',
  'Expand',
  'Contrast',
  'SunMoon',
  'Monitor',
  'Globe',
  'MessageCircle',
  'BetweenHorizontalStart',
  'RectangleEllipsis',
  'FilePenLine',
  'CornerDownLeft',
  'TextSearch',
  'EyeOff',
  'HelpCircle',
  'QrCode',
] as const

const root = new URL('../src-nsh/', import.meta.url)
const art: Record<string, string> = {}
for (const name of names) {
  if (name === 'Logo' || name === 'Plane' || name === 'Codex' || name === 'UnderlineWave') {
    art[name] = (await readFile(new URL('icons/' + name + '.svg', root), 'utf8')).trim()
    continue
  }
  // Keep the original viewBox and shape attributes. NSH sets size and tint.
  const width = name === 'Asterisk' ? '2.8' : '1.75'
  art[name] = icons[name]
    .trim()
    .replace(/<svg[^>]*>/, (tag) =>
      tag
        .replace(/\s+(?:class|width|height)="[^"]*"/g, '')
        .replace(/\s+/g, ' ')
        .replace(' >', '>')
        .replace('stroke-width="2"', 'stroke-width="' + width + '"'),
    )
    .replace(/>\s+</g, '><')
    .replace(/<(\w+)([^>]*?)\s*\/>/g, '<$1$2></$1>')
}
art.CheckBold = art.Check.replace('stroke-width="1.75"', 'stroke-width="3"')

const output = new URL('art.json', root)
const content = JSON.stringify(art, null, 2) + '\n'
if (process.argv.includes('--check')) {
  if ((await readFile(output, 'utf8')) !== content) throw Error('图标需要更新，请运行 npm run desktop:icons')
} else {
  await writeFile(output, content)
}
