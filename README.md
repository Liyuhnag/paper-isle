# 纸屿 · Paper Isle

**为中文读写和 AI 编程设计的 macOS 本地 Markdown 编辑器。**

打开笔记目录或代码仓库，像编辑在线文档一样插入图片、填写表格、整理任务。纸屿直接读写原目录里的 `.md` 文件。写好的文档可以随代码一起提交到 Git，也可以交给编程助手继续处理。

**[下载最新版](https://github.com/Liyuhnag/paper-isle/releases/latest)** · [安装说明](#快速开始) · [使用指南](docs/guide.md) · [版本记录](https://github.com/Liyuhnag/paper-isle/releases) · [反馈问题](https://github.com/Liyuhnag/paper-isle/issues)

![纸屿的多项目侧栏、正文右键菜单和本机 Agent 面板](docs/images/paper-isle.png)

## v0.2.0 · 让 AI 参与文档读写

[完整更新日志](docs/releases/v0.2.0.md) · macOS 13 及以上 · Apple Silicon（arm64）

[下载 v0.2.0 安装包（ZIP）](https://github.com/Liyuhnag/paper-isle/releases/download/v0.2.0/Paper-Isle-v0.2.0-macOS-arm64.zip) · [SHA-256 校验文件](https://github.com/Liyuhnag/paper-isle/releases/download/v0.2.0/Paper-Isle-v0.2.0-macOS-arm64.zip.sha256)

### 本机 Agent

在 macOS 桌面版的「设置 → Agent 接入」中启用 **Codex** 或 **Claude Code**，选择默认助手和新对话权限。在右侧 Agent 面板切换模型、思考强度和权限模式。选中文字按 `@`，即可带着选区和位置向助手提问。

选择「自动接受编辑」，助手就能在当前项目里直接修改文件。回到默认的「只读建议」模式，可以先对照原文，采纳后再保存。助手复用本机 CLI 的登录，可能调用云端模型。详见[使用范围与配置](docs/guide.md#本机-agent)。独立 HTML 预览仍使用示例回复。

### 正文右键菜单与项目同步

- 选中文字按 `⌘ J` 询问助手，或打开[正文右键菜单](docs/guide.md#正文右键菜单)润色、翻译、检查逻辑与事实。复制精确引用时附带路径、章节和行号。
- [自动同步外部改动](docs/guide.md#重新读取项目)，保留有冲突的草稿。按 `⌘ R` 可手动重新读取当前项目。
- 拖动[三栏分隔线](docs/guide.md#调整三栏宽度)调整宽度，双击恢复默认。栏宽会在本机保存。

### 中文写作与即时排版

- 标题、引用、列表和表格随输入即时排版。可随时切换到 Markdown 源码，也可收起侧栏专注写作。
- 输入 `/`，用中文、拼音或首字母查找命令。`/2` 设置二级标题，`/bg` 插入表格，`/dmk` 插入代码块。常用内容可以存成[自定义片段](docs/guide.md#快捷命令)。
- 直接在表格中编辑单元格，右击增删行列，拖动分隔线调整列宽。代码块支持语法高亮、折叠和一键复制。
- 内置霞鹜文楷和「紫藤」「墨色」「极简」「书页」四套主题。可导入本地字体，用当前文稿[预览明暗配色](docs/guide.md#配色生成器)，为每个项目单独设置排版。

### 多项目阅读与管理

- 在一个窗口打开多个文件夹，分别保留目录展开状态和浏览记录。按 `⌘ K` 搜索当前项目的文件名、路径和正文。
- 通过大纲跳转章节，鼠标悬停在文档链接上即可预览目标段落。打开 [YAML 和 XML 文件](docs/guide.md#yaml-与-xml)时，大纲会列出键名或元素。
- 粘贴图片时，纸屿默认将原图保存到项目的 `images/` 目录，并按文档位置生成相对路径。也可按项目配置[对象存储](docs/guide.md#图片存储)。

## 快速开始

1. 从 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases/latest) 下载文件名以 `macOS-arm64.zip` 结尾的安装包。如需[校验安装包](docs/development.md#校验安装包)，同时下载对应的 `.sha256` 文件。
2. 解压 ZIP，将「纸屿.app」拖入「应用程序」文件夹。安装版无需 Node.js、Rust 或本地服务器。
3. 启动纸屿，按 `⌘ O` 选择文件夹。项目根目录有 README 时会优先打开。按 `⌘ N` 新建文档，按 `⌘ S` 保存。

> **首次启动提示**　v0.2.0 使用临时签名，尚未经过 Apple 公证。macOS 可能会提示无法验证开发者。

## 文件保存与已知限制

| 项目 | v0.2.0 说明 |
| --- | --- |
| 文档保存 | 正文手动保存。若其他工具已修改原文件，纸屿会阻止覆盖，可按 `⇧ ⌘ S` 另存副本。 |
| 文件管理 | 新建、移动和重命名立即生效。删除的笔记移入项目下的 `.paper-isle-trash/`，可撤销。移动或改名后需检查相对链接。 |
| 项目大小 | 支持 UTF-8 文本。单个文件上限为 16 MiB，每个项目打开时载入的文本合计上限为 64 MiB。图片按需读取。 |
| 对象存储 | 六种服务已通过本地模拟测试，尚未完成真实存储桶联调。上传失败时保留本地图片引用。 |

## 后续计划

- **批注评审**　从多条批注发起请求，在原文旁逐条审阅修改。
- **块级编辑**　拖动段落调整结构，选中文字后通过浮动工具栏设置格式。
- **插件扩展**　开放 `/` 命令、选区菜单和侧栏，让开发者接入排版、发布和项目管理工具。

## 文档与反馈

[使用指南](docs/guide.md) · [从源码运行](docs/development.md#本地开发) · [测试与发布](docs/development.md#运行测试) · [第三方许可](docs/development.md#第三方许可)

欢迎通过 [GitHub Issues](https://github.com/Liyuhnag/paper-isle/issues/new) 提交问题或功能建议。报告编辑或排版问题时，请附上纸屿版本、macOS 版本和能复现问题的最小 Markdown 示例。
