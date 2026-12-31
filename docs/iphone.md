# 纸屿 iPhone 个人开发版

这一版让一部 iPhone 试读 Mac 上主动分享的一篇 Markdown 文稿。iPhone 端使用 SwiftUI，支持 iOS 17 及以上版本。手机可以调字号、记录本机阅读位置和离线阅读。它没有写作目录、原稿编辑和 Agent 入口。

## 安装到自己的 iPhone

1. 在 Mac 上安装完整的 Xcode，打开 [PaperIsle.xcodeproj](../ios/PaperIsle.xcodeproj)。工程已生成，运行时无需安装 XcodeGen。
2. 在 Xcode 的 Settings → Apple Accounts 中登录自己的 Apple 账户。选中 PaperIsle 应用目标，在 Signing & Capabilities 中保持自动签名，Team 选自己的 Personal Team。如果标识符已被占用，把 Bundle Identifier 换成自己唯一的值，后续保持不变。
3. 连接并信任这部 Mac。按系统提示在 iPhone 的「设置 → 隐私与安全性」中开启开发者模式。选择这部 iPhone 作为运行目标，按 ⌘R 安装。如果手机提示开发者未受信任，按系统提示在「设置 → 通用 → VPN 与设备管理」中信任自己的开发者身份。
4. [Apple 的 Personal Team 说明](https://developer.apple.com/help/account/basics/about-your-developer-account)规定免费签名的描述文件从签发起有效 7 天。到期后保持原 Team 和 Bundle Identifier，在 Xcode 再次运行以重新签名并覆盖安装。无需付费加入开发者计划或提交 App Store。选择 iPhone 模拟器调试时无需登录 Apple 账户。

## 从 Mac 分享到手机

使用这个分支的桌面版。按[本地开发步骤](development.md#本地开发)安装依赖，首次安装隧道工具后启动纸屿。

```sh
brew install cloudflared
npm start
```

1. 在 Mac 按 ⌘, 打开设置，选择「连接 iPhone → 生成连接码」。纸屿会启动临时隧道并检查公网地址，可能需要一两分钟。连接码显示后有效 5 分钟，连续输错 5 次会作废。
2. 打开 iPhone 上的纸屿，点「扫码连接」扫描 Mac 上的二维码。没有相机权限也可以粘贴或输入整条连接码。点号前是临时隧道名，后面是 6 位数字，两部分都需要。
3. 看到两端相同的 4 位核对码后，在 Mac 点「确认配对」。如果没有发起请求或数字不一致，点「拒绝」。
4. 在 Mac 打开 Markdown 文稿，在「设置 → 连接 iPhone」点「分享当前文稿」。只发送当前文件名和文本快照，**包含未保存的修改**。上限为 1 MiB，不上传本地图片、其他文件或聊天记录。文本里的链接和路径会保留。再次分享会替换上一份，编辑原稿不会自动推送。
5. 手机在前台会自动检查更新，也能点右上角的连接状态刷新。点文稿开始阅读。阅读器提供基础标题、引用和行内格式，复杂表格、代码块等仍可能显示 Markdown 标记。

## 连接与隐私

- 纸屿和 [Cloudflare Quick Tunnels](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/) 均无需注册。临时地址每次启动都会变化。Mac 只监听本机回环地址，隧道仅转发配对、读取副本和断开请求。传输使用 HTTPS，Cloudflare 可以处理转发的明文内容。此开发版没有额外的端到端加密，请勿分享敏感材料。
- Mac 只在进程内保存当前授权和副本，需保持唤醒、联网并运行纸屿。iPhone 将本次连接凭据保存在钥匙串，副本保存在应用本地。手机重开后会尝试重连。退出 Mac 应用、撤销配对或隧道终止后，要用新的连接码重新配对。
- 「停止分享」会移除 Mac 的分享副本，手机下次连通后移除缓存。「撤销配对」立即停止后续访问，无法远程擦除已经下载的副本。在手机右上角点「断开连接」可移除本机凭据和副本。若手机当时离线，在 Mac 端也点一次「撤销配对」再生成新码。

## 开发验证

从仓库根目录运行。若系统默认使用 Command Line Tools，可只为当前终端指定 Xcode。使用一台未配对的测试模拟器，以免影响自己的配对记录。

```sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
xcrun simctl list devices available
export PAPER_ISLE_SIMULATOR='替换为 iPhone 模拟器的 UDID'
xcodebuild -project ios/PaperIsle.xcodeproj -scheme PaperIsle \
  -destination "platform=iOS Simulator,id=$PAPER_ISLE_SIMULATOR" \
  -derivedDataPath ios/build -parallel-testing-enabled NO test
node scripts/build.mjs --desktop && node scripts/phone.mjs
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --lib phone::
```

以下测试按需启动真实临时隧道，只使用测试文本。第二条复用上方生成的模拟器测试包，自动确认测试设备，在手机上打开文稿、重启并清除测试配对。普通测试不会开启公网隧道。

```sh
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --lib quick_tunnel_round_trip -- --ignored
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --lib iphone_simulator_round_trip -- --ignored
```

如果增删 Swift 文件或目标，请同步维护 [project.yml](../ios/project.yml)，在 ios 目录用 XcodeGen 生成工程并检查差异。不要提交个人 Team 或签名材料。

iPhone 图标从纸屿的 [SVG 标志](../src-tauri/icons/paper-isle.svg) 导出。更换标志后，在仓库根目录运行 `node scripts/iphone-icon.mjs` 并提交生成的 PNG。导出脚本使用 Playwright 的 Chromium，去掉 Mac 图标的边距和阴影。iOS 使用铺满方形的不透明底色，圆角由系统绘制。
