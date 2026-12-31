# 纸屿 · Paper Isle

**读有所思，写有所成。**

纸屿是一款融合沉浸式阅读、Markdown 写作与 AI 协作的个人读写工具。你可以安静地读完一本书，也可以成为自己文章的第一位读者。

**[下载 Mac 版](https://github.com/Liyuhnag/paper-isle/releases/latest)** · [快速开始](#快速开始) · [使用指南](docs/guide.md) · [版本记录](https://github.com/Liyuhnag/paper-isle/releases) · [反馈问题](https://github.com/Liyuhnag/paper-isle/issues)

当前源码是基于 **Rust、NSH 和 AppKit** 的 macOS 原生应用。编辑和分页阅读使用 TextKit，PDF 使用 PDFKit。TypeScript 用于开发、测试、打包和发布工具。

![纸屿原生应用的项目栏、Markdown 即时排版和本机助手](docs/images/paper-isle.png)

## 快速开始

**从源码运行原生版**需要 macOS 14 及以上的 Apple Silicon Mac。按[本地开发指南](docs/development.md#本地开发)准备环境，在仓库根目录运行 `npm start`。使用 `npm run build` 生成 `release/纸屿.app`。

**安装已发布版本**可从 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases) 下载 ZIP，解压后把「纸屿.app」拖入「应用程序」。安装版无需 Node.js 或 Rust。[v0.2.0](docs/releases/v0.2.0.md) 支持 macOS 13 及以上版本，尚未包含书架和阅读模式。该版本采用临时签名，未经过 Apple 公证。

## 在 Mac 上写作

- 按 **⌘O** 打开本地文件夹，按 **⌘N** 新建 Markdown 文稿。正文手动保存，按 **⌘S** 写回原文件。若磁盘上的内容已变化，可以按 **⇧⌘S** 另存副本。
- 输入 `/`，按名称、拼音或简写插入标题、列表、表格和代码块。点击底栏的「即时渲染」查看源码，按 **⇧⌘P** 并排预览。
- 按 **⌘,** 管理主题、字体、快捷命令和图片目录。粘贴的图片默认保存在项目的 `images/` 中，也可以[配置对象存储](docs/native-desktop.md#快捷命令和工作区)。
- 选中一段文字，按 **⌘J** 向本机 Codex 或 Claude Code 提问。助手默认只读，发送前可预览引用内容。CLI 可能调用云端服务并消耗账户额度。详见[助手权限](docs/native-desktop.md#阅读和助手)。

## 阅读模式

点左上角「纸屿 ▾ → 阅读模式」进入[书城和我的书架](docs/native-desktop.md#书城和我的书架)。可以阅读内置作品，也可以导入 EPUB、TXT、PDF 和 Markdown。阅读位置、书签、划线和想法保存在本机，笔记可导出为 Markdown。

写作时按 **⇧⌘R** 可以试读当前草稿，包括未保存的修改。「加入书架」会保存一份阅读副本，继续修改原稿不会改变这份副本。

## 连接 iPhone

用 [iPhone 个人开发版](docs/iphone.md) 扫描「设置 → 连接 iPhone」里的二维码，在 Mac 上核对并确认。点击「分享当前文稿」发送一份 Markdown 副本，手机可离线阅读。配对使用 Cloudflare 临时隧道，需安装 `cloudflared`。iPhone 端目前需自行签名安装。

## 跨设备读写计划

Mac 已提供写作和阅读两种模式。以下是跨设备阅读、批注和 AI 问答的目标体验。

**读完一本书。** 在 Mac 或 iPhone 上导入 EPUB、TXT，换设备后从上次读到的段落继续。手机上已下载的书可以离线阅读、划线和写想法。连回 Mac 后，批注自动同步，你也可以向 Mac 上的 Agent 提问。

**把自己的文章放上书架。** 在 Mac 上和 Agent 讨论大纲，逐节写完初稿，点「加入书架」。在 iPhone 上像读书一样翻阅，读到一处没讲清楚的地方，写下「这里缺一个例子」。回到 Mac，只把你勾选的批注和对应原句交给 Agent，逐处审阅修改建议。

**保存原稿和更新书架是两个动作。** 按 `⌘ S` 保存第三稿时，两端书架仍保留第二稿。等你点「更新到书架」，两端才换到新版。

## 文档与反馈

[使用指南](docs/guide.md) · [本地开发](docs/development.md#本地开发) · [运行测试](docs/development.md#运行测试) · [发布说明](docs/development.md#发布-macos-版本) · [第三方许可](docs/development.md#第三方许可)

欢迎通过 [GitHub Issues](https://github.com/Liyuhnag/paper-isle/issues/new) 提交问题或功能建议。报告编辑或排版问题时，请附上纸屿版本、macOS 版本和能复现问题的最小 Markdown 示例。
