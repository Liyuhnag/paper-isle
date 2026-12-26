import richNote from '../assets/列表与图文.md'
import typography from '../assets/Markdown 排版示例.md'
import codeBlocks from '../assets/代码块示例.md'
import inlineQuote from '../assets/行内代码与引用.md'
import headingQuote from '../assets/标题与引用.md'

const travel = [
  {
    folder: '行程计划',
    name: '山野漫游计划',
    cover: true,
    text: `# 山野漫游计划

![湖边的木屋和雪山](山谷.webp)

> 把周末交给山野，去听风穿过松林的声音。

这次想去山里住上 **两天一夜**。不赶路，也不打卡，沿着湖边的小径慢慢走，等一场日落，再看清晨的第一缕光落在雪山上。

## 行程安排

- **第一天**　抵达山脚，沿湖徒步，在林间小屋过夜。
- **第二天**　清晨登上观景台，午后从山谷返回。

## 出发清单

- [x] 预订湖边的木屋
- [x] 下载离线地图
- [ ] 整理登山装备和急救包
- [ ] 给相机和充电宝充满电

## 路上的小事

带一本空白的速写本，记下沿途见到的植物。到了湖边，试着画一画傍晚水面的颜色。

如果遇到下雨，就在木屋里读完那本放了很久的书。`,
  },
  {
    folder: '行程计划',
    name: '京都散步地图',
    text: `# 京都散步地图

> 一条适合在雨后散步的小路。

## 从鸭川出发

日出前从三条大桥沿河向北走。河边有骑车去上学的人，白鹭在浅水里安静地等鱼。

## 午后

- 在出町柳找一间小咖啡店
- 去旧书店挑一张明信片
- 在河堤上看落日`,
  },
  {
    folder: '行程计划',
    filename: '行程配置.yaml',
    text: `# 湖边小屋 · 周末徒步
trip:
  name: 山野漫游
  days: 2
  travelers: 4
  overnight: true

route:
  - day: 1
    from: 山脚车站
    to: 湖边小屋
    distance_km: 6.5
  - day: 2
    from: 湖边小屋
    to: 清晨观景台
    distance_km: 3.2

gear:
  required: [登山鞋, 头灯, 水壶]
  optional: [相机, 望远镜]`,
  },
  {
    folder: '行程计划',
    filename: '路线地标.xml',
    text: `<?xml version="1.0" encoding="UTF-8"?>
<route name="山野漫游">
  <!-- 第一天，沿湖徒步 -->
  <day number="1">
    <stop time="09:30">山脚车站</stop>
    <stop time="12:00">松林栈道</stop>
    <stop time="16:30">湖边小屋</stop>
  </day>

  <!-- 第二天，登高看日出 -->
  <day number="2">
    <stop time="05:00">清晨观景台</stop>
    <stop time="10:00">山谷溪流</stop>
    <stop time="14:00">山脚车站</stop>
  </day>
</route>`,
  },
  {
    folder: '沿途随笔',
    name: '海边日记',
    text: `# 海边日记

## 六月，晴

早上醒来，窗帘像一面鼓起的帆。渔船还没回来，码头上只有一只橘猫。

> 潮水退了，留下小小的镜子。`,
  },
  {
    folder: '参考资料/装备',
    name: '徒步清单',
    text: `# 徒步清单

- [ ] 登山鞋和防水外套
- [ ] 水壶和路餐
- [ ] 头灯、地图和急救包`,
  },
  {
    folder: '',
    name: 'README',
    text: `# 旅行手记

「行程计划」里放出发前的路线和清单。「沿途随笔」用来收集旅途中的片段，照片和装备笔记放在「参考资料」里。`,
  },
]

const design = [
  {
    folder: '产品文档',
    name: '产品设计思考',
    text: `# 产品设计思考

## 先让写作发生

打开一份笔记，光标就该落在可以继续写字的地方。把不常用的选项折叠起来，给思路留出空间。

- [x] 梳理核心场景
- [ ] 试用项目文件树
- [ ] 观察第一次使用时的操作`,
  },
  {
    folder: '迭代计划',
    name: '本周计划',
    text: `# 本周计划

## 待办

- [x] 整理访谈记录
- [ ] 完成编辑器的交互稿
- [ ] 邀请朋友试用

## 周五回顾

这一周，哪个决定最有帮助？`,
  },
  {
    folder: '',
    name: 'README',
    text: `# 纸屿设计

这份项目收录编辑器的设计草稿和迭代计划。

## 当前目标

- [x] 在正文中直接编辑 Markdown
- [x] 按项目管理写作资料
- [ ] 邀请写作者体验原型`,
  },
]

const personal = [
  { folder: '', name: 'Markdown 排版示例', text: typography },
  { folder: '', name: '代码块示例', text: codeBlocks },
  { folder: '', name: '行内代码与引用', text: inlineQuote },
  { folder: '', name: '标题与引用', text: headingQuote },
  { folder: '', name: '列表与图文', text: richNote, cover: true },
  {
    folder: '',
    name: '标题与快捷命令',
    text: `# 山野徒步手记

# 北岸行程
## 沿湖出发
### 穿过松林
#### 林间岔路
##### 分段记录

`,
  },
  {
    folder: '读书笔记',
    name: '瓦尔登湖',
    text: `# 瓦尔登湖

在湖边生活的细节里，读到的是一个人如何决定把时间用在哪里。

## 想试一试

每天留半小时散步，不带手机，只观察身边的变化。`,
  },
  {
    folder: '生活随笔',
    name: '窗台上的薄荷',
    text: `# 窗台上的薄荷

剪下几枝薄荷，插进玻璃杯。第三天长了白色的细根，今天可以搬进花盆了。`,
  },
  {
    folder: '',
    name: '灵感收集箱',
    text: `# 灵感收集箱

- 以一段声音为开头，写一座城市。
- 给十年后的自己列一张书单。
- 拍一组雨后街道的照片。`,
  },
  {
    folder: '',
    name: 'Markdown 速查',
    text: `# Markdown 速查

单击一行就能编辑它的 Markdown 标记。移开光标后，这些标记会自动收起。

## 快捷命令

默认用 / 选择 Markdown 语法。试试 /2 设置二级标题，或输入 /biaoge、/bg 插入表格。选中文字后按 @ 可以让 AI 润色或总结。在「设置 → 快捷命令」中可以更换触发符和自定义简写。

## 文本

可以试试 **加粗**、*斜体*、~~删除线~~ 和 \`行内代码\`。

> 输入大于号和空格就能开始引用。

## 清单

- [x] 点击方框切换状态
- [ ] 选择一段文字，按 / 选择加粗，或按 ⌘ B

## 代码

\`\`\`js
const greeting = '你好，纸屿'
\`\`\``,
  },
]

export const samples = [
  { name: '旅行手记', icon: 'mountain', notes: travel, expanded: ['行程计划', '沿途随笔'] },
  { name: '纸屿设计', icon: 'design', notes: design, expanded: ['产品文档'] },
  { name: '个人笔记', icon: 'book', notes: personal, expanded: ['读书笔记'] },
]
