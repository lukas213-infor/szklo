//! Ręczne deklaracje funkcji i stałych Win32.
//!
//! Zamiast ciągnąć duży crate `windows`, deklarujemy tylko to, czego używamy.
//! Dzięki temu widać dokładnie, z czego korzysta mod.

#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms, dead_code)]

use std::ffi::c_void;

pub type HWND = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HWINEVENTHOOK = *mut c_void;
pub type BOOL = i32;
pub type HRESULT = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

impl MSG {
    pub fn zero() -> Self {
        // SAFETY: MSG to zwykła struktura C, same zera są poprawną wartością.
        unsafe { std::mem::zeroed() }
    }
}

pub type WNDENUMPROC = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;
pub type WINEVENTPROC = unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32);

#[cfg_attr(windows, link(name = "user32"))]
extern "system" {
    pub fn FindWindowW(class: *const u16, name: *const u16) -> HWND;
    pub fn FindWindowExW(parent: HWND, after: HWND, class: *const u16, name: *const u16) -> HWND;
    pub fn EnumWindows(cb: WNDENUMPROC, lparam: LPARAM) -> BOOL;
    pub fn IsWindow(hwnd: HWND) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    pub fn GetForegroundWindow() -> HWND;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> isize;
    pub fn SetTimer(hwnd: HWND, id: usize, ms: u32, proc_: *const c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    pub fn RegisterHotKey(hwnd: HWND, id: i32, mods: u32, vk: u32) -> BOOL;
    pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL;
    pub fn SetWinEventHook(
        min: u32,
        max: u32,
        hmod: HMODULE,
        cb: WINEVENTPROC,
        pid: u32,
        tid: u32,
        flags: u32,
    ) -> HWINEVENTHOOK;
    pub fn UnhookWinEvent(hook: HWINEVENTHOOK) -> BOOL;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: u32) -> i32;
    pub fn SendNotifyMessageW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn PostMessageW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn PostQuitMessage(code: i32);
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HMODULE,
        param: *const c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn LoadIconW(instance: HMODULE, name: *const u16) -> HICON;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const u16) -> BOOL;
    pub fn TrackPopupMenu(
        menu: HMENU,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const c_void,
    ) -> BOOL;
    pub fn DestroyMenu(menu: HMENU) -> BOOL;
    pub fn GetCursorPos(p: *mut POINT) -> BOOL;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg_attr(windows, link(name = "user32"))]
extern "system" {
    pub fn GetWindowRect(hwnd: HWND, r: *mut RECT) -> BOOL;
    pub fn GetDpiForWindow(hwnd: HWND) -> u32;
    pub fn SetWindowRgn(hwnd: HWND, rgn: HRGN, redraw: BOOL) -> i32;
    pub fn GetWindowRgnBox(hwnd: HWND, r: *mut RECT) -> i32;
    pub fn SetProcessDpiAwarenessContext(ctx: isize) -> BOOL;
}

#[cfg_attr(windows, link(name = "gdi32"))]
extern "system" {
    pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN;
    pub fn DeleteObject(obj: *mut c_void) -> BOOL;
}

#[cfg_attr(windows, link(name = "comdlg32"))]
extern "system" {
    pub fn ChooseColorW(cc: *mut CHOOSECOLORW) -> BOOL;
}

pub type HRGN = *mut c_void;

#[repr(C)]
pub struct CHOOSECOLORW {
    pub lStructSize: u32,
    pub hwndOwner: HWND,
    pub hInstance: HWND,
    pub rgbResult: u32,
    pub lpCustColors: *mut u32,
    pub Flags: u32,
    pub lCustData: LPARAM,
    pub lpfnHook: *const c_void,
    pub lpTemplateName: *const u16,
}

