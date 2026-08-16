use std::sync::atomic::{AtomicBool, Ordering};

use global_hotkey::{
    GlobalHotKeyManager,
    hotkey::{Code, HotKey, Modifiers},
};
use gpui::Global;
use windows::Win32::{
    Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LMENU, VK_MENU, VK_N, VK_RMENU},
        WindowsAndMessaging::{
            CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

static TOGGLE_REQUESTED: AtomicBool = AtomicBool::new(false);
static MODIFIER_RELEASED: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static N_DOWN: AtomicBool = AtomicBool::new(false);
static SUPPRESS_N: AtomicBool = AtomicBool::new(false);

pub(crate) struct GlobalShortcut {
    hook: HHOOK,
    _manager: GlobalHotKeyManager,
}

impl Global for GlobalShortcut {}

impl GlobalShortcut {
    pub(crate) fn new() -> anyhow::Result<Self> {
        let manager = GlobalHotKeyManager::new()?;
        manager.register(HotKey::new(Some(Modifiers::ALT), Code::KeyN))?;

        let module = unsafe { GetModuleHandleW(None)? };
        let hook = unsafe {
            SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard_hook),
                Some(HINSTANCE(module.0)),
                0,
            )?
        };

        Ok(Self {
            hook,
            _manager: manager,
        })
    }
}

impl Drop for GlobalShortcut {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.hook);
        }
    }
}

pub(crate) fn take_toggle_requested() -> bool {
    TOGGLE_REQUESTED.swap(false, Ordering::AcqRel)
}

pub(crate) fn take_modifier_released() -> bool {
    MODIFIER_RELEASED.swap(false, Ordering::AcqRel)
}

pub(crate) fn modifier_is_down() -> bool {
    ALT_DOWN.load(Ordering::Acquire)
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let message = wparam.0 as u32;
    let is_key_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
    let is_key_up = message == WM_KEYUP || message == WM_SYSKEYUP;
    let is_alt = event.vkCode == u32::from(VK_MENU.0)
        || event.vkCode == u32::from(VK_LMENU.0)
        || event.vkCode == u32::from(VK_RMENU.0);

    if is_alt {
        if is_key_down {
            ALT_DOWN.store(true, Ordering::Release);
        } else if is_key_up {
            ALT_DOWN.store(false, Ordering::Release);
            MODIFIER_RELEASED.store(true, Ordering::Release);
        }
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    if event.vkCode != u32::from(VK_N.0) {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    if is_key_up {
        N_DOWN.store(false, Ordering::Release);
        if SUPPRESS_N.swap(false, Ordering::AcqRel) {
            return LRESULT(1);
        }
    } else if is_key_down
        && (ALT_DOWN.load(Ordering::Acquire)
            || event.flags.contains(LLKHF_ALTDOWN)
            || unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) < 0 }
            || SUPPRESS_N.load(Ordering::Acquire))
    {
        if !N_DOWN.swap(true, Ordering::AcqRel) {
            TOGGLE_REQUESTED.store(true, Ordering::Release);
        }
        SUPPRESS_N.store(true, Ordering::Release);
        return LRESULT(1);
    }

    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
