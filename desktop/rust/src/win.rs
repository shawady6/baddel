//! Windows glue: tray icon, global shortcut, clipboard, keyboard input,
//! keyboard-layout switching and the "Start with Windows" registry entry.

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
    OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, GetAsyncKeyState, GetKeyboardLayoutList, MapVirtualKeyExW, HKL, RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_NOREPEAT, VK_CONTROL, VK_HOME, VK_LEFT, VK_LWIN,
    VK_MENU, VK_RIGHT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, SetWindowSubclass, ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetForegroundWindow, GetMessageW, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, TranslateMessage,
    IDI_APPLICATION, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON,
    WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WNDCLASSW, AdjustWindowRectEx, DestroyWindow, GetDlgItem,
    GetDlgItemTextW, GetSystemMetrics, IsDialogMessageW, MessageBoxW, SendMessageW,
    SetDlgItemTextW, ShowWindow, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_GROUPBOX,
    BS_PUSHBUTTON, ES_AUTOHSCROLL, ES_READONLY, IDCANCEL, IDOK, MB_ICONWARNING, MB_OK, SM_CXSCREEN, SM_CYSCREEN,
    SW_SHOW, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_WANTRETURN, WS_VSCROLL, KillTimer, SetTimer, WM_TIMER, WM_CHAR, WM_KEYDOWN, WM_SYSCHAR, WM_SYSKEYDOWN, SetWindowTextW, WM_CLOSE, WM_LBUTTONDBLCLK, WM_SETFONT, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_GROUP,
    WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows_sys::Win32::Graphics::Gdi::{CreateFontW, DeleteObject, GetSysColorBrush, COLOR_BTNFACE};
use windows_sys::Win32::UI::Controls::{CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::Foundation::RECT;

use crate::core::{
    convert, convert_digits, dominant_script, expand_placeholders, find_snippet, format_hotkey, hotkey_text, key_steps,
    last_unit, lookup_snippet, parse_hotkey, parse_snippets, serialize_snippets, Direction, LastMode, Script, Settings,
    Snippet, DEFAULT_HOTKEY,
};

const APP_NAME: &str = "Baddel";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const WEBSITE: &str = "https://shawady6.github.io/baddel/";
const WM_TRAY: u32 = WM_APP + 1;
const WM_INPUTLANGCHANGEREQUEST: u32 = 0x0050;
const HOTKEY_ID: i32 = 1;
const HOTKEY_SLOTS: i32 = 16;
const DIGITS_ID: i32 = 100; // second shortcut (digits) uses ids 100..116
const SNIPPET_ID: i32 = 200; // third shortcut (snippets) uses ids 200..216
const TIMER_LAYOUTS: usize = 77;
const CF_UNICODETEXT: u32 = 13;

// menu command ids
const ID_SETTINGS: usize = 1000;
const ID_SNIPPETS: usize = 1005;
const ID_REMAP: usize = 1006;
const ID_ENABLED: usize = 1001;
const ID_LASTWORD: usize = 1002;
const ID_SWITCHLANG: usize = 1003;
const ID_STARTUP: usize = 1004;
const ID_DIR_AUTO: usize = 1010;
const ID_DIR_AR2EN: usize = 1011;
const ID_DIR_EN2AR: usize = 1012;
const ID_PRESET_BASE: usize = 1100;
const ID_OPEN_FILE: usize = 1030;
const ID_RELOAD: usize = 1031;
const ID_WEBSITE: usize = 1032;
const ID_EXIT: usize = 1099;

const PRESETS: [&str; 6] = [
    "Ctrl+Shift+X",
    "Ctrl+Alt+X",
    "Ctrl+Shift+Space",
    "Ctrl+\\",
    "Ctrl+Alt+Shift+K",
    "Ctrl+Alt+Space",
];

struct Undo {
    out: String,
    orig: String,
    at: Instant,
}

struct App {
    settings: Settings,
    snippets: Vec<Snippet>,
    undo: Option<Undo>,
}

static APP: Mutex<Option<App>> = Mutex::new(None);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static HWND_MAIN: Mutex<usize> = Mutex::new(0);

// ---------------------------------------------------------------------------
// small helpers
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hwnd_main() -> HWND {
    *HWND_MAIN.lock().unwrap() as HWND
}

fn settings() -> Settings {
    APP.lock().unwrap().as_ref().map(|a| a.settings.clone()).unwrap_or_default()
}

fn settings_path() -> String {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    format!("{}\\{}\\settings.txt", base, APP_NAME)
}

fn load_settings() -> Settings {
    let path = settings_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => Settings::parse(&text),
        Err(_) => {
            let s = Settings::default();
            save_settings(&s);
            s
        }
    }
}

fn save_settings(s: &Settings) {
    let path = settings_path();
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, s.serialize());
}

/// True when the app's own windows and menus should be in Arabic (and laid out right to left).
fn ar() -> bool {
    match settings().ui_lang.as_str() {
        "ar" => true,
        "en" => false,
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3FF) == 0x01,
    }
}

fn t(en: &str) -> String {
    crate::i18n::tr(ar(), en)
}

fn tf(en: &str, args: &[&str]) -> String {
    crate::i18n::tf(ar(), en, args)
}

/// Extended window style for a window of this app: mirrored for Arabic.
fn layout_ex() -> u32 {
    if ar() {
        0x0040_0000 // WS_EX_LAYOUTRTL
    } else {
        0
    }
}

fn snippets_path() -> String {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    format!("{}\\{}\\snippets.txt", base, APP_NAME)
}

fn load_snippets() -> Vec<Snippet> {
    std::fs::read_to_string(snippets_path()).map(|t| parse_snippets(&t)).unwrap_or_default()
}

fn snippets() -> Vec<Snippet> {
    APP.lock().unwrap().as_ref().map(|a| a.snippets.clone()).unwrap_or_default()
}

fn update_snippets<F: FnOnce(&mut Vec<Snippet>)>(f: F) {
    let list = {
        let mut guard = APP.lock().unwrap();
        match guard.as_mut() {
            Some(app) => {
                f(&mut app.snippets);
                app.snippets.clone()
            }
            None => return,
        }
    };
    let path = snippets_path();
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, serialize_snippets(&list));
}

fn now_strings() -> (String, String) {
    let t = unsafe {
        let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    (format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay), format!("{:02}:{:02}", t.wHour, t.wMinute))
}

fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

// ---------------------------------------------------------------------------
// Start with Windows (HKCU\...\Run, no admin needed)
// ---------------------------------------------------------------------------

fn exe_command() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    format!("\"{}\"", exe)
}

fn open_run_key(access: u32) -> Option<HKEY> {
    let mut key: HKEY = null_mut();
    let sub = wide(RUN_KEY);
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, access, &mut key) };
    if rc == 0 {
        Some(key)
    } else {
        None
    }
}

/// The command currently stored in the Run key, if any.
fn startup_entry() -> Option<String> {
    let key = open_run_key(KEY_QUERY_VALUE)?;
    let name = wide(APP_NAME);
    let mut size: u32 = 0;
    let mut kind: u32 = 0;
    let rc = unsafe { RegQueryValueExW(key, name.as_ptr(), null(), &mut kind, null_mut(), &mut size) };
    let mut result = None;
    if rc == 0 && size >= 2 {
        let mut buf = vec![0u16; (size as usize) / 2 + 1];
        let mut size2 = size;
        let rc2 = unsafe {
            RegQueryValueExW(key, name.as_ptr(), null(), &mut kind, buf.as_mut_ptr() as *mut u8, &mut size2)
        };
        if rc2 == 0 {
            let n = (size2 as usize) / 2;
            let text = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            result = Some(text.trim_end_matches('\0').to_string());
        }
    }
    unsafe { RegCloseKey(key) };
    result
}

fn set_startup(on: bool) -> bool {
    let Some(key) = open_run_key(KEY_SET_VALUE) else { return false };
    let name = wide(APP_NAME);
    let ok = if on {
        let value = wide(&exe_command());
        let rc = unsafe {
            RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, value.as_ptr() as *const u8, (value.len() * 2) as u32)
        };
        rc == 0
    } else {
        let rc = unsafe { RegDeleteValueW(key, name.as_ptr()) };
        rc == 0 || rc == 2 // 2 = it was not there
    };
    unsafe { RegCloseKey(key) };
    ok
}

// ---------------------------------------------------------------------------
// Keyboard input
// ---------------------------------------------------------------------------

fn is_extended(vk: u16) -> bool {
    (0x21..=0x28).contains(&vk) || vk == 0x2D || vk == 0x2E
}

