//! 终端标题栏与 Git 改动列表。
use super::TerminalView;
use crate::style::{col, cola, H0, H1, PH, PLATE_HEAD_H, R_CARD, R_CHIP, T0, T1, T2, T3};
use gpui::{
    div, prelude::*, px, rgba, AnyElement, Context, Div, FontWeight, MouseButton, Overflow,
    SharedString, WeakEntity,
};
impl TerminalView {
    fn render_shell_header(&self) -> Div {
        let shell = super::shell_name_of(&self.program);
        let cwd = self.cwd();
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .h(px(PLATE_HEAD_H))
            .px(px(12.))
            .flex_none()
            .bg(gpui::rgb(crate::style::L2)) // L2 抬升
            .border_b(px(1.))
            .border_color(rgba(H0))
            .font_family(self.font_family.clone())
            .text_size(px(crate::style::FS_MICRO))
            .text_color(gpui::rgb(T1))
            .child(
                div()
                    .font_weight(FontWeight(600.))
                    .text_color(gpui::rgb(PH))
                    .child(SharedString::from("❯")),
            );
        let head = match cwd {
            Some(c) => head.child(
                div()
                    .text_color(gpui::rgb(T1))
                    .child(SharedString::from(crate::workspace::short_cwd(&c))),
            ),
            None => head,
        };
        let mut head = head.child(div().flex_1());
        // B4/C3: SSH connection state as one chip:`已连接 root@host:port · 密钥`。
        if let Some(state) = self.ssh_conn {
            use super::SshConnState::*;
            let (color, status) = match state {
                Connecting => (self.ui_accent, "连接中"),
                Connected => (self.palette.ansi[2], "已连接"),
                Reconnecting => (self.palette.ansi[3], "重连中"),
                Disconnected => (self.palette.ansi[1], "已断开"),
            };
            let method = match self.ssh_conn_method {
                Some(tn_pty::AuthKind::PublicKey) => "KEY",
                Some(tn_pty::AuthKind::Password) => "PASSWORD",
                Some(tn_pty::AuthKind::KeyboardInteractive) => "INTERACTIVE",
                None => "…",
            };
            let target = if self.ssh_target.chars().count() > 34 {
                let mut s: String = self.ssh_target.chars().take(33).collect();
                s.push('…');
                s
            } else {
                self.ssh_target.clone()
            };
            head = head.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(R_CHIP))
                    .border_1()
                    .border_color(cola(color, 0.3))
                    .bg(cola(color, 0.10))
                    .child(div().w(px(5.)).h(px(5.)).rounded_full().bg(col(color)))
                    .child(
                        div()
                            .text_size(px(crate::style::FS_MICRO))
                            .text_color(col(color))
                            .child(SharedString::from(status)),
                    )
                    .child(
                        div()
                            .text_size(px(crate::style::FS_MICRO))
                            .text_color(gpui::rgb(T1))
                            .child(SharedString::from(target)),
                    )
                    .child(
                        div()
                            .text_size(px(crate::style::FS_MICRO))
                            .text_color(gpui::rgb(T2))
                            .child(SharedString::from(method)),
                    ),
            );
            return head;
        }
        head.child(
            // `.chip`:1px h1 · r3 · mono 10 · t1
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(R_CHIP))
                .border_1()
                .border_color(rgba(H1))
                .text_size(px(crate::style::FS_MICRO))
                .text_color(gpui::rgb(T1))
                .child(SharedString::from(shell)),
        )
    }

    /// 活动栏里的一张「文件 + 增删」行:文件名 mono + 右侧 +N/−N(ok/err)。
    fn arail_file(&self, name: &str, plus: &str, minus: Option<&str>) -> Div {
        let green = col(self.palette.ansi[2]);
        let red = col(self.palette.ansi[1]);
        let mut pm = div()
            .flex()
            .flex_row()
            .gap(px(5.))
            .flex_none()
            .text_size(px(crate::style::FS_MICRO))
            .font_weight(FontWeight(600.))
            .child(
                div()
                    .text_color(green)
                    .child(SharedString::from(plus.to_string())),
            );
        if let Some(m) = minus {
            pm = pm.child(
                div()
                    .text_color(red)
                    .child(SharedString::from(m.to_string())),
            );
        }
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .font_family(self.font_family.clone())
            .text_size(px(crate::style::FS_MICRO))
            .text_color(gpui::rgb(T0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(SharedString::from(name.to_string())),
            )
            .child(pm)
    }

    /// Git 活动栏(SHEET 02 `.rail`):宽 248 · L1 · 左 1px h0;rail-head(高 30 ·
    /// 磷光点 + 本次改动 + git diff)+ `.dcard` 改动卡(L2 + h0 + r4)。
    /// 数据 = `git diff HEAD`(pane cwd,后台有界 git 计算),**不解析终端正文**。
    /// **不伪造「运行中」实时态** → 状态行只显诚实的 git 摘要。
    /// 点卡片发 [`OpenInQuickLook`] 让 workspace 弹 Quick Look 看全 diff。
    ///
    /// ## Render-pure guarantee
    /// The render body performs **zero computation** — it only reads the pre-built
    /// `RailState` enum. All git I/O lives in `refresh_changes` on the background
    /// executor. `Loading` returns a skeleton immediately; the real cards appear
    /// when `Ready` arrives via channel delivery.
    pub(super) fn render_activity_rail(&self, cx: &mut Context<Self>) -> Div {
        let green = col(self.palette.ansi[2]);
        let red = col(self.palette.ansi[1]);
        let mono = self.font_family.clone();

        // ── rail 外壳:宽 248 · 左 1px h0 接缝 · rail-head ──
        let rail_shell = |status: Div, body: AnyElement| -> Div {
            div()
                .flex_none()
                .w(px(super::ACTIVITY_RAIL_W))
                .bg(gpui::rgb(crate::style::L1))
                .flex()
                .flex_col()
                .min_h(px(0.))
                .overflow_hidden()
                .border_l(px(1.))
                .border_color(rgba(H0))
                .child(status)
                .child(body)
        };

        // ── rail-head:高 30 · 底 1px h0 · mono 10 t2 · 磷光点 ──
        let build_status = |summary: &str, add: Option<u32>, del: Option<u32>| -> Div {
            let mut s = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .h(px(30.))
                .px(px(12.))
                .flex_none()
                .border_b(px(1.))
                .border_color(rgba(H0))
                .font_family(mono.clone())
                .text_size(px(crate::style::FS_MICRO))
                .text_color(gpui::rgb(T2))
                .child(
                    div()
                        .w(px(5.))
                        .h(px(5.))
                        .rounded_full()
                        .flex_none()
                        .bg(gpui::rgb(PH)),
                )
                .child(
                    div()
                        .flex_1()
                        .child(SharedString::from(summary.to_string())),
                );
            if let (Some(a), Some(d)) = (add, del) {
                if a > 0 || d > 0 {
                    s = s.child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(5.))
                            .flex_none()
                            .font_weight(FontWeight(600.))
                            .child(
                                div()
                                    .text_color(green)
                                    .child(SharedString::from(format!("+{a}"))),
                            )
                            .child(
                                div()
                                    .text_color(red)
                                    .child(SharedString::from(format!("−{d}"))),
                            ),
                    );
                } else {
                    s = s.child(div().text_color(gpui::rgb(T3)).child("git diff"));
                }
            } else {
                s = s.child(div().text_color(gpui::rgb(T3)).child("git diff"));
            }
            s
        };

        match &self.rail_state {
            // ── Loading: skeleton placeholders ──
            super::RailState::Loading => {
                let status = build_status("正在分析改动…", None, None);
                let skeleton = div()
                    .px(px(10.))
                    .pt(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children((0..3).map(|_| {
                        div()
                            .w_full()
                            .h(px(32.))
                            .rounded(px(R_CARD))
                            .bg(gpui::rgb(crate::style::L2))
                            .border_1()
                            .border_color(rgba(H0))
                    }));
                rail_shell(status, skeleton.into_any_element())
            }

            // ── Ready: real cards ──
            super::RailState::Ready { files, source } => {
                let total_add: u32 = files.iter().map(|f| f.add).sum();
                let total_del: u32 = files.iter().map(|f| f.del).sum();
                let summary = if files.is_empty() {
                    "工作区干净".to_string()
                } else {
                    format!("本次改动 · {}", files.len())
                };
                let has_files = !files.is_empty();
                let status = build_status(
                    &summary,
                    has_files.then_some(total_add),
                    has_files.then_some(total_del),
                );

                if !has_files {
                    return rail_shell(
                        status,
                        div()
                            .font_family(mono.clone())
                            .text_size(px(crate::style::FS_MICRO))
                            .text_color(gpui::rgb(T3))
                            .pt(px(10.))
                            .px(px(12.))
                            .child(SharedString::from("暂无 Git 改动"))
                            .into_any_element(),
                    );
                }

                let mut scrollable = div()
                    .id("arail-scrollable")
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .px(px(10.))
                    .pt(px(8.))
                    .pb(px(10.))
                    .overflow_hidden();
                scrollable.interactivity().base_style.overflow.y = Some(Overflow::Scroll);

                for f in files.iter() {
                    let plus = format!("+{}", f.add);
                    let minus = (f.del > 0).then(|| format!("−{}", f.del));

                    let target = source.target_for(&f.path);
                    // `.dcard`:L2 + 1px h0 + r4;hover = L4 + h1(SHEET 02)
                    let row = div()
                        .w_full()
                        .rounded(px(R_CARD))
                        .py(px(7.))
                        .px(px(10.))
                        .bg(gpui::rgb(crate::style::L2))
                        .border_1()
                        .border_color(rgba(H0))
                        .hover(|s| s.bg(gpui::rgb(crate::style::L4)).border_color(rgba(H1)))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |_this, _e, _w, cx| {
                                cx.emit(super::OpenInQuickLook(target.clone()));
                            }),
                        )
                        .child(self.arail_file(f.name(), &plus, minus.as_deref()));

                    scrollable = scrollable.child(row);
                }

                scrollable = scrollable.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(crate::style::FS_MICRO))
                        .text_color(gpui::rgb(T3))
                        .child(SharedString::from("点击卡片 → QuickLook · Diff")),
                );

                rail_shell(status, scrollable.into_any_element())
            }

            super::RailState::Idle => rail_shell(
                build_status("等待工作目录…", None, None),
                div().into_any_element(),
            ),
        }
    }

    pub(crate) fn git_button(weak: WeakEntity<Self>) -> Div {
        div()
            .px(px(8.))
            .py(px(2.))
            .rounded(px(R_CHIP))
            .border_1()
            .border_color(rgba(H1))
            .cursor_pointer()
            .hover(|s| s.bg(gpui::rgb(crate::style::L4)))
            .text_size(px(crate::style::FS_MICRO))
            .text_color(gpui::rgb(T1))
            .child("Git 改动")
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = weak.update(cx, |v, cx| v.toggle_rail(cx));
            })
    }

    pub(super) fn render_pane_header(&self, weak: WeakEntity<Self>) -> Option<Div> {
        (!self.ghost_chrome).then(|| self.render_shell_header().child(Self::git_button(weak)))
    }
}
