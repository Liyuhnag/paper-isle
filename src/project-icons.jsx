import { useState } from 'react'
import {
  ArrowUpRight,
  BookOpen,
  Bookmark,
  BriefcaseBusiness,
  Camera,
  Check,
  CodeXml,
  Coffee,
  Compass,
  Feather,
  Folder,
  FolderOpen,
  Heart,
  Layers3,
  Leaf,
  Lightbulb,
  Map,
  MountainSnow,
  Music2,
  Palette,
  Plane,
  Rocket,
  RotateCcw,
  Sparkles,
  Star,
  Telescope,
  TentTree,
} from 'lucide-react'
import { leafOf } from './projects'

const shapes = {
  folder: [Folder, '文件夹'],
  mountain: [MountainSnow, '山峰'],
  design: [Layers3, '图层'],
  book: [BookOpen, '书本'],
  star: [Star, '星标'],
  heart: [Heart, '爱心'],
  bookmark: [Bookmark, '书签'],
  idea: [Lightbulb, '灵感'],
  compass: [Compass, '指南针'],
  map: [Map, '地图'],
  plane: [Plane, '飞机'],
  camp: [TentTree, '露营'],
  camera: [Camera, '相机'],
  coffee: [Coffee, '咖啡'],
  leaf: [Leaf, '树叶'],
  pen: [Feather, '羽毛'],
  case: [BriefcaseBusiness, '工作'],
  code: [CodeXml, '代码'],
  palette: [Palette, '调色板'],
  music: [Music2, '音乐'],
  rocket: [Rocket, '火箭'],
  telescope: [Telescope, '望远镜'],
  sparkles: [Sparkles, '星光'],
  arrow: [ArrowUpRight, '箭头'],
}
const tones = {
  violet: '紫色',
  blue: '蓝色',
  cyan: '青色',
  green: '绿色',
  amber: '橙色',
  rose: '粉色',
  red: '红色',
  gray: '灰色',
}
export function ProjectIcon({ icon }) {
  const Shape = shapes[icon.shape][0]
  return (
    <span className={'project-icon tone-' + icon.tone} data-icon={icon.shape}>
      <Shape />
    </span>
  )
}

export function FolderIcon({ project, path, open = false }) {
  if (!path) return <ProjectIcon icon={project.icon} />
  const icon = project.folderIcons.get(path)
  if (!icon) return open ? <FolderOpen size={16} /> : <Folder size={16} />
  const Shape = shapes[icon.shape][0]
  return <Shape className={'custom-folder tone-' + icon.tone} data-icon={icon.shape} size={16} />
}

export function IconPicker({ project, path, save, close }) {
  const current = path ? project.folderIcons.get(path) : project.icon
  const [icon, setIcon] = useState(current)
  const preview = icon || { shape: 'folder', tone: 'gray' }
  return (
    <div className="icon-picker">
      <div className="icon-preview">
        <ProjectIcon icon={preview} />
        <span>{leafOf(path) || project.name}</span>
        <button onClick={() => setIcon(path ? undefined : project.defaultIcon)}>
          <RotateCcw size={13} />
          恢复默认
        </button>
      </div>
      <div className="tones" role="group" aria-label="图标颜色">
        {Object.entries(tones).map(([tone, label]) => (
          <button
            key={tone}
            className={'tone-' + tone}
            title={label}
            aria-label={label}
            aria-pressed={tone === preview.tone}
            onClick={() => setIcon({ ...preview, tone })}
          >
            {tone === preview.tone && <Check size={14} />}
          </button>
        ))}
      </div>
      <div className={'icon-grid tone-' + preview.tone} role="group" aria-label="图标样式">
        {Object.entries(shapes).map(([shape, [Shape, label]]) => (
          <button
            key={shape}
            title={label}
            aria-label={label}
            data-autofocus={shape === preview.shape ? '' : undefined}
            aria-pressed={shape === preview.shape}
            onClick={() => setIcon({ ...preview, shape })}
          >
            <Shape size={19} />
          </button>
        ))}
      </div>
      <div className="dialog-actions">
        <button onClick={close}>取消</button>
        <button type="submit" onClick={() => save(icon)}>
          完成
        </button>
      </div>
    </div>
  )
}
