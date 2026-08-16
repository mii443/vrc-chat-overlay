use std::{sync::Arc, time::Duration};

use gpui::{App, AppContext as _, Application, Timer, transparent_black};
use gpui_component::{Root, Theme, ThemeMode};
use tokio::runtime::Runtime;

#[cfg(target_os = "windows")]
use crate::hotkey::GlobalShortcut;
#[cfg(target_os = "windows")]
use crate::tray::TrayIndicator;
use crate::{overlay::ChatOverlay, platform::window_options};

pub(crate) fn run() {
    Application::new().run(|cx: &mut App| {
        configure_theme(cx);

        let runtime = Arc::new(Runtime::new().expect("Tokioランタイムを作成できませんでした"));
        let mut overlay_entity = None;
        let window = cx
            .open_window(window_options(cx), |window, cx| {
                let overlay = cx.new(|cx| ChatOverlay::new(window, runtime.clone(), cx));
                overlay_entity = Some(overlay.clone());
                cx.new(|cx| Root::new(overlay, window, cx))
            })
            .expect("入力ウィンドウを作成できませんでした");
        let overlay = overlay_entity.expect("入力ビューを作成できませんでした");

        #[cfg(target_os = "windows")]
        cx.set_global(GlobalShortcut::new().expect("Alt+N を登録できませんでした"));
        #[cfg(target_os = "windows")]
        cx.set_global(TrayIndicator::new().expect("通知領域のアイコンを作成できませんでした"));
        #[cfg(target_os = "windows")]
        if std::env::args_os().any(|argument| argument == "--clipboard-viewer") {
            crate::clipboard_viewer::open(cx);
        }

        cx.spawn(async move |cx| {
            loop {
                Timer::after(Duration::from_millis(30)).await;
                #[cfg(target_os = "windows")]
                if let Some(action) = crate::tray::take_action() {
                    match action {
                        crate::tray::TrayAction::ShowClipboard => {
                            let _ = cx.update(crate::clipboard_viewer::open);
                        }
                        crate::tray::TrayAction::Exit => {
                            let _ = cx.update(|cx| cx.quit());
                            break;
                        }
                    }
                }

                #[cfg(target_os = "windows")]
                if crate::hotkey::take_toggle_requested() {
                    let _ = window.update(cx, |_, gpui_window, cx| {
                        overlay.update(cx, |overlay, cx| overlay.toggle(gpui_window, cx));
                    });
                }

                #[cfg(target_os = "windows")]
                if crate::hotkey::take_modifier_released() {
                    let _ = window.update(cx, |_, gpui_window, cx| {
                        overlay.update(cx, |overlay, cx| {
                            overlay.focus_after_shortcut(gpui_window, cx);
                        });
                    });
                }
            }
        })
        .detach();
    });
}

fn configure_theme(cx: &mut App) {
    gpui_component::init(cx);
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::global_mut(cx).background = transparent_black();
}