fn key_event(vk: u16, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if is_extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(events: &[INPUT]) {
    if events.is_empty() {
        return;
    }
    unsafe {
        SendInput(events.len() as u32, events.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

/// Press `keys` (modifiers first) together, then release them in reverse order.
fn chord(keys: &[u16]) {
    let mut ev: Vec<INPUT> = keys.iter().map(|k| key_event(*k, false)).collect();
    ev.extend(keys.iter().rev().map(|k| key_event(*k, true)));
    send(&ev);
}

/// Hold Shift and tap `vk` `n` times.
fn shift_tap(vk: u16, n: usize) {
    if n == 0 {
        return;
    }
    let mut ev = vec![key_event(VK_SHIFT, false)];
    for _ in 0..n {
        ev.push(key_event(vk, false));
        ev.push(key_event(vk, true));
    }
    ev.push(key_event(VK_SHIFT, true));
    send(&ev);
}

fn is_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16) & 0x8000 != 0 }
}

/// Wait until the shortcut keys are physically released, otherwise our own Ctrl+C
/// would arrive as Ctrl+Shift+C and so on.
fn wait_release(main_vks: &[u32]) {
    let start = Instant::now();
    let mut watched = vec![VK_CONTROL as i32, VK_SHIFT as i32, VK_MENU as i32, VK_LWIN as i32, VK_RWIN as i32];
    watched.extend(main_vks.iter().map(|v| *v as i32));
    while start.elapsed() < Duration::from_millis(1500) {
        if !watched.iter().any(|vk| is_down(*vk)) {
            return;
        }
        sleep_ms(10);
    }
}

// ---------------------------------------------------------------------------
// Clipboard
// ---------------------------------------------------------------------------

fn open_clipboard() -> bool {
    for _ in 0..40 {
        if unsafe { OpenClipboard(null_mut()) } != 0 {
            return true;
        }
        sleep_ms(10);
    }
    false
}

fn read_clipboard_text() -> Option<String> {
    if !open_clipboard() {
        return None;
    }
    let mut result = None;
    unsafe {
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let max = GlobalSize(h) / 2;
                let mut len = 0usize;
                while len < max && *p.add(len) != 0 {
                    len += 1;
                }
                result = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
    }
    result
}

/// Put raw bytes on the clipboard under `format` (the clipboard must be open).
unsafe fn set_clipboard_bytes(format: u32, bytes: &[u8]) {
    let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
    if h.is_null() {
        return;
    }
    let p = GlobalLock(h) as *mut u8;
    if p.is_null() {
        return;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    GlobalUnlock(h);
    if SetClipboardData(format, h as HANDLE).is_null() {
        // ownership stays with us when the call fails, but leaking a few bytes is harmless
    }
}

fn write_clipboard_text(text: &str) -> bool {
    if !open_clipboard() {
        return false;
    }
    unsafe {
        EmptyClipboard();
        let mut data: Vec<u8> = Vec::with_capacity(text.len() * 2 + 2);
        for u in text.encode_utf16().chain(std::iter::once(0)) {
            data.extend_from_slice(&u.to_le_bytes());
        }
        set_clipboard_bytes(CF_UNICODETEXT, &data);
        CloseClipboard();
    }
    true
}

struct SavedClipboard {
    items: Vec<(u32, Vec<u8>)>,
}

/// Remember every memory-backed clipboard format so the user's clipboard survives.
/// `None` when the clipboard is busy (held by another program), so the caller can give up
/// instead of waiting on it.
fn save_clipboard() -> Option<SavedClipboard> {
    let mut items = Vec::new();
    if !open_clipboard() {
        return None;
    }
    {
        unsafe {
            let mut fmt = EnumClipboardFormats(0);
            while fmt != 0 {
                let plain = matches!(fmt, 1 | 7 | 8 | 13 | 15 | 16 | 17) || fmt >= 0xC000;
                if plain {
                    let h = GetClipboardData(fmt);
                    if !h.is_null() {
                        let size = GlobalSize(h);
                        if size > 0 && size < 64 * 1024 * 1024 {
                            let p = GlobalLock(h) as *const u8;
                            if !p.is_null() {
                                items.push((fmt, std::slice::from_raw_parts(p, size).to_vec()));
                                GlobalUnlock(h);
                            }
                        }
                    }
                }
                fmt = EnumClipboardFormats(fmt);
            }
            CloseClipboard();
        }
    }
    Some(SavedClipboard { items })
}

/// Reading some formats makes Windows ask the program that copied them to produce the data, and a
/// busy or frozen program can take forever. Do it on a helper thread and stop waiting after `ms`.
fn save_clipboard_timed(ms: u64) -> Option<SavedClipboard> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().spawn(move || {
        let _ = tx.send(save_clipboard());
    }).ok()?;
    rx.recv_timeout(Duration::from_millis(ms)).ok().flatten()
}

fn restore_clipboard(saved: SavedClipboard) {
    if !open_clipboard() {
        return;
    }
    unsafe {
        EmptyClipboard();
        for (fmt, bytes) in saved.items.iter() {
            set_clipboard_bytes(*fmt, bytes);
        }
        CloseClipboard();
    }
}

fn clear_clipboard() {
    if open_clipboard() {
        unsafe {
            EmptyClipboard();
            CloseClipboard();
        }
    }
}

/// Ctrl+C the current selection and return it (None when nothing was copied).
fn copy_selection() -> Option<String> {
    clear_clipboard();
    let seq0 = unsafe { GetClipboardSequenceNumber() };
    chord(&[VK_CONTROL, b'C' as u16]);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(400) {
        if unsafe { GetClipboardSequenceNumber() } != seq0 {
            sleep_ms(15);
            return read_clipboard_text().filter(|t| !t.is_empty());
        }
        sleep_ms(10);
    }
    None
}

fn paste_text(text: &str) -> bool {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if !write_clipboard_text(&text) {
        return false;
    }
    chord(&[VK_CONTROL, b'V' as u16]);
    sleep_ms(150); // let the target read the clipboard before we restore it
    true
}

// ---------------------------------------------------------------------------
// Keyboard layout
// ---------------------------------------------------------------------------

fn switch_layout_for(text: &str) {
    let want: usize = match dominant_script(text) {
        Some(Script::Arabic) => 0x01,
        Some(Script::Latin) => 0x09,
        None => return,
    };
    unsafe {
        let n = GetKeyboardLayoutList(0, null_mut());
        if n < 1 {
            return;
        }
        let mut list: Vec<HKL> = vec![null_mut(); n as usize];
        let got = GetKeyboardLayoutList(n, list.as_mut_ptr());
        for hkl in list.iter().take(got.max(0) as usize) {
            if (*hkl as usize) & 0x3FF == want {
                PostMessageW(GetForegroundWindow(), WM_INPUTLANGCHANGEREQUEST, 0, *hkl as LPARAM);
                return;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The shortcut action
// ---------------------------------------------------------------------------

fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
}

fn remember_undo(out: &str, orig: &str) {
    if let Some(app) = APP.lock().unwrap().as_mut() {
        app.undo = Some(Undo { out: out.to_string(), orig: orig.to_string(), at: Instant::now() });
    }
}

fn take_undo() -> Option<Undo> {
    let mut guard = APP.lock().unwrap();
    let u = guard.as_mut()?.undo.take()?;
    if u.at.elapsed() < Duration::from_secs(60) {
        Some(u)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Ltr,
    Rtl,
}

fn guess_dir(text: &str) -> Dir {
    if dominant_script(text) == Some(Script::Arabic) {
        Dir::Rtl
    } else {
        Dir::Ltr
    }
}

/// Collapse a selection that ends at the original caret position.
fn collapse(dir: Dir) {
    chord(&[if dir == Dir::Ltr { VK_RIGHT } else { VK_LEFT }]);
}

/// Shift+Home selects from the logical start of the line to the caret (this works the same in
/// left-to-right and right-to-left text, unlike Ctrl+Shift+Left). Returns the selected text.
fn select_line_prefix() -> Option<String> {
    chord(&[VK_SHIFT, VK_HOME]);
    sleep_ms(25);
    copy_selection().map(|t| norm(&t))
}

/// With `prefix` selected (start of line .. caret), shrink the selection from its start by `steps`
/// characters until exactly `expected` is selected. The arrow key that moves the start inwards
/// depends on the text direction, so the first step is a probe.
fn shrink_to(prefix: &str, steps: usize, expected: &str) -> Result<(), Dir> {
    if steps == 0 {
        return Ok(());
    }
    shift_tap(VK_RIGHT, 1);
    sleep_ms(25);
    let Some(p2) = copy_selection().map(|t| norm(&t)) else { return Err(guess_dir(prefix)) };
    let before = prefix.chars().count();
    let after = p2.chars().count();
    let (dir, remaining) = if after < before {
        (Dir::Ltr, steps - 1)
    } else {
        if after > before {
            shift_tap(VK_LEFT, 1); // that step went the wrong way, undo it
        }
        (Dir::Rtl, steps)
    };
    shift_tap(if dir == Dir::Ltr { VK_RIGHT } else { VK_LEFT }, remaining);
    sleep_ms(30);
    match copy_selection().map(|t| norm(&t)) {
        Some(t) if t == norm(expected) => Ok(()),
        _ => Err(dir),
    }
}

/// Second press right after a conversion: put the original text back.
fn try_undo(s: &Settings) -> bool {
    let Some(u) = take_undo() else { return false };
    let out = norm(&u.out);
    let n = key_steps(&out);
    if n == 0 || n > 2000 {
        return false;
    }
    let selected = if out.contains('\n') {
        shift_tap(VK_LEFT, n);
        sleep_ms(30);
        if copy_selection().map(|t| norm(&t)).as_deref() == Some(out.as_str()) {
            true
        } else {
            collapse(Dir::Ltr);
            false
        }
    } else {
        match select_line_prefix() {
            Some(prefix) if prefix.ends_with(&out) => {
                let steps = key_steps(&prefix[..prefix.len() - out.len()]);
                match shrink_to(&prefix, steps, &out) {
                    Ok(()) => true,
                    Err(d) => {
                        collapse(d);
                        false
                    }
                }
            }
            Some(prefix) => {
                collapse(guess_dir(&prefix));
                false
            }
            None => false,
        }
    };
    if selected && paste_text(&u.orig) {
        if s.switch_lang {
            switch_layout_for(&u.orig);
        }
        return true;
    }
    false
}

/// What a shortcut does to the text: `conv` turns the selection (or last word) into the new text.
struct Action<'a> {
    conv: &'a dyn Fn(&str) -> String,
    mode: LastMode,
    switch: bool,
    /// Snippet mode: the unit before the caret is the snippet trigger, found in the list.
    snip: bool,
}

fn fix_inner(s: &Settings, act: &Action) {
    let mut converted_from: Option<(String, String)> = None; // (original selection, text to paste)

    match copy_selection() {
        Some(sel) => {
            let trimmed = sel.trim_end();
            let (core, trail) = sel.split_at(trimmed.len());
            if core.is_empty() {
                return;
            }
            let out = format!("{}{}", (act.conv)(core), trail);
            if out != sel {
                converted_from = Some((sel.clone(), out));
            }
        }
        None => {
            if try_undo(s) {
                return;
            }
            if !s.last_word {
                return;
            }
            let Some(prefix) = select_line_prefix() else { return };
            let found = if act.snip {
                find_snippet(&prefix, &snippets())
            } else {
                last_unit(&prefix, act.mode)
            };
            let Some((steps, unit, trail)) = found else {
                collapse(guess_dir(&prefix));
                return;
            };
            let orig = format!("{}{}", unit, trail);
            let dir = match shrink_to(&prefix, steps, &orig) {
                Ok(()) => guess_dir(&prefix),
                Err(d) => {
                    collapse(d);
                    return;
                }
            };
            let out = format!("{}{}", (act.conv)(&unit), trail);
            if out == orig {
                collapse(dir);
                return;
            }
            converted_from = Some((orig, out));
        }
    }

    if let Some((orig, out)) = converted_from {
        if paste_text(&out) {
            remember_undo(&out, &orig);
            if act.switch && s.switch_lang {
                switch_layout_for(&out);
            }
        }
    }
}

/// kind: 0 = fix the keyboard language, 1 = digits, 2 = snippets
fn do_action(kind: i32) {
    let s = settings();
    if !s.enabled {
        return;
    }
    let text = match kind {
        1 => &s.digits_hotkey,
        2 => &s.snippets_hotkey,
        _ => &s.hotkey,
    };
    if let Some(hk) = parse_hotkey(text) {
        wait_release(&hotkey_vks(hk.vk));
    }
    // clipboard busy or its owner not answering: skip this press instead of freezing
    let Some(saved) = save_clipboard_timed(800) else { return };
    match kind {
        1 => fix_inner(&s, &Action { conv: &convert_digits, mode: LastMode::Word, switch: false, snip: false }),
        2 => {
            let list = snippets();
            let (date, time) = now_strings();
            let conv = |t: &str| match lookup_snippet(t, &list) {
                Some(i) => expand_placeholders(&list[i].text, &date, &time),
                None => t.to_string(),
            };
            fix_inner(&s, &Action { conv: &conv, mode: LastMode::Word, switch: false, snip: true });
        }
        _ => {
            let dir = s.direction;
            fix_inner(&s, &Action { conv: &move |t: &str| convert(t, dir), mode: s.last_mode, switch: true, snip: false });
        }
    }
    restore_clipboard(saved);
}

// ---------------------------------------------------------------------------
// Tray icon and menu
// ---------------------------------------------------------------------------

fn copy_wide<const N: usize>(dst: &mut [u16; N], s: &str) {
    for (i, u) in s.encode_utf16().take(N - 1).enumerate() {
        dst[i] = u;
    }
}

fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data
}

fn add_tray(hwnd: HWND) {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let mut icon = LoadIconW(hinst, 1usize as *const u16); // resource id 1 = baddel.ico
        if icon.is_null() {
            icon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let mut data = nid(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        copy_wide(&mut data.szTip, "Baddel");
        Shell_NotifyIconW(NIM_ADD, &data);
    }
}

fn remove_tray(hwnd: HWND) {
    let data = nid(hwnd);
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn balloon(title: &str, text: &str) {
    let mut data = nid(hwnd_main());
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    copy_wide(&mut data.szInfoTitle, title);
    copy_wide(&mut data.szInfo, text);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn flag(on: bool) -> u32 {
    if on {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    }
}

fn append(menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, flags: u32, id: usize, text: &str) {
    let w = wide(&t(text));
    unsafe {
        AppendMenuW(menu, flags, id, w.as_ptr());
    }
}

fn show_menu(hwnd: HWND) {
    let s = settings();
    let startup_on = startup_entry().is_some();
    unsafe {
        let menu = CreatePopupMenu();
        let dir = CreatePopupMenu();
        let keys = CreatePopupMenu();

        append(menu, MF_STRING | 0x1, 0, &format!("Baddel  ({})", s.hotkey)); // 0x1 = MF_GRAYED
        append(menu, MF_STRING, ID_SETTINGS, "Settings...");
        append(menu, MF_STRING, ID_SNIPPETS, "Snippets...");
        append(menu, MF_STRING, ID_REMAP, "Key remap...");
        append(menu, MF_SEPARATOR, 0, "");
        append(menu, flag(s.enabled), ID_ENABLED, "Enabled");

        append(dir, flag(s.direction == Direction::Auto), ID_DIR_AUTO, "Auto (word by word)");
        append(dir, flag(s.direction == Direction::ArToEn), ID_DIR_AR2EN, "Arabic -> English");
        append(dir, flag(s.direction == Direction::EnToAr), ID_DIR_EN2AR, "English -> Arabic");
        let dir_title = wide(&t("Direction"));
        AppendMenuW(menu, MF_POPUP, dir as usize, dir_title.as_ptr());

        for (i, p) in PRESETS.iter().enumerate() {
            append(keys, flag(format_hotkey(p) == s.hotkey), ID_PRESET_BASE + i, p);
        }
        append(keys, MF_SEPARATOR, 0, "");
        append(keys, MF_STRING, ID_OPEN_FILE, "Custom: edit the settings file...");
        let keys_title = wide(&t("Shortcut"));
        AppendMenuW(menu, MF_POPUP, keys as usize, keys_title.as_ptr());

        append(menu, flag(s.last_word), ID_LASTWORD, "Convert the last word when nothing is selected");
        append(menu, flag(s.switch_lang), ID_SWITCHLANG, "Switch the keyboard language after converting");
        append(menu, flag(startup_on), ID_STARTUP, "Start with Windows");
        append(menu, MF_SEPARATOR, 0, "");
        append(menu, MF_STRING, ID_RELOAD, "Reload settings file");
        append(menu, MF_STRING, ID_WEBSITE, "Website");
        append(menu, MF_STRING, ID_EXIT, "Exit");

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd); // required, otherwise the menu does not close when clicking elsewhere
        let rtl = if ar() { 0x8000 } else { 0 }; // TPM_LAYOUTRTL
        TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | rtl, pt.x, pt.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu); // also destroys the submenus
    }
}

fn open_shell(target: &str, params: Option<&str>) {
    let op = wide("open");
    let file = wide(target);
    let args = params.map(wide);
    unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            args.as_ref().map(|a| a.as_ptr()).unwrap_or(null()),
            null(),
            1,
        );
    }
}

fn layout_list() -> Vec<HKL> {
    unsafe {
        let n = GetKeyboardLayoutList(0, null_mut());
        if n < 1 {
            return Vec::new();
        }
        let mut list: Vec<HKL> = vec![null_mut(); n as usize];
        let got = GetKeyboardLayoutList(n, list.as_mut_ptr());
        list.truncate(got.max(0) as usize);
        list
    }
}

/// The US English layout when it is installed, otherwise the first layout.
fn us_layout() -> HKL {
    let list = layout_list();
    list.iter()
        .copied()
        .find(|h| (*h as usize) & 0xFFFF == 0x0409)
        .or_else(|| list.first().copied())
        .unwrap_or(null_mut())
}

/// Shortcuts are stored as US layout keys. On other layouts (Arabic, ...) the same physical key
/// reports a different virtual-key code, so find every code that key can produce.
fn hotkey_vks(vk: u32) -> Vec<u32> {
    let mut out = vec![vk];
    let us = us_layout();
    if us.is_null() {
        return out;
    }
    unsafe {
        let sc = MapVirtualKeyExW(vk, 0, us); // VK -> scan code
        if sc == 0 {
            return out;
        }
        for hkl in layout_list() {
            let v = MapVirtualKeyExW(sc, 1, hkl); // scan code -> VK
            if v != 0 && !out.contains(&v) && out.len() < HOTKEY_SLOTS as usize {
                out.push(v);
            }
        }
    }
    out
}

fn layout_signature() -> Vec<usize> {
    layout_list().iter().map(|h| *h as usize).collect()
}

static BUSY_SINCE: AtomicU64 = AtomicU64::new(0);
static LAYOUT_SIG: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn register_hotkey(hwnd: HWND) {
    register_hotkey_ex(hwnd, true);
}

fn register_hotkey_ex(hwnd: HWND, announce: bool) {
    let s = settings();
    unsafe {
        for i in 0..HOTKEY_SLOTS {
            UnregisterHotKey(hwnd, HOTKEY_ID + i);
            UnregisterHotKey(hwnd, DIGITS_ID + i);
            UnregisterHotKey(hwnd, SNIPPET_ID + i);
        }
    }
    *LAYOUT_SIG.lock().unwrap() = layout_signature();
    for (text, base, name) in [
        (s.hotkey.as_str(), HOTKEY_ID, "shortcut"),
        (s.digits_hotkey.as_str(), DIGITS_ID, "digits shortcut"),
        (s.snippets_hotkey.as_str(), SNIPPET_ID, "snippets shortcut"),
    ] {
        if text.is_empty() {
            continue; // the digits shortcut is optional
        }
        match parse_hotkey(text) {
            Some(hk) => {
                let mut main_ok = false;
                for (i, vk) in hotkey_vks(hk.vk).iter().enumerate() {
                    let ok = unsafe { RegisterHotKey(hwnd, base + i as i32, hk.mods | MOD_NOREPEAT, *vk) };
                    if i == 0 {
                        main_ok = ok != 0;
                    }
                }
                if !main_ok && announce {
                    balloon("Baddel", &tf("{} ({}) is already used by another program. Pick another one in Settings.", &[text, &t(name)]));
                }
            }
            None => {
                if announce {
                    balloon("Baddel", &tf("The {} in the settings file is not valid.", &[&t(name)]));
                }
            }
        }
    }
}

fn update_settings<F: FnOnce(&mut Settings)>(f: F) {
    let updated = {
        let mut guard = APP.lock().unwrap();
        match guard.as_mut() {
            Some(app) => {
                f(&mut app.settings);
                app.settings.clone()
            }
            None => return,
        }
    };
    save_settings(&updated);
}

fn on_command(hwnd: HWND, id: usize) {
    match id {
        ID_SETTINGS => open_settings(),
        ID_SNIPPETS => open_snippets(),
        ID_REMAP => open_remap(),
        ID_ENABLED => update_settings(|s| s.enabled = !s.enabled),
        ID_LASTWORD => update_settings(|s| s.last_word = !s.last_word),
        ID_SWITCHLANG => update_settings(|s| s.switch_lang = !s.switch_lang),
        ID_STARTUP => {
            let now_on = startup_entry().is_some();
            if !set_startup(!now_on) {
                balloon("Baddel", &t("Could not change the Start with Windows setting."));
            }
        }
        ID_DIR_AUTO => update_settings(|s| s.direction = Direction::Auto),
        ID_DIR_AR2EN => update_settings(|s| s.direction = Direction::ArToEn),
        ID_DIR_EN2AR => update_settings(|s| s.direction = Direction::EnToAr),
        ID_OPEN_FILE => {
            save_settings(&settings());
            open_shell("notepad.exe", Some(&format!("\"{}\"", settings_path())));
        }
        ID_RELOAD => {
            let fresh = load_settings();
            let fresh_snippets = load_snippets();
            load_rules();
            if let Some(app) = APP.lock().unwrap().as_mut() {
                app.settings = fresh;
                app.snippets = fresh_snippets;
            }
            register_hotkey(hwnd);
            sync_remap();
            balloon("Baddel", &tf("Settings reloaded. Shortcut: {}", &[&settings().hotkey]));
        }
        ID_WEBSITE => open_shell(WEBSITE, None),
        ID_EXIT => unsafe {
            DestroyWindow(hwnd);
        },
        i if (ID_PRESET_BASE..ID_PRESET_BASE + PRESETS.len()).contains(&i) => {
            let preset = format_hotkey(PRESETS[i - ID_PRESET_BASE]);
            update_settings(|s| s.hotkey = preset.clone());
            register_hotkey(hwnd);
            balloon("Baddel", &tf("Shortcut is now {}", &[preset.as_str()]));
        }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let kind = if wparam as i32 >= SNIPPET_ID {
                2
            } else if wparam as i32 >= DIGITS_ID {
                1
            } else {
                0
            };
            // Work on a helper thread so the tray menu and settings never freeze, and ignore
            // presses that arrive while the previous one is still running.
            let now = GetTickCount64().max(1);
            let prev = BUSY_SINCE.load(Ordering::Relaxed);
            if prev == 0 || now.saturating_sub(prev) > 8000 {
                BUSY_SINCE.store(now, Ordering::Relaxed);
                let started = std::thread::Builder::new().spawn(move || {
                    do_action(kind);
                    BUSY_SINCE.store(0, Ordering::Relaxed);
                });
                if started.is_err() {
                    BUSY_SINCE.store(0, Ordering::Relaxed);
                }
            }
            0
        }
        WM_TIMER if wparam == TIMER_LAYOUTS => {
            // the user installed or removed a keyboard layout: refresh the shortcut keys
            if *LAYOUT_SIG.lock().unwrap() != layout_signature() {
                register_hotkey_ex(hwnd, false);
            }
            0
        }
        WM_TRAY => {
            let event = (lparam as u32) & 0xFFFF;
            if event == WM_LBUTTONDBLCLK {
                open_settings();
            } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU || event == WM_LBUTTONUP {
                show_menu(hwnd);
            }
            0
        }
        WM_COMMAND => {
            on_command(hwnd, wparam & 0xFFFF);
            0
        }
        WM_DESTROY => {
            remove_tray(hwnd);
            for i in 0..HOTKEY_SLOTS {
                UnregisterHotKey(hwnd, HOTKEY_ID + i);
                UnregisterHotKey(hwnd, DIGITS_ID + i);
                UnregisterHotKey(hwnd, SNIPPET_ID + i);
            }
            KillTimer(hwnd, TIMER_LAYOUTS);
            PostQuitMessage(0);
            0
        }
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            add_tray(hwnd); // Explorer restarted: put the icon back
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}


// ---------------------------------------------------------------------------
// Settings window (plain Win32 controls)
// ---------------------------------------------------------------------------

static SETTINGS_HWND: AtomicUsize = AtomicUsize::new(0);
static SETTINGS_FONT: AtomicUsize = AtomicUsize::new(0);

const C_ENABLED: usize = 2001;
const C_HOTKEY: usize = 2002;
const C_HK_STATUS: usize = 2003;
const C_DIGITS: usize = 2004;
const C_DG_STATUS: usize = 2005;
const C_SNIPPETS: usize = 2006;
const C_SN_STATUS: usize = 2007;
const C_SN_EDIT: usize = 2008;
const C_REMAP_BTN: usize = 2009;
const C_UILANG: usize = 2011;
static LANG_CHANGED: AtomicBool = AtomicBool::new(false);
const C_DIR_AUTO: usize = 2010;
const C_DIR_AR2EN: usize = 2011;
const C_DIR_EN2AR: usize = 2012;
const C_LAST: usize = 2020;
const C_LAST_WORD: usize = 2021;
const C_LAST_RUN: usize = 2022;
const C_SWITCH: usize = 2030;
const C_STARTUP: usize = 2031;
const C_TRY_IN: usize = 2040;
const C_TRY_OUT: usize = 2041;
const EN_CHANGE: usize = 0x0300;
const BN_CLICKED: usize = 0;

struct Ui {
    hwnd: HWND,
    font: usize,
    dpi: i32,
    ar: bool,
}

impl Ui {
    fn sc(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }
    #[allow(clippy::too_many_arguments)]
    fn add(&self, class: &str, text: &str, style: u32, ex: u32, x: i32, y: i32, w: i32, h: i32, id: usize) -> HWND {
        unsafe {
            let c = wide(class);
            let t = wide(&crate::i18n::tr(self.ar, text));
            let h_ctl = CreateWindowExW(
                ex,
                c.as_ptr(),
                t.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                self.sc(x),
                self.sc(y),
                self.sc(w),
                self.sc(h),
                self.hwnd,
                id as _,
                GetModuleHandleW(null()),
                null(),
            );
            SendMessageW(h_ctl, WM_SETFONT, self.font, 1);
            h_ctl
        }
    }
    fn label(&self, text: &str, x: i32, y: i32, w: i32, h: i32, id: usize) {
        self.add("STATIC", text, 0, 0, x, y, w, h, id);
    }
    fn check(&self, text: &str, x: i32, y: i32, w: i32, id: usize) {
        self.add("BUTTON", text, BS_AUTOCHECKBOX as u32 | WS_TABSTOP, 0, x, y, w, 20, id);
    }
    fn radio(&self, text: &str, x: i32, y: i32, w: i32, id: usize, first: bool) {
        let g = if first { WS_GROUP | WS_TABSTOP } else { 0 };
        self.add("BUTTON", text, BS_AUTORADIOBUTTON as u32 | g, 0, x, y, w, 20, id);
    }
}

fn dlg_text(hwnd: HWND, id: usize) -> String {
    let mut buf = vec![0u16; 4096];
    let n = unsafe { GetDlgItemTextW(hwnd, id as i32, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn set_dlg_text(hwnd: HWND, id: usize, text: &str) {
    let w = wide(text);
    unsafe {
        SetDlgItemTextW(hwnd, id as i32, w.as_ptr());
    }
}

fn checked(hwnd: HWND, id: usize) -> bool {
    unsafe { IsDlgButtonChecked(hwnd, id as i32) == 1 }
}

fn set_checked(hwnd: HWND, id: usize, on: bool) {
    unsafe {
        CheckDlgButton(hwnd, id as i32, if on { 1 } else { 0 });
    }
}

fn dialog_direction(hwnd: HWND) -> Direction {
    if checked(hwnd, C_DIR_AR2EN) {
        Direction::ArToEn
    } else if checked(hwnd, C_DIR_EN2AR) {
        Direction::EnToAr
    } else {
        Direction::Auto
    }
}

fn refresh_try(hwnd: HWND) {
    let out = convert(&dlg_text(hwnd, C_TRY_IN), dialog_direction(hwnd));
    set_dlg_text(hwnd, C_TRY_OUT, &out);
}

fn refresh_hotkey(hwnd: HWND) {
    let text = dlg_text(hwnd, C_HOTKEY);
    let msg = match parse_hotkey(&text) {
        Some(hk) => tf("OK  {}", &[&hotkey_text(hk.mods, hk.vk).unwrap_or_else(|| format_hotkey(&text))]),
        None => t("Click the box and press the keys"),
    };
    set_dlg_text(hwnd, C_HK_STATUS, &msg);
}

fn refresh_digits(hwnd: HWND) {
    let text = dlg_text(hwnd, C_DIGITS);
    let msg = if text.trim().is_empty() {
        t("Off  (press the keys to turn on)")
    } else {
        match parse_hotkey(&text) {
            Some(hk) => tf("OK  {}", &[&hotkey_text(hk.mods, hk.vk).unwrap_or_else(|| format_hotkey(&text))]),
            None => t("Click the box and press the keys"),
        }
    };
    set_dlg_text(hwnd, C_DG_STATUS, &msg);
}

fn refresh_snippets(hwnd: HWND) {
    let text = dlg_text(hwnd, C_SNIPPETS);
    let msg = if text.trim().is_empty() {
        t("Off")
    } else if parse_hotkey(&text).is_some() {
        t("OK")
    } else {
        t("Press the keys")
    };
    set_dlg_text(hwnd, C_SN_STATUS, &msg);
}

fn refresh_last_mode(hwnd: HWND) {
    let on = checked(hwnd, C_LAST);
    unsafe {
        EnableWindow(GetDlgItem(hwnd, C_LAST_WORD as i32), on as i32);
        EnableWindow(GetDlgItem(hwnd, C_LAST_RUN as i32), on as i32);
    }
}

fn load_into_dialog(hwnd: HWND, s: &Settings) {
    set_checked(hwnd, C_ENABLED, s.enabled);
    set_dlg_text(hwnd, C_HOTKEY, &s.hotkey);
    set_dlg_text(hwnd, C_DIGITS, &s.digits_hotkey);
    set_dlg_text(hwnd, C_SNIPPETS, &s.snippets_hotkey);
    unsafe {
        let id = match s.direction {
            Direction::Auto => C_DIR_AUTO,
            Direction::ArToEn => C_DIR_AR2EN,
            Direction::EnToAr => C_DIR_EN2AR,
        };
        CheckRadioButton(hwnd, C_DIR_AUTO as i32, C_DIR_EN2AR as i32, id as i32);
        let lm = if s.last_mode == LastMode::Word { C_LAST_WORD } else { C_LAST_RUN };
        CheckRadioButton(hwnd, C_LAST_WORD as i32, C_LAST_RUN as i32, lm as i32);
    }
    set_checked(hwnd, C_LAST, s.last_word);
    set_checked(hwnd, C_SWITCH, s.switch_lang);
    set_checked(hwnd, C_STARTUP, startup_entry().is_some());
    let idx = match s.ui_lang.as_str() {
        "ar" => 1,
        "en" => 2,
        _ => 0,
    };
    unsafe {
        SendMessageW(GetDlgItem(hwnd, C_UILANG as i32), CB_SETCURSEL_, idx, 0);
    }
    set_dlg_text(hwnd, C_TRY_IN, "hgsghl ugd;l");
    refresh_hotkey(hwnd);
    refresh_digits(hwnd);
    refresh_snippets(hwnd);
    refresh_last_mode(hwnd);
    refresh_try(hwnd);
}

fn save_from_dialog(hwnd: HWND) -> bool {
    let hk_text = dlg_text(hwnd, C_HOTKEY);
    if parse_hotkey(&hk_text).is_none() {
        let t = wide(&t("The shortcut is not valid.\nUse modifiers plus a key, for example Ctrl+Shift+X."));
        let c = wide("Baddel");
        unsafe {
            MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING);
        }
        return false;
    }
    let dg_text = dlg_text(hwnd, C_DIGITS);
    let dg_text = dg_text.trim().to_string();
    if !dg_text.is_empty() {
        let bad = match parse_hotkey(&dg_text) {
            None => Some("The digits shortcut is not valid.\nPress the keys you want, or press Backspace to turn it off."),
            Some(_) if format_hotkey(&dg_text) == format_hotkey(&hk_text) => Some("The digits shortcut must be different from the main shortcut."),
            Some(_) => None,
        };
        if let Some(msg) = bad {
            let t = wide(&t(msg));
            let c = wide("Baddel");
            unsafe {
                MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING);
            }
            return false;
        }
    }
    let sn_text = dlg_text(hwnd, C_SNIPPETS).trim().to_string();
    if !sn_text.is_empty() {
        let bad = match parse_hotkey(&sn_text) {
            None => Some("The snippets shortcut is not valid.\nPress the keys you want, or press Backspace to turn it off."),
            Some(_) if format_hotkey(&sn_text) == format_hotkey(&hk_text) || (!dg_text.is_empty() && format_hotkey(&sn_text) == format_hotkey(&dg_text)) => {
                Some("The snippets shortcut must be different from the other shortcuts.")
            }
            Some(_) => None,
        };
        if let Some(msg) = bad {
            let t = wide(&t(msg));
            let c = wide("Baddel");
            unsafe {
                MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING);
            }
            return false;
        }
    }
    let direction = dialog_direction(hwnd);
    let enabled = checked(hwnd, C_ENABLED);
    let last = checked(hwnd, C_LAST);
    let mode = if checked(hwnd, C_LAST_WORD) { LastMode::Word } else { LastMode::Run };
    let switch = checked(hwnd, C_SWITCH);
    let hotkey = format_hotkey(&hk_text);
    let new_lang = match combo_index(hwnd, C_UILANG) {
        1 => "ar",
        2 => "en",
        _ => "auto",
    };
    if new_lang != settings().ui_lang {
        LANG_CHANGED.store(true, Ordering::Relaxed);
    }
    update_settings(|s| {
        s.ui_lang = new_lang.to_string();
        s.enabled = enabled;
        s.direction = direction;
        s.last_word = last;
        s.last_mode = mode;
        s.switch_lang = switch;
        s.hotkey = hotkey.clone();
        s.digits_hotkey = if dg_text.is_empty() { String::new() } else { format_hotkey(&dg_text) };
        s.snippets_hotkey = if sn_text.is_empty() { String::new() } else { format_hotkey(&sn_text) };
    });
    let want_startup = checked(hwnd, C_STARTUP);
    if want_startup != startup_entry().is_some() && !set_startup(want_startup) {
        balloon("Baddel", &t("Could not change the Start with Windows setting."));
    }
    register_hotkey(hwnd_main());
    true
}

fn build_settings_window(hwnd: HWND) {
    let dpi = unsafe { GetDpiForSystem() } as i32;
    let face = wide("Segoe UI");
    let font = unsafe { CreateFontW(-(9 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) } as usize;
    SETTINGS_FONT.store(font, Ordering::Relaxed);
    let ui = Ui { hwnd, font, dpi, ar: ar() };

    ui.check("Enabled", 16, 12, 88, C_ENABLED);
    ui.label("Language:", 108, 14, 62, 20, 0);
    let ul = ui.add("COMBOBOX", "", 3 | WS_VSCROLL | WS_TABSTOP, 0, 172, 9, 150, 100, C_UILANG);
    unsafe {
    for item in ["Auto / \u{62a}\u{644}\u{642}\u{627}\u{626}\u{64a}", "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}", "English"] {
        let w = wide(item);
        SendMessageW(ul, CB_ADDSTRING_, 0, w.as_ptr() as LPARAM);
    }
    }
    ui.add("BUTTON", "Key remap...", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 340, 8, 128, 26, C_REMAP_BTN);
    ui.label("Shortcut:", 16, 44, 70, 20, 0);
    let hk = ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 90, 40, 170, 24, C_HOTKEY);
    unsafe {
        SetWindowSubclass(hk, Some(hotkey_capture), 1, 0);
    }
    ui.label("", 270, 44, 200, 20, C_HK_STATUS);

    ui.label("Digits \u{660}\u{661}\u{662}:", 16, 76, 74, 20, 0);
    let dg = ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 90, 72, 170, 24, C_DIGITS);
    unsafe {
        SetWindowSubclass(dg, Some(hotkey_capture), 2, 0);
    }
    ui.label("", 270, 76, 200, 20, C_DG_STATUS);

    ui.label("Snippets:", 16, 108, 74, 20, 0);
    let sn = ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 90, 104, 170, 24, C_SNIPPETS);
    unsafe {
        SetWindowSubclass(sn, Some(hotkey_capture), 3, 0);
    }
    ui.label("", 268, 108, 56, 20, C_SN_STATUS);
    ui.add("BUTTON", "Edit list...", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 340, 102, 128, 26, C_SN_EDIT);

    ui.add("BUTTON", "Direction", BS_GROUPBOX as u32, 0, 12, 138, 456, 50, 0);
    ui.radio("Auto (word by word)", 24, 158, 160, C_DIR_AUTO, true);
    ui.radio("Arabic -> English", 190, 158, 130, C_DIR_AR2EN, false);
    ui.radio("English -> Arabic", 326, 158, 130, C_DIR_EN2AR, false);

    ui.check("Convert the text before the caret when nothing is selected", 16, 200, 440, C_LAST);
    ui.radio("Last word only", 40, 224, 150, C_LAST_WORD, true);
    ui.radio("Last words in the same language", 196, 224, 260, C_LAST_RUN, false);

    ui.check("Switch the keyboard language after converting", 16, 254, 440, C_SWITCH);
    ui.check("Start with Windows", 16, 278, 440, C_STARTUP);

    ui.add("BUTTON", "Try it", BS_GROUPBOX as u32, 0, 12, 308, 456, 92, 0);
    ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 24, 328, 432, 24, C_TRY_IN);
    ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | ES_READONLY as u32, WS_EX_CLIENTEDGE, 24, 362, 432, 24, C_TRY_OUT);

    ui.add("BUTTON", "Save", BS_DEFPUSHBUTTON as u32 | WS_TABSTOP, 0, 292, 414, 84, 28, IDOK as usize);
    ui.add("BUTTON", "Cancel", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 384, 414, 84, 28, IDCANCEL as usize);

    load_into_dialog(hwnd, &settings());
}

