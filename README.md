<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="纸屿">
</p>

# 纸屿 · Paper Isle

面向 macOS 的本地 Markdown 编辑器。打开一个文件夹就能开始写作，标题、表格、代码块和引用会在编辑时即时排版。笔记以普通文件保存在原目录里。

[下载最新版](https://github.com/Liyuhnag/paper-isle/releases/latest) · [使用指南](docs/guide.md) · [快捷命令](docs/guide.md#快捷命令) · [图片存储](docs/guide.md#图片存储) · [示例主题](themes/mountain.json)

## 快速开始

已在 Apple Silicon Mac 上验证。构建目标为 macOS 13 及以上。开发环境需要 Node.js 22、Rust stable 和 Xcode Command Line Tools。

```sh
git clone https://github.com/Liyuhnag/paper-isle.git
cd paper-isle
npm ci
npm start
```

执行 `npm run desktop:package` 会在 `release/` 生成「纸屿.app」和 ZIP 压缩包。应用使用系统 WebKit，运行时无需安装 Node.js。当前构建使用本机临时签名，尚未进行 Apple 公证。

只想体验示例时，运行 `npm run build`，再打开生成的 `index.html`。HTML 预览中的操作只影响页面副本，桌面版会直接操作磁盘文件。

## 写作与文件

| 操作 | 用法 |
| --- | --- |
| 打开项目 | `⌘ O` 选择文件夹，也可以从最近打开的项目继续 |
| 新建与保存 | `⌘ N` 新建 Markdown，`⌘ S` 保存，`⇧ ⌘ S` 另存副本 |
| 搜索 | `⌘ K` 搜索当前项目里的文件名、路径和正文 |
| 插入语法 | 输入 `/`，支持拼音检索和自定义简写，例如 `/2` |
| 编辑表格 | 直接输入内容，右击增删行列，拖动分隔线调整列宽 |
| 图片 | 粘贴后默认保存到项目下的 `images/`，可按项目配置对象存储 |
| 个性化 | `⌘ ,` 打开设置，调整配色、导入主题和本地字体 |

桌面版采用手动保存。检测到文件被外部程序修改时，编辑器会提示另存副本。项目树中的新建、移动和重命名立即生效，删除的笔记会先移入项目下的 `.paper-isle-trash/`。已有的 YAML、XML 文件也可直接编辑。

**当前边界**　`@` 支持自定义快捷方式和提示词，Agent 面板仍为交互演示。对象存储已覆盖六种服务的本地请求测试，尚未使用真实存储桶完成联调。

## 开发与发布

日常开发使用功能分支，向 `main` 提交 PR。PR 运行编辑器回归测试、Rust 测试、WebKit 桌面测试和 macOS 打包验证。合并后会重新验证实际进入主分支的提交，通过后自动发布到 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases)。

| 触发方式 | 版本变化示例 |
| --- | --- |
| 合并 PR 或直接推送到 `main` | `v0.1.0 → v0.1.1` |
| 手动选择 `minor` | `v0.1.1 → v0.2.0` |
| 手动选择 `major` | `v0.2.0 → v1.0.0` |

手动发布时打开 [CI and Release](https://github.com/Liyuhnag/paper-isle/actions/workflows/release.yml)，点 **Run workflow**，选 `main` 和升级类型。每次手动运行都会基于当前主分支单独发布一个版本。需要重试失败的任务时，使用原任务的 **Re-run failed jobs**。

正式版本以 `vX.Y.Z` 标签为准。首次发布以项目版本 `0.1.0` 为起点。流水线在构建目录同步 npm、Cargo 和 Tauri 版本，主分支的开发版本保持不变。测试和打包全部通过后，流水线给对应提交打标签、上传 Apple Silicon ZIP 和 SHA-256 校验文件，再公开 Release。

把 ZIP 和同名的 `.sha256` 文件下载到同一目录后，可以用 `shasum -a 256 -c Paper-Isle-v0.1.1-macOS-arm64.zip.sha256` 检查文件，替换为实际下载的版本号。

## 开发与验证

桌面端使用 Rust 和 Tauri 2，编辑区使用 React 和 CodeMirror 6。原生命令集中在 [src-tauri/src](src-tauri/src)，前端通过 [src/desktop.js](src/desktop.js) 调用。独立的 [desktop](desktop) 目录用于测试旧版接口，应用不会启动 Node.js 服务。

在项目根目录完成 `npm ci` 后运行以下命令。

```sh
# Rust 文件操作与存储测试
npm run desktop:test

# 在 macOS 测试窗口验证编辑、保存、图片粘贴和重新打开项目
npm run desktop:smoke

# 前端与存储参考实现的回归测试
npm --prefix desktop ci
npx playwright install chromium
npm --prefix desktop test
npm test
```

内置字体、配色与图标的许可见 [霞鹜文楷 OFL](assets/fonts/OFL.txt) 和 [第三方组件说明](assets/palette/NOTICE.md)。
