//! Low-level keyboard hook for the toggle hotkey.
//!
//! `RegisterHotKey` (what the global-shortcut plugin uses) consumes the key
//! at the thread-message level, but the keyboard driver has already updated
//! toggle LEDs like Scroll Lock by then. A WH_KEYBOARD_LL hook eats the key
//! before the OS processes it at all, which is what AutoHotkey does and why
//! its Scroll Lock LED stays dark.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, HOOKPROC,
    KBDLLHOOKSTRUCT, KBDLLHOOKSTRUCT_FLAGS, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
static PRESSED: AtomicBool = AtomicBool::new(false);

pub fn debug_log(msg: &str) {
    if std::env::var_os("AUDIO_SWITCH_DEBUG").is_none() {
        return;
    }
    let path = crate::config::dir().join("debug.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = writeln!(f, "{now} {msg}");
    }
}

const MOD_CTRL: u8 = 1;
const MOD_ALT: u8 = 2;
const MOD_SHIFT: u8 = 4;
const MOD_WIN: u8 = 8;
const LLKHF_UP: u32 = 0x80;

/// Installs the LL hook on a dedicated thread with a message pump; the hook
/// callback only runs while this thread pumps messages. Blocks forever.
pub fn start(app: AppHandle) {
    APP.set(app).ok().expect("hotkey hook started twice");
    std::thread::spawn(|| unsafe {
        let hook: HOOKPROC = Some(hook_proc);
        // hMod must be NULL for WH_KEYBOARD_LL; a module handle makes Windows
        // accept the hook but silently never call the callback.
        SetWindowsHookExW(WH_KEYBOARD_LL, hook, None, 0).expect("install keyboard hook");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // LL hook callbacks arrive as thread messages; full dispatch required.
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
    });
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let keyup = kb.flags & KBDLLHOOKSTRUCT_FLAGS(LLKHF_UP) != KBDLLHOOKSTRUCT_FLAGS(0);
        let is_down_message = matches!(wparam.0 as u32, x if x == WM_KEYDOWN || x == WM_SYSKEYDOWN);
        let is_up_message = matches!(wparam.0 as u32, x if x == WM_KEYUP || x == WM_SYSKEYUP);
        if is_down_message || is_up_message {
            if let Some(app) = APP.get() {
                if let Some((vk, mods)) = current_hotkey(app) {
                    if kb.vkCode as i32 == vk && modifiers_match(mods) {
                        if keyup || is_up_message {
                            PRESSED.store(false, Ordering::SeqCst);
                            return LRESULT(1); // swallow the release
                        }
                        // Fire once per press; eat OS auto-repeat presses.
                        if !PRESSED.swap(true, Ordering::SeqCst) {
                            debug_log("hook: fire toggle");
                            let app2 = app.clone();
                            let _ = app.run_on_main_thread(move || {
                                let _ = crate::commands::toggle_default(app2.clone());
                            });
                        }
                        debug_log("hook: eat down");
                        return LRESULT(1); // swallow before the OS sees it
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Reads the hotkey from live config so settings changes need no re-register.
fn current_hotkey(app: &AppHandle) -> Option<(i32, u8)> {
    let state = app.try_state::<crate::AppState>()?;
    let config = state.config.lock().expect("config lock");
    parse_hotkey(&config.hotkey)
}

fn modifiers_match(required: u8) -> bool {
    unsafe {
        let held = (matches!(held(VK_CONTROL), true) as u8 * MOD_CTRL)
            | (matches!(held(VK_MENU), true) as u8 * MOD_ALT)
            | (matches!(held(VK_SHIFT), true) as u8 * MOD_SHIFT)
            | ((matches!(held(VK_LWIN), true) || matches!(held(VK_RWIN), true)) as u8 * MOD_WIN);
        held == required
    }
}

unsafe fn held(vk: VIRTUAL_KEY) -> bool {
    GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0
}

/// Parses "ScrollLock", "Ctrl+Alt+F9", "KeyX", "Digit1" style values from
/// either the settings capture or a hand-edited config file.
fn parse_hotkey(hotkey: &str) -> Option<(i32, u8)> {
    let mut mods = 0u8;
    let mut key = None;
    for token in hotkey.split('+').map(str::trim).filter(|t| !t.is_empty()) {
        let t = token.to_ascii_lowercase();
        match t.as_str() {
            "ctrl" | "control" => mods |= MOD_CTRL,
            "alt" | "menu" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" | "meta" => mods |= MOD_WIN,
            _ if key.is_none() => key = Some(vk_from_code(&t)?),
            _ => return None,
        }
    }
    Some((key?, mods))
}

fn vk_from_code(code: &str) -> Option<i32> {
    let named: &[(&str, i32)] = &[
        ("scrolllock", 0x91),
        ("numlock", 0x90),
        ("capslock", 0x14),
        ("insert", 0x2D),
        ("delete", 0x2E),
        ("home", 0x24),
        ("end", 0x23),
        ("pageup", 0x21),
        ("pagedown", 0x22),
        ("arrowup", 0x26),
        ("arrowdown", 0x28),
        ("arrowleft", 0x25),
        ("arrowright", 0x27),
        ("space", 0x20),
        ("enter", 0x0D),
        ("return", 0x0D),
        ("tab", 0x09),
        ("backspace", 0x08),
        ("escape", 0x1B),
        ("printscreen", 0x2C),
        ("contextmenu", 0x5D),
        ("volumeup", 0xAF),
        ("volumedown", 0xAE),
        ("volumemute", 0xAD),
        ("mediaplaypause", 0xB3),
        ("medianexttrack", 0xB0),
        ("mediaprevioustrack", 0xB1),
    ];
    for (name, vk) in named {
        if code == *name {
            return Some(*vk);
        }
    }
    if let Some(rest) = code.strip_prefix("f") {
        if let Ok(n) = rest.parse::<i32>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    if let Some(rest) = code.strip_prefix("key") {
        let mut chars = rest.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            let c = c.to_ascii_uppercase();
            if ('A'..='Z').contains(&c) {
                return Some(c as i32);
            }
        }
    }
    if let Some(rest) = code.strip_prefix("digit") {
        if let Ok(d) = rest.parse::<u8>() {
            if d <= 9 {
                return Some(0x30 + d as i32);
            }
        }
    }
    if let Some(rest) = code.strip_prefix("numpad") {
        if let Ok(d) = rest.parse::<u8>() {
            if d <= 9 {
                return Some(0x60 + d as i32);
            }
        }
    }
    let mut chars = code.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let c = c.to_ascii_uppercase();
        if ('A'..='Z').contains(&c) {
            return Some(c as i32);
        }
        if ('0'..='9').contains(&c) {
            return Some(c as i32);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_combo() {
        assert_eq!(parse_hotkey("ScrollLock"), Some((0x91, 0)));
        assert_eq!(parse_hotkey("Ctrl+Alt+F9"), Some((0x78, MOD_CTRL | MOD_ALT)));
        assert_eq!(parse_hotkey("KeyX"), Some((0x58, 0)));
        assert_eq!(parse_hotkey("Ctrl+Shift+Digit1"), Some((0x31, MOD_CTRL | MOD_SHIFT)));
        assert_eq!(parse_hotkey("Ctrl+ScrollLock"), Some((0x91, MOD_CTRL)));
        assert_eq!(parse_hotkey("Nonsense"), None);
    }
}