/// The shortcut box records the keys you press instead of taking typed text.
unsafe extern "system" fn hotkey_capture(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut vk = wparam as u32;
            if (vk == 0x08 || vk == 0x2E) && !is_down(VK_CONTROL as i32) && !is_down(VK_MENU as i32) && !is_down(VK_SHIFT as i32) {
                let w = wide("");
                SetWindowTextW(hwnd, w.as_ptr()); // Backspace / Delete clears the box
                return 0;
            }
            if !matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
                // other layouts report other codes for the same physical key: use the US meaning
                let sc = ((lparam >> 16) & 0xFF) as u32;
                let us = us_layout();
                if sc != 0 && !us.is_null() {
                    let v = MapVirtualKeyExW(sc, 1, us);
                    if v != 0 {
                        vk = v;
                    }
                }
            }
            let mut mods = 0u32;
            if is_down(VK_CONTROL as i32) {
                mods |= 2;
            }
            if is_down(VK_MENU as i32) {
                mods |= 1;
            }
            if is_down(VK_SHIFT as i32) {
                mods |= 4;
            }
            if is_down(VK_LWIN as i32) || is_down(VK_RWIN as i32) {
                mods |= 8;
            }
            if matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
                // only modifiers so far: show them, waiting for the main key
                let mut parts: Vec<&str> = Vec::new();
                if mods & 2 != 0 {
                    parts.push("Ctrl");
                }
                if mods & 1 != 0 {
                    parts.push("Alt");
                }
                if mods & 4 != 0 {
                    parts.push("Shift");
                }
                if mods & 8 != 0 {
                    parts.push("Win");
                }
                let w = wide(&format!("{}+", parts.join("+")));
                SetWindowTextW(hwnd, w.as_ptr());
            } else if let Some(text) = hotkey_text(mods, vk) {
                let w = wide(&text);
                SetWindowTextW(hwnd, w.as_ptr());
            } else if mods == 0 && (0x70..=0x87).contains(&vk) {
                let w = wide(&format!("F{}", vk - 0x6F));
                SetWindowTextW(hwnd, w.as_ptr());
            }
            0
        }
        WM_CHAR | WM_SYSCHAR => 0,
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;
            match id {
                x if x == IDOK as usize => {
                    if save_from_dialog(hwnd) {
                        DestroyWindow(hwnd);
                        if LANG_CHANGED.swap(false, Ordering::Relaxed) {
                            open_settings(); // reopen so the window shows the new language
                        }
                    }
                }
                x if x == IDCANCEL as usize => {
                    DestroyWindow(hwnd);
                }
                C_HOTKEY if code == EN_CHANGE => refresh_hotkey(hwnd),
                C_DIGITS if code == EN_CHANGE => refresh_digits(hwnd),
                C_SNIPPETS if code == EN_CHANGE => refresh_snippets(hwnd),
                C_SN_EDIT if code == BN_CLICKED => open_snippets(),
                C_REMAP_BTN if code == BN_CLICKED => open_remap(),
                C_TRY_IN if code == EN_CHANGE => refresh_try(hwnd),
                C_DIR_AUTO | C_DIR_AR2EN | C_DIR_EN2AR if code == BN_CLICKED => refresh_try(hwnd),
                C_LAST if code == BN_CLICKED => refresh_last_mode(hwnd),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            SETTINGS_HWND.store(0, Ordering::Relaxed);
            let f = SETTINGS_FONT.swap(0, Ordering::Relaxed);
            if f != 0 {
                DeleteObject(f as _);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_settings() {
    let existing = SETTINGS_HWND.load(Ordering::Relaxed) as HWND;
    if !existing.is_null() {
        unsafe {
            SetForegroundWindow(existing);
        }
        return;
    }
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = wide("BaddelSettingsWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(settings_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        wc.hbrBackground = GetSysColorBrush(COLOR_BTNFACE);
        wc.hIcon = LoadIconW(hinst, 1usize as *const u16);
        RegisterClassW(&wc); // fails harmlessly when the class already exists

        let dpi = GetDpiForSystem() as i32;
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rc = RECT { left: 0, top: 0, right: 480 * dpi / 96, bottom: 456 * dpi / 96 };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 3;
        let title = wide(&t("Baddel - Settings"));
        let hwnd = CreateWindowExW(layout_ex(), class_name.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        SETTINGS_HWND.store(hwnd as usize, Ordering::Relaxed);
        build_settings_window(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}


// ---------------------------------------------------------------------------
// Snippets editor window
// ---------------------------------------------------------------------------

static SNIPPETS_HWND: AtomicUsize = AtomicUsize::new(0);
static SNIPPETS_FONT: AtomicUsize = AtomicUsize::new(0);

const S_LIST: usize = 3001;
const S_TRIG: usize = 3002;
const S_TEXT: usize = 3003;
const S_SAVE: usize = 3004;
const S_NEW: usize = 3005;
const S_DEL: usize = 3006;
const LBN_SELCHANGE: usize = 1;

fn lb_select(hwnd: HWND, idx: Option<usize>) {
    unsafe {
        SendMessageW(GetDlgItem(hwnd, S_LIST as i32), LB_SETCURSEL, idx.unwrap_or(usize::MAX), 0);
    }
}

fn lb_current(hwnd: HWND) -> Option<usize> {
    let r = unsafe { SendMessageW(GetDlgItem(hwnd, S_LIST as i32), LB_GETCURSEL, 0, 0) };
    if r < 0 {
        None
    } else {
        Some(r as usize)
    }
}

fn refresh_snippet_list(hwnd: HWND, select: Option<usize>) {
    let list = snippets();
    unsafe {
        let lb = GetDlgItem(hwnd, S_LIST as i32);
        SendMessageW(lb, LB_RESETCONTENT, 0, 0);
        for sn in &list {
            let w = wide(&sn.trigger);
            SendMessageW(lb, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
    }
    lb_select(hwnd, select);
}

fn fill_snippet_fields(hwnd: HWND) {
    let list = snippets();
    match lb_current(hwnd).and_then(|i| list.get(i)) {
        Some(sn) => {
            set_dlg_text(hwnd, S_TRIG, &sn.trigger);
            set_dlg_text(hwnd, S_TEXT, &sn.text.replace('\n', "\r\n"));
        }
        None => {
            set_dlg_text(hwnd, S_TRIG, "");
            set_dlg_text(hwnd, S_TEXT, "");
        }
    }
}

fn save_snippet(hwnd: HWND) {
    let trigger = dlg_text(hwnd, S_TRIG).replace('=', " ").trim().to_string();
    if trigger.is_empty() {
        let t = wide(&t("Type the trigger word first (for example: email)."));
        let c = wide("Baddel");
        unsafe {
            MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING);
        }
        return;
    }
    let text = dlg_text(hwnd, S_TEXT).replace("\r\n", "\n");
    let mut at = 0usize;
    update_snippets(|list| {
        let key = trigger.to_lowercase();
        match list.iter().position(|x| x.trigger.to_lowercase() == key) {
            Some(i) => {
                list[i] = Snippet { trigger: trigger.clone(), text: text.clone() };
                at = i;
            }
            None => {
                list.push(Snippet { trigger: trigger.clone(), text: text.clone() });
                at = list.len() - 1;
            }
        }
    });
    refresh_snippet_list(hwnd, Some(at));
}

fn delete_snippet(hwnd: HWND) {
    if let Some(i) = lb_current(hwnd) {
        update_snippets(|list| {
            if i < list.len() {
                list.remove(i);
            }
        });
        refresh_snippet_list(hwnd, None);
        fill_snippet_fields(hwnd);
    }
}

unsafe extern "system" fn snippets_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;
            match id {
                S_LIST if code == LBN_SELCHANGE => fill_snippet_fields(hwnd),
                S_SAVE => save_snippet(hwnd),
                S_NEW => {
                    lb_select(hwnd, None);
                    fill_snippet_fields(hwnd);
                    SetFocus(GetDlgItem(hwnd, S_TRIG as i32));
                }
                S_DEL => delete_snippet(hwnd),
                x if x == IDCANCEL as usize => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            SNIPPETS_HWND.store(0, Ordering::Relaxed);
            let f = SNIPPETS_FONT.swap(0, Ordering::Relaxed);
            if f != 0 {
                DeleteObject(f as _);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_snippets() {
    let existing = SNIPPETS_HWND.load(Ordering::Relaxed) as HWND;
    if !existing.is_null() {
        unsafe {
            SetForegroundWindow(existing);
        }
        return;
    }
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = wide("BaddelSnippetsWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(snippets_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        wc.hbrBackground = GetSysColorBrush(COLOR_BTNFACE);
        wc.hIcon = LoadIconW(hinst, 1usize as *const u16);
        RegisterClassW(&wc);

        let dpi = GetDpiForSystem() as i32;
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rc = RECT { left: 0, top: 0, right: 500 * dpi / 96, bottom: 352 * dpi / 96 };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 3;
        let title = wide(&t("Baddel - Snippets"));
        let hwnd = CreateWindowExW(layout_ex(), class_name.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        SNIPPETS_HWND.store(hwnd as usize, Ordering::Relaxed);

        let face = wide("Segoe UI");
        let font = CreateFontW(-(9 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) as usize;
        SNIPPETS_FONT.store(font, Ordering::Relaxed);
        let ui = Ui { hwnd, font, dpi, ar: ar() };

        ui.add("LISTBOX", "", LBS_NOTIFY as u32 | WS_VSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 12, 12, 150, 286, S_LIST);
        ui.label("Trigger (what you type):", 176, 12, 310, 18, 0);
        ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 176, 32, 312, 24, S_TRIG);
        ui.label("Text it turns into:", 176, 64, 310, 18, 0);
        ui.add(
            "EDIT",
            "",
            ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32 | WS_VSCROLL | WS_TABSTOP,
            WS_EX_CLIENTEDGE,
            176,
            84,
            312,
            130,
            S_TEXT,
        );
        ui.label("You can use {date} and {time}. Typing the trigger with the wrong keyboard language works too.", 176, 220, 312, 38, 0);
        ui.add("BUTTON", "Save", BS_DEFPUSHBUTTON as u32 | WS_TABSTOP, 0, 176, 266, 96, 28, S_SAVE);
        ui.add("BUTTON", "New", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 280, 266, 96, 28, S_NEW);
        ui.add("BUTTON", "Delete", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 384, 266, 104, 28, S_DEL);
        ui.add("BUTTON", "Close", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 392, 312, 96, 28, IDCANCEL as usize);
        ui.label("Press Ctrl+Alt+E after typing a trigger.", 12, 318, 370, 20, 0);

        refresh_snippet_list(hwnd, None);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}


// ---------------------------------------------------------------------------
// Key remapping: a keyboard hook on its own thread + the rules editor
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, AtomicU16};
use std::sync::RwLock;

use crate::remap::{self, Action as RAction, Lang, Rule, ShiftReq};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, GetKeyboardLayout, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetWindowThreadProcessId, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    KBDLLHOOKSTRUCT, WH_KEYBOARD_LL, WM_QUIT,
};

const REMAP_MARK: usize = 0x4241_4444; // marks the keys Baddel injects itself
const WM_KEYUP_: u32 = 0x0101;
const WM_SYSKEYUP_: u32 = 0x0105;

static RULES: RwLock<Vec<Rule>> = RwLock::new(Vec::new());
static HOOK_TID: AtomicU32 = AtomicU32::new(0);
static HOOK_WANTED: AtomicBool = AtomicBool::new(false);
#[allow(clippy::declare_interior_mutable_const)]
const FALSE_: AtomicBool = AtomicBool::new(false);
#[allow(clippy::declare_interior_mutable_const)]
const ZERO16: AtomicU16 = AtomicU16::new(0);
static HELD: [AtomicBool; 512] = [FALSE_; 512];
static HELD_TO: [AtomicU16; 512] = [ZERO16; 512];

fn remap_path() -> String {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    format!("{}\\{}\\remap.txt", base, APP_NAME)
}

fn load_rules() {
    let list = std::fs::read_to_string(remap_path()).map(|t| remap::parse_rules(&t)).unwrap_or_default();
    *RULES.write().unwrap() = list;
}

fn rules_copy() -> Vec<Rule> {
    RULES.read().map(|r| r.clone()).unwrap_or_default()
}

fn change_rules<F: FnOnce(&mut Vec<Rule>)>(f: F) {
    let list = {
        let mut w = RULES.write().unwrap();
        f(&mut w);
        w.clone()
    };
    let path = remap_path();
    if let Some(dir) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, remap::serialize_rules(&list));
    sync_remap();
}

/// Start or stop the keyboard hook so it only runs when remapping is on and there are rules.
fn sync_remap() {
    let want = settings().remap && !RULES.read().map(|r| r.is_empty()).unwrap_or(true);
    HOOK_WANTED.store(want, Ordering::Relaxed);
    let tid = HOOK_TID.load(Ordering::Relaxed);
    if want && tid == 0 {
        HOOK_TID.store(u32::MAX, Ordering::Relaxed); // starting
        if std::thread::Builder::new().spawn(hook_thread).is_err() {
            HOOK_TID.store(0, Ordering::Relaxed);
        }
    } else if !want && tid != 0 && tid != u32::MAX {
        unsafe {
            PostThreadMessageW(tid, WM_QUIT, 0, 0);
        }
    }
}

fn hook_thread() {
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, null_mut(), 0, 0, 0); // creates this thread's message queue
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_proc), GetModuleHandleW(null()), 0);
        if hook.is_null() {
            HOOK_TID.store(0, Ordering::Relaxed);
            return;
        }
        let tid = GetCurrentThreadId();
        HOOK_TID.store(tid, Ordering::Relaxed);
        if HOOK_WANTED.load(Ordering::Relaxed) {
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
        }
        UnhookWindowsHookEx(hook);
        for h in HELD.iter() {
            h.store(false, Ordering::Relaxed);
        }
        HOOK_TID.store(0, Ordering::Relaxed);
        if HOOK_WANTED.load(Ordering::Relaxed) {
            sync_remap(); // it was switched back on while this thread was stopping
        }
    }
}

fn scan_input(scan: u16, up: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if scan & 0x100 != 0 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: scan & 0xFF, dwFlags: flags, time: 0, dwExtraInfo: REMAP_MARK } },
    }
}

