# Release 编译 warning 清理

## 定位

清理 `cargo build --release -p tn-app` 中 `tn-ui` 产生的两个 `dead_code` warning,保持 release 构建输出干净。

## 背景

用户提供的 release 构建已经成功,但 `LocalDirPicker::open_selected` 与 `PetLottie::render_rgba` 在普通库目标中未被调用,因此触发 `dead_code` warning。两者实际只服务单元测试/验证路径,运行时已使用更明确的导航方法和 `render_rgba_into` 热路径。

## 具体内容

- 将 `LocalDirPicker::open_selected` 限定为 `#[cfg(test)]`,保留对应单元测试入口。
- 将 `PetLottie::render_rgba` 限定为 `#[cfg(test)]`,保留测试中一次性渲染基线,运行时继续使用 `render_rgba_into` 复用 scratch。

## 验证 / 状态

- 已完成。
- 初始复现:用户提供的 `cargo build --release -p tn-app` 成功,但输出 `LocalDirPicker::open_selected` 与 `PetLottie::render_rgba` 两个 `dead_code` warning。
- 定向测试: `cargo test -p tn-ui local_dir_picker --lib` 14 通过。
- 定向测试: `cargo test -p tn-ui pet_lottie --lib` 5 通过。
- Release 验证: `cargo build --release -p tn-app` 通过,无 warning。

## 反向链接

- [TODO.md](../../TODO.md)
