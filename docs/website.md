# 纸屿官网

[官网](https://liyuhnag.github.io/paper-isle/) · [在线体验](https://liyuhnag.github.io/paper-isle/demo/) · [Pages 部署分支](https://github.com/Liyuhnag/paper-isle/tree/gh-pages)

官网源文件在 `site/`。GitHub Pages 从原仓库的 `gh-pages` 分支根目录发布。网站更新独立于桌面应用的版本发布。

## 构建与检查

在仓库根目录使用 Node.js 22，安装项目依赖和 Playwright Chromium。构建目标须为一个尚不存在的目录。

```sh
npm --prefix site ci
site/node_modules/.bin/playwright install chromium
bash scripts/build-site.sh dist/site
node site/tools/test.ts dist/site
```

构建脚本将官网的 TypeScript 编译成静态脚本，并在临时目录单独构建 v0.2.0 的历史演示。它不会打包工作区的本地文稿、未发布的应用代码或根目录下已有的 HTML。演示页和完整字体仅在访问 `demo/` 时加载。官网正文使用系统字体，手记和改稿示例使用霞鹜文楷的网页子集 `site/assets/story.woff2`，许可见同目录的 `OFL.txt`。改动示例文字后需同步检查字形。

页面随系统切换明暗。改稿、多文件编辑、拼音排版等演示随内容进入视口播放一次。示例不会发送模型请求或修改本地文件。开启「减少动态效果」后直接显示成稿。

首屏在 v0.2.0 的三栏截图上叠加标题和对话示例。更换截图时保持 1200 × 740 的比例和栏位，或同步调整 `.live-title` 与 `.assistant-pane` 的定位。桌面和手机分别检查改稿前后两帧，以及分享图 `site/assets/daybreak-share.jpg`。

升级 Mac 版时，核对安装包和 SHA-256 文件名，更新页面中的版本、下载链接、兼容性说明和测试断言。在线体验固定使用 v0.2.0 标签。iPhone 示意图展示规划中的阅读功能。官网依赖与桌面端隔离，构建桌面应用无需安装浏览器。

## 部署

在已提交且检查过的官网源码分支上运行以下命令。

```sh
bash scripts/publish-site.sh
```

脚本会在临时目录重新构建并测试，用单独的 Git 索引只发布静态站点和演示文件。它以现有 Pages 提交为父提交，普通推送到 `origin/gh-pages`。无内容变化时不创建部署提交。GitHub Pages 构建完成后，再对线上页面执行验证。

```sh
node site/tools/test.ts --live
```
