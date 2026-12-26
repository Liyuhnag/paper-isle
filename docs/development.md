# 纸屿开发与发布

[返回首页](../README.md) · [使用指南](guide.md) · [CI and Release](https://github.com/Liyuhnag/paper-isle/actions/workflows/release.yml)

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

## 发布 macOS 版本

日常开发使用功能分支，向 `main` 提交 PR。PR 会运行编辑器回归测试、Rust 测试、WebKit 桌面测试和 macOS 打包验证。合并后，流水线会重新验证实际进入主分支的提交，通过后自动发布到 [GitHub Releases](https://github.com/Liyuhnag/paper-isle/releases)。

| 触发方式 | 版本变化示例 |
| --- | --- |
| 合并 PR 或直接推送到 `main` | `v0.1.0 → v0.1.1` |
| 手动选择 `minor` | `v0.1.1 → v0.2.0` |
| 手动选择 `major` | `v0.2.0 → v1.0.0` |

手动发布时打开 [CI and Release](https://github.com/Liyuhnag/paper-isle/actions/workflows/release.yml)，点 **Run workflow**，选择 `main` 和升级类型。每次手动运行都会基于当前主分支单独发布一个版本。需要重试失败的任务时，使用原任务的 **Re-run failed jobs**。

正式版本以 `vX.Y.Z` 标签为准。首次发布以项目版本 `0.1.0` 为起点。流水线在构建目录同步 npm、Cargo 和 Tauri 版本，主分支的开发版本保持不变。测试和打包全部通过后，流水线给对应提交打标签、上传 Apple Silicon ZIP 和 SHA-256 校验文件，再公开 Release。

## 校验安装包

把 ZIP 和同名的 `.sha256` 文件下载到同一目录，在该目录运行以下命令。请把示例中的版本号替换为实际下载的版本号。

```sh
shasum -a 256 -c Paper-Isle-v0.1.1-macOS-arm64.zip.sha256
```

## 第三方许可

内置字体、配色与图标的许可见 [霞鹜文楷 OFL](https://github.com/Liyuhnag/paper-isle/blob/main/assets/fonts/OFL.txt) 和 [第三方组件说明](../assets/palette/NOTICE.md)。