fn unicode_input(unit: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: REMAP_MARK,
            },
        },
    }
}

fn foreground_lang() -> u32 {
    unsafe {
        let w = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(w, null_mut());
        (GetKeyboardLayout(tid) as usize as u32) & 0x3FF
    }
}

/// Returns true when the key event was handled (and must not reach the program).
fn handle_remap_key(key: u16, down: bool) -> bool {
    let i = key as usize & 0x1FF;
    if !down {
        if HELD[i].swap(false, Ordering::Relaxed) {
            let to = HELD_TO[i].swap(0, Ordering::Relaxed);
            if to != 0 {
                send(&[scan_input(to, true)]);
            }
            return true;
        }
        return false;
    }
    let Ok(rules) = RULES.try_read() else { return false };
    if !rules.iter().any(|r| r.from == key) {
        return false;
    }
    let shift = is_down(VK_SHIFT as i32);
    let Some(rule) = remap::find_rule(&rules, foreground_lang(), key, shift) else { return false };
    match &rule.action {
        RAction::Key(to) => {
            HELD[i].store(true, Ordering::Relaxed);
            HELD_TO[i].store(*to, Ordering::Relaxed);
            send(&[scan_input(*to, false)]);
            true
        }
        RAction::Text(t) => {
            if is_down(VK_CONTROL as i32) || is_down(VK_MENU as i32) {
                return false; // keep shortcuts like Ctrl+<key> working
            }
            HELD[i].store(true, Ordering::Relaxed);
            HELD_TO[i].store(0, Ordering::Relaxed);
            let mut ev = Vec::new();
            for u in t.encode_utf16() {
                ev.push(unicode_input(u, false));
                ev.push(unicode_input(u, true));
            }
            send(&ev);
            true
        }
    }
}