pub const CC_RGBINIT: u32 = 0x01;
pub const CC_FULLOPEN: u32 = 0x02;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_POPUP: u32 = 0x0010;
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[cfg_attr(windows, link(name = "shell32"))]
extern "system" {
    pub fn Shell_NotifyIconW(message: u32, data: *mut NOTIFYICONDATAW) -> BOOL;
    pub fn ShellExecuteW(
        hwnd: HWND,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> HMODULE;
}

pub type HMENU = *mut c_void;
pub type HICON = *mut c_void;
pub type LRESULT = isize;
pub type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HMODULE,
    pub hIcon: HICON,
    pub hCursor: *mut c_void,
    pub hbrBackground: *mut c_void,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: u32,
    pub hWnd: HWND,
    pub uID: u32,
    pub uFlags: u32,
    pub uCallbackMessage: u32,
    pub hIcon: HICON,
    pub szTip: [u16; 128],
    pub dwState: u32,
    pub dwStateMask: u32,
    pub szInfo: [u16; 256],
    pub uVersion: u32,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: u32,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIF_MESSAGE: u32 = 0x01;
pub const NIF_ICON: u32 = 0x02;
pub const NIF_TIP: u32 = 0x04;
pub const NIF_INFO: u32 = 0x10;
pub const NIIF_INFO: u32 = 0x01;
pub const IDI_APPLICATION: usize = 32512;
pub const WM_NULL: u32 = 0x0000;
pub const WM_APP: u32 = 0x8000;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const MF_STRING: u32 = 0x0000;
pub const MF_GRAYED: u32 = 0x0001;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const TPM_NONOTIFY: u32 = 0x0080;
pub const TPM_RETURNCMD: u32 = 0x0100;
pub const SW_SHOWNORMAL: i32 = 1;
pub const WS_EX_TOOLWINDOW_U32: u32 = 0x0000_0080;

/// Kopiuje tekst do stałej tablicy UTF-16 (np. pola NOTIFYICONDATAW), ucinając nadmiar.
pub fn kopiuj_do<const N: usize>(cel: &mut [u16; N], tekst: &str) {
    let mut i = 0;
    for c in tekst.encode_utf16() {
        if i + 1 >= N {
            break;
        }
        cel[i] = c;
        i += 1;
    }
    cel[i] = 0;
}

#[cfg(all(test, target_pointer_width = "64"))]
mod testy {
    #[test]
    fn rozmiary_struktur_jak_w_windows_sdk() {
        assert_eq!(std::mem::size_of::<super::NOTIFYICONDATAW>(), 976);
        assert_eq!(std::mem::size_of::<super::WNDCLASSEXW>(), 80);
        assert_eq!(std::mem::size_of::<super::MSG>(), 48);
        assert_eq!(std::mem::size_of::<super::CHOOSECOLORW>(), 72);
    }
}

#[cfg_attr(windows, link(name = "dwmapi"))]
extern "system" {
    pub fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, data: *const c_void, size: u32) -> HRESULT;
}

#[cfg_attr(windows, link(name = "kernel32"))]
extern "system" {
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn GetProcAddress(module: HMODULE, name: *const u8) -> *const c_void;
    pub fn CreateMutexW(attrs: *const c_void, owner: BOOL, name: *const u16) -> HANDLE;
    pub fn GetLastError() -> u32;
    pub fn GetModuleHandleW(name: *const u16) -> HMODULE;
    pub fn GetCurrentProcessId() -> u32;
}

#[cfg_attr(windows, link(name = "user32"))]
extern "system" {
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
}

// --- Nieudokumentowane API do efektów paska zadań (to samo, czego używa TranslucentTB) ---

#[repr(C)]
pub struct AccentPolicy {
    pub accent_state: u32,
    pub accent_flags: u32,
    /// Kolor w formacie 0xAABBGGRR
    pub gradient_color: u32,
    pub animation_id: u32,
}

#[repr(C)]
pub struct WindowCompositionAttribData {
    pub attrib: u32,
    pub data: *mut c_void,
    pub size: usize,
}

pub type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

pub const WCA_ACCENT_POLICY: u32 = 19;
pub const ACCENT_DISABLED: u32 = 0;
pub const ACCENT_ENABLE_GRADIENT: u32 = 1;
pub const ACCENT_ENABLE_TRANSPARENTGRADIENT: u32 = 2;
pub const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
pub const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

// --- Atrybuty DWM (Windows 11) ---
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;
pub const DWMWA_CAPTION_COLOR: u32 = 35;
pub const DWMWA_TEXT_COLOR: u32 = 36;
pub const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
pub const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

// --- Style okien ---
pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;
pub const WS_CAPTION: isize = 0x00C0_0000;
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

// --- Komunikaty i zdarzenia ---
pub const WM_TIMER: u32 = 0x0113;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_DWMCOMPOSITIONCHANGED: u32 = 0x031E;

pub const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
pub const EVENT_OBJECT_SHOW: u32 = 0x8002;
pub const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
pub const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
pub const OBJID_WINDOW: i32 = 0;
pub const CHILDID_SELF: i32 = 0;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub const MB_OK: u32 = 0x0000;
pub const MB_ICONINFORMATION: u32 = 0x0040;
pub const MB_ICONWARNING: u32 = 0x0030;

pub const ERROR_ALREADY_EXISTS: u32 = 183;

/// Zamienia tekst Rusta na UTF-16 zakończony zerem (tego chce Win32).
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
