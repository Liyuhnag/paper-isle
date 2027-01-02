# 纸屿开发与发布

[返回首页](../README.md) · [使用指南](guide.md) · [CI 检查](../.github/workflows/ci.yml) · [CD 发布](../.github/workflows/release.yml)

## 本地开发

在 macOS 14 及以上的 Apple Silicon Mac 上安装 Node.js 22（22.18.0 或更高的 22.x 版本）、Rust stable（1.97 或更高）和 Xcode Command Line Tools。

```sh
git clone https://github.com/Liyuhnag/paper-isle.git
cd paper-isle
npm ci
npm start
```

[原生桌面版](native-desktop.md)用 Rust 编写，窗口、菜单、面板和编辑器使用 [NSH 0.12](https://nsh.dev/zh-CN/docs/rust)。[应用入口](../src-nsh/src/main.rs)注册 PDFKit 和两个 TextKit 原生组件，[工作区](../src-nsh/src/workspace.rs)直接调用文件、存储和助手模块。[即时排版组件](../src-nsh/src/prose.rs) 将 UTF-8 Markdown 范围映射到 TextKit 的 UTF-16 编辑缓冲区，由 [AppKit 文本视图](../src-nsh/mac/Editor.m) 处理文字输入和选区。NSH Editor 负责结构化文件和长文档，TextView 用于并排预览和回复。[分页阅读](../src-nsh/src/book.rs)使用 NSH 的文档解析结果，[书页组件](../src-nsh/mac/Book.m) 用相连的 TextKit 文本容器按实际字形分页。桌面构建无需生成 HTML，不使用 WebView、Node.js 服务或 JavaScript 运行时。

只开发原生应用时，可以用 Cargo 直接启动。字体、图标、内置作品和原生组件都在 [src-nsh](../src-nsh) 中，无需安装 npm 依赖。

```sh
MACOSX_DEPLOYMENT_TARGET=14.0 cargo run --locked --release --manifest-path src-nsh/Cargo.toml
```

| 命令 | 用途 |
| --- | --- |
| `npm start` | 启动 NSH 原生应用，直接读写选中的本地项目 |
| `npm run build` 或 `npm run desktop:build` | 构建并签名，输出 `release/纸屿.app` |
| `npm run desktop:package` | 构建应用并在同一目录生成 ZIP 安装包 |
| `npm run desktop:icons` | 更新应用内嵌的 SVG 图标 |
| `npm test` | 依次运行工具检查、Rust 测试和原生窗口测试 |

官网代码在独立的 [site](../site) 目录中，构建和测试步骤见[官网说明](website.md)。

## TypeScript 工具

使用 nvm 时，在仓库根目录执行 `nvm install` 和 `nvm use` 可切换到 [.nvmrc](../.nvmrc) 指定的版本。Node 直接执行 `.ts`，相对导入需包含扩展名。类型导入使用 `import type`，类型语法需能被直接擦除。[tsconfig.json](../tsconfig.json) 启用严格检查，覆盖 [工具脚本](../scripts) 和 [原生测试用的模拟 CLI](../src-nsh/examples/claude-smoke.ts)。

[图标脚本](../scripts/native-icons.ts) 从固定版本的 Lucide 静态资源和 [自定义 SVG](../src-nsh/icons) 生成 [art.json](../src-nsh/art.json)。修改图标或升级 Lucide 后，运行 `npm run desktop:icons` 并提交生成结果。Rust 编译时会嵌入这些图标。打包和发布脚本只用 Node 内置模块及系统命令。

iPhone 原生应用的免费签名、Cloudflare 配对、文稿分享和模拟器测试见 [iPhone 个人开发版](iphone.md)。

## 分支与提交

从最新的 `origin/main` 创建任务分支，每个分支只处理一个可独立合并的任务。分支名采用 `类型/简短描述`，描述用小写英文、数字和连字符。类型可选 `feat`、`fix`、`refactor`、`perf`、`test`、`docs`、`ci`、`chore`。

```sh
git fetch origin
git switch --no-track -c fix/table-width origin/main
```

只暂存本次改动，提交标题采用 `类型: 简短说明`，例如 `fix: preserve table widths`。推送任务分支后向 `main` 提交 PR，说明改动和验证结果。等待编辑器和 macOS 两项检查通过后再合并。

### 本地提交检查

在仓库根目录执行 `npm ci` 时，`prepare` 会为当前仓库启用 [pre-commit](../.githooks/pre-commit)。已安装依赖时可以用 `npm run prepare` 重新启用。安装脚本会保留已有的自定义钩子。如已自行管理 Git 钩子，请在现有的 pre-commit 中调用 `npm run check:staged`。

| 命令 | 检查范围 |
| --- | --- |
| `npm run check:staged` | 与提交时相同，校验分支名、暂存区空白错误、被强制加入的忽略文件及暂存代码 |
| `npm run check` | 对当前工作区执行全量检查，在 PR 中同时校验来源分支名 |
| `npm run test:hooks` | 在临时仓库验证安装、提交拦截和部分暂存行为 |

本地钩子阻止直接提交到 `main`。检查从 Git 暂存区读取文件，不自动改写或重新暂存。TypeScript 脚本用 Oxlint 检查，代码和配置文件用 Prettier 校验格式，另有 JSON 解析、Shell 语法和 Rust 格式检查。遇到格式错误时，使用 `npx prettier --write <文件>` 或 `cargo fmt --manifest-path src-nsh/Cargo.toml`，检查差异后再用 `git add -p` 选择要提交的内容。

本地 Agent 指引、环境变量文件、签名材料和构建产物由 [忽略规则](../.gitignore) 排除。只提交使用占位值的环境配置示例。文件名检查无法识别写进普通源码的密钥。

## 运行测试

在根目录执行 `npm ci` 后，在 Mac 上运行 `npm test`。也可分别验证各部分。

```sh
# 严格类型检查、图标一致性、版本计算和发布模拟
npm run test:tools

# Rust 单元测试和原生窗口测试
npm run desktop:test
npm run desktop:smoke
```

单独运行 `npm run typecheck` 可以只检查 TypeScript。发布测试使用临时 Git 仓库和模拟的 GitHub 接口，不会创建真实的 GitHub Release。

### 验证原生桌面

`npm run desktop:test` 检查 Markdown 位置、换行符、草稿冲突、项目路径和重命名、PDF 只读限制、图片存储和助手协议。

`npm run desktop:smoke` 启动独立的 NSH 隐藏窗口。测试使用临时应用目录和项目，检查原生窗口中的 iPhone 配对与撤销、文稿分享、窗口视图树、原生菜单与按键、文稿保存、撤销、图片插入、目录监听、重命名和冲突。通过 NSH 的组件引用验证 Markdown 预览、阅读标记、PDFKit 翻页与书签。[临时 CLI](../src-nsh/examples/claude-smoke.ts) 仅在测试时由 Node 启动，验证流式回答、继续对话、取消、授权和文件刷新，不使用云端凭据。测试入口和模拟交互只随 Cargo 的 `smoke` 功能编译。

原生窗口测试还会点击设置目录、修改触发符和简写、输入自定义提示词、开关拼音检索和助手、切换布局，并核对实际写入的图片路径。测试构建使用内存中的存储配置，避免访问日常使用的钥匙串。

只验证高亮、脚注和提示块时运行 `PAPER_ISLE_WRITING_ONLY=1 npm run desktop:smoke`。测试在临时文稿中操作选区和斜杠命令，检查脚注插入、撤销、弹窗、删除角标、提示块转换以及保存后源码和换行符的一致性。即时编辑、并排预览和分页阅读均有明暗两套截图。

运行 `PAPER_ISLE_APPEARANCE_ONLY=1 npm run desktop:smoke` 可一并检查字体和主题菜单。测试覆盖明暗模式、窄窗口、鼠标选择、方向键和回车切换、Esc 关闭，以及不同字号下提示块的文字对齐。

只验证书页时运行 `PAPER_ISLE_BOOK_ONLY=1 npm run desktop:smoke`。测试以临时文稿检查双栏和单栏重排、原生选区、翻页边界、划线定位、书签和返回创意模式。设置 `PAPER_ISLE_SMOKE_CAPTURES` 为已有目录的绝对路径即可保存各步骤的原生截图。

运行 `PAPER_ISLE_NOTES_ONLY=1 npm run desktop:smoke` 可在 Markdown 和 PDF 里检查三种摘录样式。测试还会更换标记、添加和修改想法、筛选并删除书签、定位原文，核对本机笔记和原稿。

运行 `PAPER_ISLE_SHELF_ONLY=1 npm run desktop:smoke` 可验证左上角模式菜单、无项目进入书城、检索和收藏、四种格式的批量导入、书签和续读、草稿加入书架及切回后的撤销。测试在临时目录直接向导入处理程序提供路径，无需操作系统文件选择器。

如需检查界面，可把原生测试窗口截图写入独立目录。截图只包含测试应用的窗口。

```sh
mkdir -p dist/native
PAPER_ISLE_SMOKE_CAPTURES="$PWD/dist/native" npm run desktop:smoke
```

### 可选的本机 Agent 联调

以下可选命令会启动真实 CLI。第一条只读取模型列表。第二、三条每次各向两个助手发送一次请求，会消耗额度。第三条在各自独立的临时项目中创建测试文稿并读回校验。

```sh
cargo test --release --manifest-path src-nsh/Cargo.toml installed_cli_catalogs -- --ignored --nocapture
cargo test --release --manifest-path src-nsh/Cargo.toml local_cli_round_trip -- --ignored --nocapture
cargo test --release --manifest-path src-nsh/Cargo.toml local_cli_write_file -- --ignored --nocapture
```

桌面端通过标准输入输出使用 [Codex App Server](https://developers.openai.com/codex/app-server/) 和 [Claude Code 的流式 JSON 接口](https://code.claude.com/docs/en/headless)。本机联调使用 Codex CLI 0.180.0 和 Claude Code 2.1.352。其他版本需要支持相应的模型查询、权限和事件格式。单次提示词上限 512 KiB，请求超时为 5 分钟，最多同时运行 4 个请求。

## 发布 macOS 版本

日常开发使用功能分支，向 `main` 提交 PR。PR 只运行 CI 检查，包括 TypeScript 工具、Rust 测试和 NSH 原生窗口测试。测试使用关闭优化的 Cargo `ci` 配置。CD 会在主分支复用同一套检查，确认需要发布后再用 `release` 配置构建并校验安装包，发布到 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases)。

| 触发方式 | 版本变化示例 |
| --- | --- |
| 合并 PR 或直接推送到 `main` | `v0.1.0 → v0.1.1` |
| 手动选择 `minor` | `v0.1.1 → v0.2.0` |
| 手动选择 `major` | `v0.2.0 → v1.0.0` |

要让合并后的检查照常运行、仅手动发布次版本或大版本，可在合并提交标题末尾添加 `[manual release]`，本次合并就不会自动发布修订版。将审核后的发布说明保存为 `docs/releases/vX.Y.Z.md`，首行使用 `# 纸屿 vX.Y.Z · 版本主题`，空一行后写正文。发布时会使用这份标题和正文。没有对应文件时沿用自动生成的说明。

手动发布时打开 [CI 检查](../.github/workflows/ci.yml) · [CD 发布](../.github/workflows/release.yml)，点 **Run workflow**，选择 `main` 和升级类型。每次手动运行都会基于当前主分支单独发布一个版本。需要重试失败的任务时，使用原任务的 **Re-run failed jobs**。

正式版本以 `vX.Y.Z` 标签为准。首次发布以项目版本 `0.1.0` 为起点。流水线在构建目录同步 npm 和 Cargo 版本，打包脚本将同一版本写入 Info.plist，主分支的开发版本保持不变。测试和打包全部通过后，流水线给对应提交打标签、上传 Apple Silicon ZIP 和 SHA-256 校验文件，再公开 Release。

### macOS 构建机排队超时

默认使用 Apple Silicon 构建机。如果 GitHub 提示无法分配 ARM64 构建机且任务没有执行任何步骤，可将仓库 Actions 变量 `PAPER_ISLE_MACOS_INTEL` 设为 `true`，让后续任务改用 `macos-26-intel`。删除该变量即可恢复默认。已经发布的版本不受影响。

备用模式在 Intel Mac 上运行 Rust 和 NSH 原生测试，再为 `aarch64-apple-darwin` 交叉编译。两种模式都会解压 ZIP，校验应用签名和 ARM64 架构，发布时还会核对版本号。Intel 构建机无法运行 ARM64 应用，使用备用模式时可在 Apple Silicon Mac 上运行 `npm run desktop:test` 和 `npm run desktop:smoke` 补充验证。

## 校验安装包

把 ZIP 和同名的 `.sha256` 文件下载到同一目录，在该目录运行以下命令。请把示例中的版本号替换为实际下载的版本号。

```sh
shasum -a 256 -c Paper-Isle-v0.1.1-macOS-arm64.zip.sha256
```

## 第三方许可

打包脚本会将 [霞鹜文楷 OFL](../src-nsh/fonts/OFL.txt)、[Lucide 图标许可](../src-nsh/Lucide-LICENSE.txt)、[拼音库许可](../src-nsh/Pinyin-LICENSE.txt) 和 [书籍导入组件许可](../src-nsh/Books-LICENSES.txt) 复制到应用的 `Contents/Resources/` 中。
