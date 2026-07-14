# 远程 SSH 命令历史采集修复设计

## 问题

远程 Bash 使用 DEBUG trap 生成 OSC 633 `CommandLine` 事件。现有 `__tn_pc` 在整个 prompt 生命周期尚未结束时将 `__tn_in_cmd` 设为 `0`,使用户 `PROMPT_COMMAND` 中的标题 `printf` 被误判为用户命令;该误判又把状态设为 `1`,屏蔽下一条真实命令。

## 方案

保留现有 DEBUG trap,把“开放下一条用户命令采集”的动作从 `__tn_pc` 移到 prompt 链末尾。初始化阶段和完整 `PROMPT_COMMAND` 执行期间维持 `__tn_in_cmd=1`;原有 prompt 命令执行完成后,由专用收尾函数设为 `0`。下一条顶层用户命令触发 DEBUG trap 后重新设为 `1`,直到下一次 prompt 完整结束。

不采用解析器按命令文本过滤,因为 `printf` 是合法用户命令;不引入完整 `bash-preexec` 框架,因为本次缺陷可在现有状态机边界内修复。

## 数据流

1. SSH 注入 Bash integration,内部初始化保持 `__tn_in_cmd=1`。
2. prompt 开始时 `__tn_pc` 发出完成、CWD 和 prompt 标记,但不开放采集。
3. 用户原有 `PROMPT_COMMAND` 执行,DEBUG trap 因状态为 `1` 忽略这些内部命令。
4. prompt 收尾函数将状态设为 `0`。
5. 下一条用户命令触发 OSC 633 `E` 与 OSC 133 `C`,历史模型收到真实命令行。

## 测试

在 `tn-shell` 测试中执行生成的 Bash 脚本,设置包含标题 `printf` 的原有 `PROMPT_COMMAND`,模拟 prompt、用户命令、下一次 prompt。通过 `ShellParser` 解析 stdout,断言只产生真实用户命令对应的 `CommandLine`。
