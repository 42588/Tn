# 远程 SSH 命令历史采集修复 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让远程 Bash 会话只采集真实用户命令,不把 `PROMPT_COMMAND` 内部 `printf` 写入命令块和宠物历史面板。

**Architecture:** 保留 `tn-shell` 现有 DEBUG trap 和 OSC 133/633 协议,只调整 Bash prompt 状态机的复位时点。测试直接执行 `Integration::bash()` 生成的脚本并用 `ShellParser` 检查事件,覆盖脚本生成、shell 执行和协议解析边界。

**Tech Stack:** Rust、Bash、`tn-shell`、OSC 133/633、Cargo test。

---

### Task 1: 添加 Bash prompt 内部命令隔离回归测试

**Files:**
- Modify: `crates/tn-shell/src/integration.rs`

- [ ] **Step 1: 写失败测试**

在 `integration::tests` 中定位可用 Bash,运行带标题 `printf` 的 `PROMPT_COMMAND`,再执行 `printf 'USER_OUTPUT\\n'`;将 stdout 交给 `ShellParser`,收集 `BlockEvent::CommandLine`。

```rust
assert_eq!(commands, vec!["printf 'USER_OUTPUT\\n'"]);
```

- [ ] **Step 2: 验证红测**

Run: `cargo test -p tn-shell bash_prompt_commands_are_not_reported_as_user_commands -- --nocapture`

Expected: FAIL,当前事件包含 prompt 内部命令且缺少真实用户命令。

### Task 2: 延后 Bash 命令采集状态复位

**Files:**
- Modify: `crates/tn-shell/src/integration.rs`

- [ ] **Step 1: 实现最小修复**

将 `__tn_in_cmd` 初始值设为 `1`;从 `__tn_pc` 删除提前复位;新增只负责 `__tn_in_cmd=0` 的 prompt 收尾函数,并把它追加到原有 `PROMPT_COMMAND` 之后。

- [ ] **Step 2: 验证绿测**

Run: `cargo test -p tn-shell bash_prompt_commands_are_not_reported_as_user_commands -- --nocapture`

Expected: PASS,只采集 `printf 'USER_OUTPUT\\n'`。

- [ ] **Step 3: 运行 crate 回归**

Run: `cargo test -p tn-shell`

Expected: 全部通过。

### Task 3: 同步任务状态并完成验证

**Files:**
- Modify: `TODO.md`
- Modify: `docs/任务/2026-07-14-远程SSH命令历史采集修复.md`

- [ ] **Step 1: 记录红绿测试与回归结果**

将实际测试数量、命令和剩余真机验证风险写入任务文档,再把 `TODO.md` 行移动到“已完成”。

- [ ] **Step 2: 检查文档与代码差异**

Run: `git diff --check -- crates/tn-shell/src/integration.rs TODO.md docs`

Expected: 无输出,退出码 0。

- [ ] **Step 3: 运行相关工作区回归**

Run: `cargo test -p tn-shell && cargo test -p tn-ui --lib`

Expected: 全部通过。

- [ ] **Step 4: 提交本次改动**

只暂存本计划列出的文件,保留用户已有的 Lottie 与 `dist` 改动。提交信息: `fix(ssh): correct remote command history capture`。
