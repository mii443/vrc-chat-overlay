use std::sync::Arc;

use gpui::{
    Context, Entity, Focusable, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use tokio::runtime::Runtime;

use crate::{
    config::MAX_CHATBOX_CHARS,
    osc::OscSender,
    platform::{hide_window, show_window},
};

pub(crate) struct ChatOverlay {
    input: Entity<InputState>,
    runtime: Arc<Runtime>,
    osc: Arc<OscSender>,
    status: Option<(SharedString, bool)>,
    sending: bool,
    visible: bool,
    waiting_for_modifier_release: bool,
    _subscriptions: Vec<Subscription>,
}

impl ChatOverlay {
    pub(crate) fn new(window: &mut Window, runtime: Arc<Runtime>, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("VRChatへ送るメッセージを入力…")
                .validate(|value, _| value.chars().count() <= MAX_CHATBOX_CHARS)
        });

        let subscriptions =
            vec![
                cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                    match event {
                        InputEvent::Change => {
                            this.status = None;
                            cx.notify();
                        }
                        InputEvent::PressEnter { secondary: false } => this.submit(window, cx),
                        _ => {}
                    }
                }),
            ];

        Self {
            input,
            runtime,
            osc: Arc::new(OscSender::new()),
            status: None,
            sending: false,
            visible: false,
            waiting_for_modifier_release: false,
            _subscriptions: subscriptions,
        }
    }

    pub(crate) fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible {
            hide_window(window);
            self.visible = false;
            self.waiting_for_modifier_release = false;
        } else {
            self.show(window, cx);
        }
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = None;
        show_window(window);
        self.visible = true;
        self.waiting_for_modifier_release = shortcut_modifier_is_down();
        if !self.waiting_for_modifier_release {
            self.focus_input(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn focus_after_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visible && self.waiting_for_modifier_release {
            self.waiting_for_modifier_release = false;
            self.focus_input(window, cx);
        }
    }

    fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        self.input.focus_handle(cx).focus(window);
    }

    fn dismiss(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.status = None;
        hide_window(window);
        self.visible = false;
        self.waiting_for_modifier_release = false;
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sending {
            return;
        }

        let value = self.input.read(cx).value();
        let message = limit_message(value.as_str());
        if message.trim().is_empty() {
            self.status = Some(("メッセージを入力してください".into(), true));
            cx.notify();
            return;
        }

        self.sending = true;
        self.status = Some(("送信中…".into(), false));
        cx.notify();

        let runtime = self.runtime.clone();
        let osc = self.osc.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = runtime
                .spawn(async move { osc.send_chat(message).await })
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                this.sending = false;
                match result {
                    Ok(Ok(())) => {
                        this.input
                            .update(cx, |input, cx| input.set_value("", window, cx));
                        this.status = None;
                        hide_window(window);
                        this.visible = false;
                        this.waiting_for_modifier_release = false;
                    }
                    Ok(Err(error)) => {
                        this.status = Some((format!("送信エラー: {error:#}").into(), true));
                    }
                    Err(error) => {
                        this.status = Some((format!("送信処理エラー: {error}").into(), true));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn shortcut_modifier_is_down() -> bool {
    #[cfg(target_os = "windows")]
    {
        crate::hotkey::modifier_is_down()
    }

    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

impl Render for ChatOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let char_count = self.input.read(cx).value().chars().count();
        let status = self.status.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(rgb(0x111827))
            .on_action(cx.listener(Self::dismiss))
            .child(
                div()
                    .w_full()
                    .h(px(44.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .bg(rgb(0x1f2937))
                    .border_1()
                    .border_color(rgb(0x4b5563))
                    .child(
                        Input::new(&self.input)
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .disabled(self.sending),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .child(match status {
                        Some((message, is_error)) => div()
                            .text_color(if is_error {
                                rgb(0xfca5a5)
                            } else {
                                rgb(0x93c5fd)
                            })
                            .child(message),
                        None => div(),
                    })
                    .child(
                        div()
                            .text_color(if char_count == MAX_CHATBOX_CHARS {
                                rgb(0xfbbf24)
                            } else {
                                rgb(0x9ca3af)
                            })
                            .child(format!("{char_count}/{MAX_CHATBOX_CHARS}")),
                    ),
            )
    }
}

fn limit_message(message: &str) -> String {
    message.chars().take(MAX_CHATBOX_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_message_by_unicode_characters() {
        let source = "あ".repeat(MAX_CHATBOX_CHARS + 10);
        let limited = limit_message(&source);
        assert_eq!(limited.chars().count(), MAX_CHATBOX_CHARS);
    }

    #[test]
    fn leaves_short_message_unchanged() {
        assert_eq!(limit_message("Hello, VRChat!"), "Hello, VRChat!");
    }
}
