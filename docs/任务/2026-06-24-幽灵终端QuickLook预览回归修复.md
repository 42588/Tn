# 幽灵终端 QuickLook 预览回归修复

## 定位

修复幽灵终端中 Agent 右侧“本次改动”卡片点击后仍无法可靠显示 QuickLook 预览的问题。

## 背景

上一轮已给幽灵终端补了 `OpenInQuickLook` 订阅和 QuickLook 宿主,但回归测试只验证了 `QuickTerminalQuickLookState` 的索引与导航状态,没有覆盖真实打开契约。实际点击卡片时,幽灵终端仍用普通 760px 顶垂窗承载 QuickLook,并且打开 / 导航 / 关闭没有对称处理焦点和窗口尺寸,导致预览容易被窄窗裁住或焦点落回终端,表现为“点击本次改动没有快速预览”。

## 具体内容

- 给幽灵终端新增 QuickLook-aware 窗口宽度计算:普通会话保持 760px,QuickLook 打开时临时扩到可容纳 1080px 预览卡的宽度,小屏按工作区 94% 夹紧。
- 抽出 `open_rail_quick_look`,统一处理 rail 卡片打开:设置 rail index、打开 Diff、请求 QuickLook 焦点、重算窗口尺寸。
- QuickLook 内部导航到其他 rail 文件时保持焦点并重算窗口尺寸。
- QuickLook 关闭、脏关闭确认和点击 scrim 关闭时同步收回状态并重算窗口尺寸。
- 增加回归测试,防止 `shown_for` 退回固定 760px 宽而再次把预览困在幽灵会话窄窗中。

## 验证 / 状态

- 红测: `cargo test -p tn-ui quick_terminal_quick_look_expands_window_width_for_preview --lib` 初次失败于 `shown_for` 未使用 QuickLook-aware 宽度。
- 定向测试: `cargo test -p tn-ui quick_terminal --lib` 2 通过。
- 全量 UI 库测试: `cargo test -p tn-ui --lib` 240 通过。

## 反向链接

- [TODO](../../TODO.md)
