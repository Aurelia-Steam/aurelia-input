//! Tray icon and mode popups, Windows.
//!
//! Icon: notification area (Shell_NotifyIcon).
//! Popups: its balloon, shown as a toast.
//! Own thread: a hidden window pumps messages.

use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON,
    NIIF_NOSOUND, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetMessageW, GetSystemMetrics, HICON, ICONINFO, MF_BYCOMMAND, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SM_CXSMICON, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_NULL, WNDCLASSW,
};

use crate::mode::Mode;
use crate::settings::Popup;
pub use crate::tray_common::{APP_NAME, Request, controller_status, popup_text};

/// Logo pixmaps; see tools/tray_icons.sh.
const LOGOS: [(usize, &[u8]); 4] = [
    (22, include_bytes!("../assets/tray/logo_22.rgba")),
    (32, include_bytes!("../assets/tray/logo_32.rgba")),
    (48, include_bytes!("../assets/tray/logo_48.rgba")),
    (64, include_bytes!("../assets/tray/logo_64.rgba")),
];

/// Icon clicks come as this.
const WM_TRAY: u32 = WM_APP + 1;
/// Updates are queued; this wakes us.
const WM_UPDATE: u32 = WM_APP + 2;
/// Our one icon.
const ICON_ID: u32 = 1;
/// Enter on the icon: NIN_SELECT | NINF_KEY.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// Menu command ids.
const CMD_QUIT: u32 = 1;
const CMD_MODE: u32 = 100;

/// RGBA rows to Windows BGRA.
pub fn rgba_to_bgra(rgba: &[u8], size: usize, upside_down: bool) -> Vec<u8> {
    let row = size * 4;
    let mut out = Vec::with_capacity(rgba.len());
    let mut emit = |line: &[u8]| {
        for &[r, g, b, a] in line.as_chunks::<4>().0 {
            out.extend_from_slice(&[b, g, r, a]);
        }
    };
    if upside_down {
        rgba.chunks_exact(row).rev().for_each(&mut emit);
    } else {
        rgba.chunks_exact(row).for_each(&mut emit);
    }
    out
}

/// Smallest logo at least this big.
pub fn logo_for(px: usize) -> (usize, &'static [u8]) {
    LOGOS
        .iter()
        .copied()
        .find(|&(size, _)| size >= px)
        .unwrap_or(LOGOS[LOGOS.len() - 1])
}

/// Copy text into a fixed buffer.
fn fill(dst: &mut [u16], text: &str) {
    let max = dst.len() - 1;
    let mut n = 0;
    for unit in text.encode_utf16().take(max) {
        dst[n] = unit;
        n += 1;
    }
    dst[n] = 0;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Aurelia logo; desktop mode flips it.
fn make_icon(mode: Mode) -> HICON {
    // SAFETY: plain metric query.
    let want = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as usize;
    let (size, rgba) = logo_for(want);
    let bgra = rgba_to_bgra(rgba, size, mode == Mode::Desktop);
    // SAFETY: header filled; bits sized to it.
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            // Negative: top-down rows.
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let dc = GetDC(std::ptr::null_mut());
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        ReleaseDC(std::ptr::null_mut(), dc);
        if color.is_null() || bits.is_null() {
            return std::ptr::null_mut();
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());
        // Alpha does the work; mask unused.
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, std::ptr::null());
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        });
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

/// Daemon to tray thread.
enum Update {
    Mode(Mode),
    Controllers(Vec<String>),
    Detail(Option<String>),
    Popup(Mode),
    Quit,
}

/// Lives on the tray thread.
struct State {
    hwnd: HWND,
    mode: Mode,
    controllers: Vec<String>,
    detail: Option<String>,
    icon: HICON,
    updates: Receiver<Update>,
    requests: Sender<Request>,
    /// Explorer restarted: add again.
    taskbar_created: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

impl State {
    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: plain data; zero is valid.
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = ICON_ID;
        d
    }

    fn tip(&self) -> String {
        format!(
            "{APP_NAME}: {} mode\n{}",
            self.mode.label(),
            controller_status(&self.controllers)
        )
    }

