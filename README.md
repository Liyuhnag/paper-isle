<p align="center">
  <img src="src-nsh/icons/128x128.png" alt="" width="88" height="88">
</p>

<h1 align="center">纸屿 · Paper Isle</h1>

<p align="center"><strong>在 Mac 上写 Markdown，做自己文章的第一位读者。</strong></p>

<p align="center">
  <a href="https://github.com/Liyuhnag/paper-isle/releases/download/v0.3.0/Paper-Isle-v0.3.0-macOS-arm64.zip"><strong>下载 Mac 版 v0.3.0</strong></a> ·
  <a href="https://liyuhnag.github.io/paper-isle/">官网</a> ·
  <a href="docs/guide.md">使用指南</a> ·
  <a href="https://github.com/Liyuhnag/paper-isle/releases">更新日志</a>
</p>

<p align="center">Apple Silicon · macOS 14 及以上</p>

纸屿是一款为中文写作设计的 macOS 原生编辑器与阅读器。打开本地文件夹就能写，原稿仍是普通的 Markdown 文件。选中一段，按 **⌘J** 请 Codex 或 Claude Code 帮你改稿。写完按 **⇧⌘R**，把草稿排成书页，从头读一遍。

![纸屿创意模式，左侧为项目目录，中间是正在编辑的《初春的来信》，右侧是 Codex 助手](docs/images/paper-isle.png)

## 快速开始

下载 ZIP，解压后将「纸屿.app」拖入「应用程序」。安装版无需 Node.js 或 Rust。v0.3.0 使用临时签名，尚未经过 Apple 公证。[下载 SHA-256 校验文件](https://github.com/Liyuhnag/paper-isle/releases/download/v0.3.0/Paper-Isle-v0.3.0-macOS-arm64.zip.sha256) · [校验方法](docs/development.md#校验安装包)

1. **打开文稿。** 按 **⌘O** 选择已有的笔记目录或代码仓库，点开一份 Markdown 文件，或按 **⌘N** 新建文稿。
2. **用拼音排版。** 输入 `/` 唤出快捷命令，输入 `/bg` 或 `/biaoge` 就能找到表格。点底栏「即时渲染」可查看 Markdown 源码。
3. **保存原稿。** 按 **⌘S** 写回原文件。若磁盘上的文件也被修改，纸屿会阻止覆盖。此时可按 **⇧⌘S** 另存副本。

## 请 Codex 或 Claude Code 帮你改稿

在 Mac 上安装并登录相应的命令行工具，在「设置 → Agent 接入」里启用助手。选中开头两段，按 **⌘J**，让助手从读者的角度找出没讲清楚的地方。

> 第一次读这篇文章，你从哪一句开始跟不上？请引用原句，说说我漏掉了什么背景。

发送前可以预览助手将收到的内容。写作默认使用「只读建议」，授予写入权限后，助手可以直接修改项目文件。命令行工具可能调用云端模型并消耗账户额度。[了解助手权限](docs/native-desktop.md#阅读和助手)

## 把草稿放上书架

按 **⇧⌘R** 试读当前草稿，尚未保存的修改也会显示。点「返回编辑」，撤销记录仍然保留。

想留下这一稿，点文稿右上角的「… → 加入书架」。纸屿会保存一份独立的阅读副本。即使你已经写到第三稿，书架上的第二稿仍会保持原样。

点左上角「纸屿 ▾ → 阅读模式」进入「我的书架」。按 **⌘O** 导入 **EPUB、PDF、TXT 或 Markdown** 文件，或在「书城」里挑一本读。12 部内置作品都能离线阅读。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/bookstore-dark.png">
  <img src="docs/images/bookstore.png" alt="纸屿书城，展示《桃花源记》《初春的来信》等 12 部可离线阅读的作品">
</picture>

选中文字可以划线、写想法，也可以按 **⌘J** 提问。阅读问答使用独立的只读会话。进度、书签和笔记保存在本机，笔记可以单独导出为 Markdown。[查看支持的格式和导入限制](docs/native-desktop.md#书城和我的书架)

## 在 iPhone 上读初稿

[iPhone 个人开发版](docs/iphone.md) 支持 iOS 17 及以上，需要用 Xcode 自行签名安装。在 Mac 上安装 `cloudflared`，打开「设置 → 连接 iPhone」生成二维码。用手机扫码，核对两端的四位数字后，在 Mac 上确认配对并点「分享当前文稿」。

每次只分享一篇 Markdown 文稿（上限 1 MiB），包含未保存的文字。手机收到的只读副本可以离线阅读。原稿改动后需再次分享，跨设备批注同步仍在规划中。内容经 Cloudflare 临时隧道转发，请勿分享敏感文稿。

## 从源码运行

Mac 应用使用 **Rust、NSH 和 AppKit**，通过 TextKit 编辑和分页，通过 PDFKit 阅读 PDF。iPhone 客户端使用 SwiftUI。开发、测试和打包工具使用 TypeScript。

在 Apple Silicon Mac 上安装 Xcode Command Line Tools、Rust stable（1.97 及以上）和 Node.js 22（至少 22.18.0），然后运行以下命令。

```sh
git clone https://github.com/Liyuhnag/paper-isle.git
cd paper-isle
npm ci
npm start
```

运行 `npm run build` 生成 `release/纸屿.app`。只开发 Mac 应用也可以[直接用 Cargo 启动](docs/development.md#本地开发)。

[运行测试](docs/development.md#运行测试) · [第三方许可](docs/development.md#第三方许可) · [反馈问题](https://github.com/Liyuhnag/paper-isle/issues/new)
