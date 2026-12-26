import { FileText, FileSliders, FileCode2 } from 'lucide-react'
import { fileType } from './formats'

const icons = { markdown: FileText, yaml: FileSliders, xml: FileCode2 }

export function FileIcon({ filename, type = fileType(filename), size = 16 }) {
  const Icon = icons[type]
  return <Icon className={'file-type type-' + type} size={size} aria-hidden="true" />
}
