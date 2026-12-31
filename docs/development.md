# 纸屿开发与发布

[返回首页](../README.md) · [使用指南](guide.md) · [CI](https://github.com/Liyuhnag/paper-isle/actions/workflows/ci.yml) · [CD](https://github.com/Liyuhnag/paper-isle/actions/workflows/release.yml)

## 本地开发

在 Apple Silicon Mac 上安装 Node.js 22、Rust stable 和 Xcode Command Line Tools，然后运行以下命令。

```sh
git clone https://github.com/Liyuhnag/paper-isle.git
cd paper-isle
npm ci
npm start
```

桌面端使用 Rust 和 Tauri 2，编辑区使用 React 和 CodeMirror 6。安装后的应用使用系统 WebKit，无需 Node.js 或本地服务器。

原生命令集中在 [src-tauri/src](https://github.com/Liyuhnag/paper-isle/tree/main/src-tauri/src)，前端通过 [src/desktop.js](https://github.com/Liyuhnag/paper-isle/blob/main/src/desktop.js) 调用。独立的 [desktop](https://github.com/Liyuhnag/paper-isle/tree/main/desktop) 目录用于测试旧版接口。

| 命令 | 用途 |
| --- | --- |
| `npm start` | 启动桌面应用，直接读写选中的本地项目 |
| `npm run build` | 生成独立的 `index.html`，可离线打开[示例项目](guide.md#html-预览)，操作只影响页面副本 |
| `npm run desktop:package` | 在 `release/` 生成「纸屿.app」和对应架构的 ZIP 压缩包 |

iPhone 原生应用的免费签名、Cloudflare 配对、文稿分享和模拟器测试见 [iPhone 个人开发版](iphone.md)。

## 运行测试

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

# 版本计算和发布流程测试
node --test scripts/release.test.mjs
bash scripts/publish-release.test.sh
```

### 验证正文右键菜单

`npm test` 中的 `scripts/editor-menu.mjs` 验证选区、段落、章节、链接、图片、代码块和表格操作，使用模拟剪贴板，检查写入失败时是否保留原文。桌面端原生测试在独立剪贴板上检查文字和 PNG 读写。`npm run desktop:smoke` 在 WebKit 中验证图片菜单与键盘唤起的章节菜单。

### 验证项目刷新

`npm test` 中的 `scripts/reload-project.mjs` 使用独立的模拟项目，检查项目菜单、快捷键、后台项目、草稿保留和读取失败。`npm run desktop:test` 覆盖同内容副本、重命名、硬链接和读取限制。`npm run desktop:smoke` 在打开临时项目后从编辑器外部创建、重命名并移除目录，验证 macOS 文件监听、侧栏同步和手动刷新。

### 验证本机 Agent

`npm test` 构建桌面前端，使用模拟 IPC 检查接入设置、模型和思考档位、授权、流式回复、文稿隔离、取消与重试、磁盘刷新和草稿冲突。`npm run desktop:test` 检查模型列表、协议、权限与文件更新。`npm run desktop:smoke` 在独立的 WebKit 窗口中用临时 CLI 检查跨进程通信、继续会话、批准写入、新建和刷新文件。这些测试不调用云端模型。

以下可选命令会启动真实 CLI。第一条只读取模型列表。第二、三条每次各向两个助手发送一次请求，会消耗额度。第三条在各自独立的临时项目中创建测试文稿并读回校验。

```sh
cargo test --release --manifest-path src-tauri/Cargo.toml --lib installed_cli_catalogs -- --ignored --nocapture
cargo test --release --manifest-path src-tauri/Cargo.toml --lib local_cli_round_trip -- --ignored --nocapture
cargo test --release --manifest-path src-tauri/Cargo.toml --lib local_cli_write_file -- --ignored --nocapture
```

桌面端通过标准输入输出使用 [Codex App Server](https://developers.openai.com/codex/app-server/) 和 [Claude Code 的流式 JSON 接口](https://code.claude.com/docs/en/headless)。本机联调使用 Codex CLI 0.180.0 和 Claude Code 2.1.352。其他版本需要支持相应的模型查询、权限和事件格式。单次提示词上限 512 KiB，请求超时为 5 分钟，最多同时运行 4 个请求。

## 发布 macOS 版本

**[CI](../.github/workflows/ci.yml)** 在向 `main` 提交或更新 PR 时运行。同一个 PR 更新后会取消旧提交的检查。两个任务并行执行。

- `Editor and storage tests` 运行编辑器、存储和发布脚本测试。
- `macOS · Apple Silicon` 检查 Rust 格式、编译桌面前端，分别运行 Rust 单元测试和 WebKit 原生窗口测试。Rust 的 `ci` 配置继承 `release` 的运行行为，关闭编译优化，单独缓存 `target/ci`。PR 不生成应用包或安装 ZIP。

要在本机复现 CI 使用的 Rust 测试配置，先运行 `npm ci`，然后执行以下命令。

```sh
node scripts/build.mjs --desktop
cargo test --locked --profile ci --manifest-path src-tauri/Cargo.toml --lib
cargo run --locked --profile ci --manifest-path src-tauri/Cargo.toml --example smoke
```

**[CD](../.github/workflows/release.yml)** 在提交进入 `main` 或从 `main` 手动发版时运行。它调用同一提交中的 CI 工作流，全部检查通过后才计算版本。有新版本时，独立的 macOS 任务使用 `release` 配置打包、验证并上传产物，随后发布到 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases)。多次发布按顺序排队。

| 触发方式 | 版本变化示例 |
| --- | --- |
| 合并 PR 或直接推送到 `main` | `v0.1.0 → v0.1.1` |
| 手动选择 `minor` | `v0.1.1 → v0.2.0` |
| 手动选择 `major` | `v0.2.0 → v1.0.0` |

要让合并后的检查照常运行、仅手动发布次版本或大版本，可在合并提交标题末尾添加 `[manual release]`，本次合并将跳过打包和发布。将审核后的发布说明保存为 `docs/releases/vX.Y.Z.md`，首行使用 `# 纸屿 vX.Y.Z · 版本主题`，空一行后写正文。发布时会使用这份标题和正文。没有对应文件时沿用自动生成的说明。

手动发布时打开 [CD](https://github.com/Liyuhnag/paper-isle/actions/workflows/release.yml)，点 **Run workflow**，选择 `main` 和升级类型。每次手动运行都会基于当前主分支单独发布一个版本。需要重试失败的任务时，使用原任务的 **Re-run failed jobs**。

正式版本以 `vX.Y.Z` 标签为准。首次发布以项目版本 `0.1.0` 为起点。流水线在构建目录同步 npm、Cargo 和 Tauri 版本，主分支的开发版本保持不变。测试和打包全部通过后，流水线给对应提交打标签、上传 Apple Silicon ZIP 和 SHA-256 校验文件，再公开 Release。

### macOS 构建机排队超时

默认使用 Apple Silicon 构建机。如果 GitHub 提示无法分配 ARM64 构建机且任务没有执行任何步骤，可将仓库 Actions 变量 `PAPER_ISLE_MACOS_INTEL` 设为 `true`，让后续任务改用 `macos-26-intel`。删除该变量即可恢复默认。已经发布的版本不受影响。

备用模式在 Intel Mac 上运行 Rust 和 WebKit 测试，发布时为 `aarch64-apple-darwin` 交叉编译。两种模式的发布任务都会解压 ZIP，校验应用签名、ARM64 架构和版本号。Intel 构建机无法运行 ARM64 应用，使用备用模式时可在 Apple Silicon Mac 上运行 `npm run desktop:test` 和 `npm run desktop:smoke` 补充验证。

## 校验安装包

把 ZIP 和同名的 `.sha256` 文件下载到同一目录，在该目录运行以下命令。请把示例中的版本号替换为实际下载的版本号。

```sh
shasum -a 256 -c Paper-Isle-v0.1.1-macOS-arm64.zip.sha256
```

## 第三方许可

内置字体、配色与图标的许可见 [霞鹜文楷 OFL](https://github.com/Liyuhnag/paper-isle/blob/main/assets/fonts/OFL.txt) 和 [第三方组件说明](../assets/palette/NOTICE.md)。