    /// Show the icon.
    fn add(&self) {
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = self.icon;
        fill(&mut d.szTip, &self.tip());
        // SAFETY: d fully set up.
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &d);
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }

    /// Refresh icon and tooltip.
    fn modify(&self) {
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.hIcon = self.icon;
        fill(&mut d.szTip, &self.tip());
        // SAFETY: d fully set up.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }

    /// Mode popup; replaces the last.
    fn popup(&self, mode: Mode) {
        let mut d = self.data();
        // Realtime: drop it if it can't show now.
        d.uFlags = NIF_INFO | NIF_REALTIME;
        fill(&mut d.szInfoTitle, &popup_text(mode));
        fill(&mut d.szInfo, &controller_status(&self.controllers));
        d.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_NOSOUND;
        d.hBalloonIcon = self.icon;
        // SAFETY: d fully set up.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        let old = std::mem::replace(&mut self.icon, make_icon(mode));
        self.modify();
        if !old.is_null() {
            // SAFETY: we created it.
            unsafe { DestroyIcon(old) };
        }
    }

    /// Apply queued updates.
    fn drain(&mut self) {
        while let Ok(update) = self.updates.try_recv() {
            match update {
                Update::Mode(mode) => self.set_mode(mode),
                Update::Controllers(names) => {
                    self.controllers = names;
                    self.modify();
                }
                Update::Detail(detail) => self.detail = detail,
                Update::Popup(mode) => self.popup(mode),
                Update::Quit => {
                    // SAFETY: our window.
                    unsafe { DestroyWindow(self.hwnd) };
                    return;
                }
            }
        }
    }

    /// Right or left click menu.
    fn menu(&self) {
        // SAFETY: menu built, shown, destroyed here.
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let item = |flags, id: u32, text: &str| {
                let text = wide(text);
                AppendMenuW(menu, flags, id as usize, text.as_ptr());
            };
            item(
                MF_STRING | MF_GRAYED,
                0,
                &controller_status(&self.controllers),
            );
            if let Some(detail) = &self.detail {
                item(MF_STRING | MF_GRAYED, 0, detail);
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            for (i, mode) in Mode::ALL.iter().enumerate() {
                item(
                    MF_STRING,
                    CMD_MODE + i as u32,
                    &format!("{} mode", mode.label()),
                );
            }
            let last = CMD_MODE + Mode::ALL.len() as u32 - 1;
            if let Some(at) = Mode::ALL.iter().position(|&m| m == self.mode) {
                CheckMenuRadioItem(menu, CMD_MODE, last, CMD_MODE + at as u32, MF_BYCOMMAND);
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            item(MF_STRING, CMD_QUIT, "Quit");
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            // Else the menu won't close.
            SetForegroundWindow(self.hwnd);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let cmd =
                TrackPopupMenu(menu, flags, at.x, at.y, 0, self.hwnd, std::ptr::null()) as u32;
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            let request = match cmd {
                CMD_QUIT => Some(Request::Quit),
                c if (CMD_MODE..=last).contains(&c) => {
                    Some(Request::SetMode(Mode::ALL[(c - CMD_MODE) as usize]))
                }
                _ => None,
            };
            if let Some(r) = request {
                let _ = self.requests.send(r);
            }
        }
    }

    fn remove(&mut self) {
        let d = self.data();
        // SAFETY: d names our icon.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
        self.icon = std::ptr::null_mut();
    }
}

/// Runs f on the thread's state.
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_UPDATE => {
            with_state(State::drain);
            0
        }
        WM_TRAY => {
            // Version 4: event in low word.
            let event = (lparam & 0xffff) as u32;
            if matches!(event, WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT) {
                with_state(|s| s.menu());
            }
            0
        }
        WM_DESTROY => {
            with_state(State::remove);
            // SAFETY: ends this thread's loop.
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            if with_state(|s| s.taskbar_created == msg) == Some(true) {
                with_state(|s| s.add());
                return 0;
            }
            // SAFETY: default handling.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

/// Window, icon, then the message loop.
fn run(
    mode: Mode,
    updates: Receiver<Update>,
    requests: Sender<Request>,
    ready: Sender<Result<usize, String>>,
) {
    let class = wide("AureliaInputTray");
    // SAFETY: class and window set up once.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = wide(APP_NAME);
        // Hidden top-level: gets TaskbarCreated.
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        let _ = ready.send(Err(format!(
            "tray window: {}",
            std::io::Error::last_os_error()
        )));
        return;
    }
    let taskbar = wide("TaskbarCreated");
    let state = State {
        hwnd,
        mode,
        controllers: Vec::new(),
        detail: None,
        icon: make_icon(mode),
        updates,
        requests,
        // SAFETY: NUL-terminated name.
        taskbar_created: unsafe { RegisterWindowMessageW(taskbar.as_ptr()) },
    };
    state.add();
    STATE.with(|s| *s.borrow_mut() = Some(state));
    let _ = ready.send(Ok(hwnd as usize));
    // SAFETY: standard message loop.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    STATE.with(|s| s.borrow_mut().take());
}

/// Live tray icon; removed on drop.
pub struct Tray {
    hwnd: usize,
    updates: Sender<Update>,
    requests: Receiver<Request>,
    popup: Popup,
    controllers: Vec<String>,
    thread: Option<JoinHandle<()>>,
}

impl Tray {
    /// Show the icon; no popup yet.
    pub fn spawn(mode: Mode) -> Result<Self, String> {
        let (updates, queue) = mpsc::channel();
        let (sender, requests) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("tray".into())
            .spawn(move || run(mode, queue, sender, ready))
            .map_err(|e| format!("tray thread: {e}"))?;
        let hwnd = started
            .recv()
            .map_err(|_| "tray thread ended".to_string())??;
        Ok(Self {
            hwnd,
            updates,
            requests,
            popup: Popup::default(),
            controllers: Vec::new(),
            thread: Some(thread),
        })
    }

    fn send(&self, update: Update) {
        if self.updates.send(update).is_ok() {
            // SAFETY: window lives until Quit.
            unsafe { PostMessageW(self.hwnd as HWND, WM_UPDATE, 0, 0) };
        }
    }

    /// Update icon and show popup.
    pub fn set_mode(&self, mode: Mode) {
        self.send(Update::Mode(mode));
        if self.popup.enabled {
            self.send(Update::Popup(mode));
        }
    }

    /// Popup settings from settings.
    ///
    /// Windows picks the toast's duration.
    pub fn set_popup(&mut self, popup: Popup) {
        self.popup = popup;
    }

    /// Extra menu line, e.g. layout.
    pub fn set_detail(&self, detail: Option<String>) {
        self.send(Update::Detail(detail));
    }

    /// Update names when they change.
    pub fn set_controllers(&mut self, names: Vec<String>) {
        if names != self.controllers {
            self.controllers = names.clone();
            self.send(Update::Controllers(names));
        }
    }

    /// Menu clicks since last call.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.send(Update::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
#[path = "tray_windows/tests.rs"]
mod tests;
