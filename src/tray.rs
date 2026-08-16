use gpui::Global;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

const ICON_SIZE: u32 = 32;
const CLIPBOARD_MENU_ID: &str = "vrc-chat-overlay-clipboard";
const EXIT_MENU_ID: &str = "vrc-chat-overlay-exit";

pub(crate) enum TrayAction {
    ShowClipboard,
    Exit,
}

pub(crate) struct TrayIndicator {
    _icon: TrayIcon,
}

impl Global for TrayIndicator {}

impl TrayIndicator {
    pub(crate) fn new() -> anyhow::Result<Self> {
        let clipboard_item =
            MenuItem::with_id(CLIPBOARD_MENU_ID, "クリップボードを確認", true, None);
        let exit_item = MenuItem::with_id(EXIT_MENU_ID, "終了", true, None);
        let menu = Menu::with_items(&[&clipboard_item, &exit_item])?;
        let icon = Icon::from_rgba(icon_pixels(), ICON_SIZE, ICON_SIZE)?;
        let icon = TrayIconBuilder::new()
            .with_tooltip("VRC Chat Overlay — Alt+N")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;

        Ok(Self { _icon: icon })
    }
}

pub(crate) fn take_action() -> Option<TrayAction> {
    let mut action = None;
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        action = match event.id().0.as_str() {
            CLIPBOARD_MENU_ID => Some(TrayAction::ShowClipboard),
            EXIT_MENU_ID => Some(TrayAction::Exit),
            _ => action,
        };
    }
    action
}

fn icon_pixels() -> Vec<u8> {
    let mut pixels = vec![0; (ICON_SIZE * ICON_SIZE * 4) as usize];

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let center_x = x as f32 + 0.5 - ICON_SIZE as f32 / 2.0;
            let center_y = y as f32 + 0.5 - ICON_SIZE as f32 / 2.0;
            let in_background = center_x * center_x + center_y * center_y <= 14.5 * 14.5;
            let in_bubble = (7..=24).contains(&x) && (8..=20).contains(&y);
            let in_tail = (11..=15).contains(&x) && (20..=24).contains(&y) && x + y <= 36;

            let color = if in_bubble || in_tail {
                [255, 255, 255, 255]
            } else if in_background {
                [59, 130, 246, 255]
            } else {
                [0, 0, 0, 0]
            };

            let offset = ((y * ICON_SIZE + x) * 4) as usize;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }

    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_the_expected_rgba_size() {
        assert_eq!(icon_pixels().len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
    }
}