unsafe extern "system" fn ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 {
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != REMAP_MARK && (k.flags & 0x10) == 0 {
            let w = wparam as u32;
            let down = w == WM_KEYDOWN || w == WM_SYSKEYDOWN;
            let up = w == WM_KEYUP_ || w == WM_SYSKEYUP_;
            if down || up {
                let key = (k.scanCode & 0xFF) as u16 | if k.flags & 1 != 0 { 0x100 } else { 0 };
                if handle_remap_key(key, down) {
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

// ----- editor window -----

static REMAP_HWND: AtomicUsize = AtomicUsize::new(0);
static REMAP_FONT: AtomicUsize = AtomicUsize::new(0);
static FROM_CODE: AtomicU32 = AtomicU32::new(0);
static TO_CODE: AtomicU32 = AtomicU32::new(0);

const R_ENABLE: usize = 4001;
const R_LIST: usize = 4002;
const R_LANG: usize = 4003;
const R_SHIFT: usize = 4004;
const R_FROM: usize = 4005;
const R_OUT_TEXT: usize = 4006;
const R_TEXT: usize = 4007;
const R_OUT_KEY: usize = 4008;
const R_TO: usize = 4009;
const R_SWAP: usize = 4010;
const R_ADD: usize = 4011;
const R_DEL: usize = 4012;
const CB_ADDSTRING_: u32 = 0x0143;
const CB_GETCURSEL_: u32 = 0x0147;
const CB_SETCURSEL_: u32 = 0x014E;

fn key_name(code: u16) -> String {
    let lparam = (((code & 0xFF) as i32) << 16) | (((code >> 8) & 1) as i32) << 24;
    let mut buf = [0u16; 64];
    let n = unsafe { GetKeyNameTextW(lparam, buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        format!("Key {:X}", code)
    }
}

fn describe_rule(r: &Rule) -> String {
    let lang = match r.lang {
        Lang::Any => t("All languages"),
        Lang::Arabic => t("Arabic"),
        Lang::English => t("English"),
    };
    let shift = match r.shift {
        ShiftReq::Any => "",
        ShiftReq::With => " + Shift",
        ShiftReq::Without => " (no Shift)",
    };
    let to = match &r.action {
        RAction::Text(x) => format!("{}  {}", t("types"), x),
        RAction::Key(k) => format!("{}  {}", t("acts as"), key_name(*k)),
    };
    format!("{}:  {}{}  {}", lang, key_name(r.from), shift, to)
}

fn refresh_rule_list(hwnd: HWND) {
    unsafe {
        let lb = GetDlgItem(hwnd, R_LIST as i32);
        SendMessageW(lb, LB_RESETCONTENT, 0, 0);
        for r in rules_copy() {
            let w = wide(&describe_rule(&r));
            SendMessageW(lb, LB_ADDSTRING, 0, w.as_ptr() as LPARAM);
        }
    }
}

fn combo_index(hwnd: HWND, id: usize) -> usize {
    let r = unsafe { SendMessageW(GetDlgItem(hwnd, id as i32), CB_GETCURSEL_, 0, 0) };
    if r < 0 {
        0
    } else {
        r as usize
    }
}

fn warn(hwnd: HWND, msg: &str) {
    let t = wide(&t(msg));
    let c = wide("Baddel");
    unsafe {
        MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING);
    }
}

fn add_rule(hwnd: HWND) {
    let from = FROM_CODE.load(Ordering::Relaxed) as u16;
    if from == 0 {
        warn(hwnd, "Click the first box and press the key you want to change.");
        return;
    }
    let lang = [Lang::Any, Lang::Arabic, Lang::English][combo_index(hwnd, R_LANG).min(2)];
    let shift = [ShiftReq::Any, ShiftReq::With, ShiftReq::Without][combo_index(hwnd, R_SHIFT).min(2)];
    let mut new_rules: Vec<Rule> = Vec::new();
    if checked(hwnd, R_OUT_TEXT) {
        let text = dlg_text(hwnd, R_TEXT);
        if text.is_empty() {
            warn(hwnd, "Type the text this key should produce (for example: @).");
            return;
        }
        new_rules.push(Rule { lang, shift, from, action: RAction::Text(text) });
    } else {
        let to = TO_CODE.load(Ordering::Relaxed) as u16;
        if to == 0 {
            warn(hwnd, "Click the second box and press the key it should act as.");
            return;
        }
        if to == from {
            warn(hwnd, "Pick two different keys.");
            return;
        }
        if checked(hwnd, R_SWAP) {
            new_rules.extend(remap::swap_rules(lang, from, to));
        } else {
            new_rules.push(Rule { lang, shift, from, action: RAction::Key(to) });
        }
    }
    change_rules(|rules| {
        for r in new_rules {
            remap::upsert(rules, r);
        }
    });
    if !settings().remap {
        update_settings(|s| s.remap = true);
        set_checked(hwnd, R_ENABLE, true);
        sync_remap();
    }
    refresh_rule_list(hwnd);
}

unsafe extern "system" fn scan_capture(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    which: usize,
) -> LRESULT {
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let code = (((lparam >> 16) & 0xFF) as u32) | ((((lparam >> 24) & 1) as u32) << 8);
            if code != 0 && wparam as u32 != 0x1B {
                if which == 1 {
                    FROM_CODE.store(code, Ordering::Relaxed);
                } else {
                    TO_CODE.store(code, Ordering::Relaxed);
                }
                let w = wide(&key_name(code as u16));
                SetWindowTextW(hwnd, w.as_ptr());
            }
            0
        }
        WM_CHAR | WM_SYSCHAR => 0,
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn remap_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            match id {
                R_ENABLE => {
                    let on = checked(hwnd, R_ENABLE);
                    update_settings(|s| s.remap = on);
                    sync_remap();
                }
                R_ADD => add_rule(hwnd),
                R_DEL => {
                    let r = SendMessageW(GetDlgItem(hwnd, R_LIST as i32), LB_GETCURSEL, 0, 0);
                    if r >= 0 {
                        change_rules(|rules| {
                            if (r as usize) < rules.len() {
                                rules.remove(r as usize);
                            }
                        });
                        refresh_rule_list(hwnd);
                    }
                }
                x if x == IDCANCEL as usize => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            REMAP_HWND.store(0, Ordering::Relaxed);
            let f = REMAP_FONT.swap(0, Ordering::Relaxed);
            if f != 0 {
                DeleteObject(f as _);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_remap() {
    let existing = REMAP_HWND.load(Ordering::Relaxed) as HWND;
    if !existing.is_null() {
        unsafe {
            SetForegroundWindow(existing);
        }
        return;
    }
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = wide("BaddelRemapWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(remap_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        wc.hbrBackground = GetSysColorBrush(COLOR_BTNFACE);
        wc.hIcon = LoadIconW(hinst, 1usize as *const u16);
        RegisterClassW(&wc);

        let dpi = GetDpiForSystem() as i32;
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rc = RECT { left: 0, top: 0, right: 500 * dpi / 96, bottom: 408 * dpi / 96 };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 3;
        let title = wide(&t("Baddel - Key remap"));
        let hwnd = CreateWindowExW(layout_ex(), class_name.as_ptr(), title.as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        REMAP_HWND.store(hwnd as usize, Ordering::Relaxed);
        FROM_CODE.store(0, Ordering::Relaxed);
        TO_CODE.store(0, Ordering::Relaxed);

        let face = wide("Segoe UI");
        let font = CreateFontW(-(9 * dpi / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) as usize;
        REMAP_FONT.store(font, Ordering::Relaxed);
        let ui = Ui { hwnd, font, dpi, ar: ar() };

        ui.check("Turn key remapping on", 16, 10, 300, R_ENABLE);
        ui.add("LISTBOX", "", LBS_NOTIFY as u32 | WS_VSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 12, 38, 476, 120, R_LIST);

        ui.add("BUTTON", "New rule", BS_GROUPBOX as u32, 0, 12, 166, 476, 196, 0);
        ui.label("Language:", 24, 192, 70, 20, 0);
        let lang = ui.add("COMBOBOX", "", 3 | WS_VSCROLL | WS_TABSTOP, 0, 98, 188, 130, 120, R_LANG);
        ui.label("Shift:", 250, 192, 50, 20, 0);
        let shift = ui.add("COMBOBOX", "", 3 | WS_VSCROLL | WS_TABSTOP, 0, 300, 188, 176, 120, R_SHIFT);
        for item in ["All languages", "Arabic only", "English only"] {
            let w = wide(&t(item));
            SendMessageW(lang, CB_ADDSTRING_, 0, w.as_ptr() as LPARAM);
        }
        for item in ["Shift or not", "Only with Shift", "Only without Shift"] {
            let w = wide(&t(item));
            SendMessageW(shift, CB_ADDSTRING_, 0, w.as_ptr() as LPARAM);
        }
        SendMessageW(lang, CB_SETCURSEL_, 0, 0);
        SendMessageW(shift, CB_SETCURSEL_, 0, 0);

        ui.label("When I press this key:", 24, 226, 170, 20, 0);
        let from = ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 200, 222, 150, 24, R_FROM);
        SetWindowSubclass(from, Some(scan_capture), 1, 1);
        ui.label("(click the box, then press the key)", 24, 248, 320, 18, 0);

        ui.radio("Type this text:", 24, 274, 160, R_OUT_TEXT, true);
        ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 200, 272, 150, 24, R_TEXT);
        ui.radio("Act as this key:", 24, 304, 160, R_OUT_KEY, false);
        let to = ui.add("EDIT", "", ES_AUTOHSCROLL as u32 | WS_TABSTOP, WS_EX_CLIENTEDGE, 200, 302, 150, 24, R_TO);
        SetWindowSubclass(to, Some(scan_capture), 2, 2);
        ui.check("Swap both ways", 362, 304, 120, R_SWAP);
        CheckRadioButton(hwnd, R_OUT_TEXT as i32, R_OUT_KEY as i32, R_OUT_TEXT as i32);

        ui.add("BUTTON", "Add rule", BS_DEFPUSHBUTTON as u32 | WS_TABSTOP, 0, 24, 330, 110, 26, R_ADD);
        ui.add("BUTTON", "Delete selected rule", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 12, 372, 160, 26, R_DEL);
        ui.add("BUTTON", "Close", BS_PUSHBUTTON as u32 | WS_TABSTOP, 0, 392, 372, 96, 26, IDCANCEL as usize);

        set_checked(hwnd, R_ENABLE, settings().remap);
        refresh_rule_list(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

pub fn run() {
    unsafe {
        // one copy only
        let name = wide("Baddel.SingleInstance.Mutex");
        let _mutex = CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() == 183 {
            return; // ERROR_ALREADY_EXISTS
        }

        let settings = load_settings();
        let snippets = load_snippets();
        *APP.lock().unwrap() = Some(App { settings, snippets, undo: None });

        // keep the Start with Windows entry pointing at the file that is running now
        if let Some(cmd) = startup_entry() {
            if !cmd.eq_ignore_ascii_case(&exe_command()) {
                set_startup(true);
            }
        }

        let hinst = GetModuleHandleW(null());
        let class_name = wide("BaddelHiddenWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassW(&wc);

        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);

        // a normal (never shown) window, because message-only windows miss "TaskbarCreated"
        let title = wide("Baddel");
        let hwnd = CreateWindowExW(0, class_name.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        *HWND_MAIN.lock().unwrap() = hwnd as usize;

        add_tray(hwnd);
        register_hotkey(hwnd);
        load_rules();
        sync_remap();
        SetTimer(hwnd, TIMER_LAYOUTS, 5000, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let mut handled = false;
            for h in [
                SETTINGS_HWND.load(Ordering::Relaxed),
                SNIPPETS_HWND.load(Ordering::Relaxed),
                REMAP_HWND.load(Ordering::Relaxed),
            ] {
                let dlg = h as HWND;
                if !dlg.is_null() && IsDialogMessageW(dlg, &msg) != 0 {
                    handled = true;
                    break;
                }
            }
            if handled {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let _ = DEFAULT_HOTKEY;
}
