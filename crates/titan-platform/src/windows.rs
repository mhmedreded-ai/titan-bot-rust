use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, POINT};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorInfo, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId,
    LoadCursorW, CURSORINFO, HCURSOR, IDC_IBEAM,
};

use crate::{CursorTracker, OverlayHost, PlatformBackend, ScreenPoint, SelectionFilter, SelectionWatcher};

const CF_UNICODETEXT: u32 = 13;
const MAX_CLIPBOARD_BACKUP_BYTES: usize = 48 * 1024 * 1024;
const NO_COPY_CLASSES: [&str; 5] = [
    "ConsoleWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "mintty",
    "PuTTY",
    "VirtualConsoleClass",
];

#[derive(Debug, Default)]
pub struct WindowsPlatform;

impl OverlayHost for WindowsPlatform {
    fn backend(&self) -> PlatformBackend {
        PlatformBackend::Windows
    }
}

impl CursorTracker for WindowsPlatform {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        let mut pt = POINT { x: 0, y: 0 };
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            Some(ScreenPoint {
                x: pt.x as f64,
                y: pt.y as f64,
            })
        } else {
            None
        }
    }
}

pub struct WindowsSelectionWatcher {
    queue: Arc<Mutex<VecDeque<String>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl WindowsSelectionWatcher {
    pub fn new() -> Self {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let q_bg = Arc::clone(&queue);
        let stop_bg = Arc::clone(&stop);

        let worker = thread::Builder::new()
            .name("win-select-speak".into())
            .spawn(move || run_windows_watcher(q_bg, stop_bg))
            .ok();

        Self {
            queue,
            stop,
            worker,
        }
    }
}

impl Default for WindowsSelectionWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl SelectionWatcher for WindowsSelectionWatcher {
    fn poll_selected_text(&mut self) -> Option<String> {
        self.queue.lock().ok().and_then(|mut q| q.pop_front())
    }
}

impl Drop for WindowsSelectionWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn is_ibeam_cursor(ibeam_handle: HCURSOR) -> bool {
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        flags: 0,
        hCursor: std::ptr::null_mut(),
        ptScreenPos: POINT { x: 0, y: 0 },
    };
    let ok = unsafe { GetCursorInfo(&mut info) };
    ok != 0 && info.hCursor == ibeam_handle
}

fn open_clipboard_retry() -> bool {
    for _ in 0..6 {
        if unsafe { OpenClipboard(std::ptr::null_mut() as HWND) } != 0 {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn is_unsaveable_format(fmt: u32) -> bool {
    matches!(fmt, 2 | 3 | 9 | 14) || (0x80..=0x8F).contains(&fmt) || (0x200..0x400).contains(&fmt)
}

fn backup_clipboard() -> Option<Vec<(u32, Vec<u8>)>> {
    if !open_clipboard_retry() {
        return None;
    }
    let mut saved = Vec::new();
    let mut total = 0usize;
    let mut fmt = 0u32;

    loop {
        fmt = unsafe { EnumClipboardFormats(fmt) };
        if fmt == 0 {
            break;
        }
        if is_unsaveable_format(fmt) {
            continue;
        }
        let handle = unsafe { GetClipboardData(fmt) } as HGLOBAL;
        if handle.is_null() {
            continue;
        }
        let size = unsafe { GlobalSize(handle) };
        if size == 0 {
            continue;
        }
        total += size;
        if total > MAX_CLIPBOARD_BACKUP_BYTES {
            unsafe { CloseClipboard() };
            return None;
        }
        let ptr = unsafe { GlobalLock(handle) };
        if !ptr.is_null() {
            let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) };
            saved.push((fmt, slice.to_vec()));
            unsafe { GlobalUnlock(handle) };
        }
    }

    unsafe { CloseClipboard() };
    Some(saved)
}

fn restore_clipboard(saved: &[(u32, Vec<u8>)]) {
    if !open_clipboard_retry() {
        return;
    }
    unsafe { EmptyClipboard() };
    for (fmt, blob) in saved {
        let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, blob.len()) };
        if handle.is_null() {
            continue;
        }
        let ptr = unsafe { GlobalLock(handle) };
        if ptr.is_null() {
            unsafe { GlobalFree(handle) };
            continue;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(blob.as_ptr(), ptr as *mut u8, blob.len());
            GlobalUnlock(handle);
            if SetClipboardData(*fmt, handle as HANDLE).is_null() {
                GlobalFree(handle);
            }
        }
    }
    unsafe { CloseClipboard() };
}

fn read_clipboard_unicode() -> String {
    if !open_clipboard_retry() {
        return String::new();
    }
    let handle = unsafe { GetClipboardData(CF_UNICODETEXT) } as HGLOBAL;
    let out = if !handle.is_null() {
        let ptr = unsafe { GlobalLock(handle) } as *const u16;
        if !ptr.is_null() {
            let mut len = 0usize;
            unsafe {
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                s
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    unsafe { CloseClipboard() };
    out
}

fn send_ctrl_c() {
    let make_key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make_key(VK_CONTROL, false),
        make_key(0x43, false), // 'C'
        make_key(0x43, true),
        make_key(VK_CONTROL, true),
    ];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

fn foreground_allows_copy() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == unsafe { GetCurrentProcessId() } {
        return false;
    }
    let mut cls_buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32) };
    if len <= 0 {
        return true;
    }
    let cls_name = String::from_utf16_lossy(&cls_buf[..len as usize]);
    !NO_COPY_CLASSES.contains(&cls_name.as_str())
}

fn any_modifier_or_mouse_down() -> bool {
    let keys = [
        VK_LBUTTON as i32,
        VK_SHIFT as i32,
        VK_CONTROL as i32,
        VK_MENU as i32,
        VK_LWIN as i32,
        VK_RWIN as i32,
    ];
    keys.iter()
        .any(|&vk| unsafe { GetAsyncKeyState(vk) } < 0)
}

fn run_windows_watcher(queue: Arc<Mutex<VecDeque<String>>>, stop: Arc<AtomicBool>) {
    let ibeam = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_IBEAM) };
    let mut filter = SelectionFilter::default();

    let mut down = false;
    let mut down_pos = (0i32, 0i32);
    let mut down_ibeam = false;
    let mut up_time = Instant::now() - Duration::from_secs(10);
    let mut up_pos = (-99i32, -99i32);

    while !stop.load(Ordering::Relaxed) {
        let is_down = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } < 0;
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut pt) };

        if is_down && !down {
            down = true;
            down_pos = (pt.x, pt.y);
            down_ibeam = is_ibeam_cursor(ibeam);
        } else if down && !is_down {
            down = false;
            let now = Instant::now();
            let dragged = ((pt.x - down_pos.0) as f64).hypot((pt.y - down_pos.1) as f64) > 6.0;
            let dbl_ms = unsafe { GetDoubleClickTime() } as u128;
            let double = now.duration_since(up_time).as_millis() < dbl_ms
                && ((pt.x - up_pos.0) as f64).hypot((pt.y - up_pos.1) as f64) < 6.0;
            up_time = now;
            up_pos = (pt.x, pt.y);

            if (dragged || double) && down_ibeam {
                thread::sleep(Duration::from_millis(120));
                if !any_modifier_or_mouse_down() && foreground_allows_copy() {
                    if let Some(saved) = backup_clipboard() {
                        let before = unsafe { GetClipboardSequenceNumber() };
                        send_ctrl_c();
                        let mut changed = false;
                        for _ in 0..8 {
                            thread::sleep(Duration::from_millis(40));
                            if unsafe { GetClipboardSequenceNumber() } != before {
                                changed = true;
                                break;
                            }
                        }
                        let text = if changed {
                            read_clipboard_unicode()
                        } else {
                            String::new()
                        };
                        restore_clipboard(&saved);
                        if let Some(clean) = filter.accept(&text) {
                            if let Ok(mut guard) = queue.lock() {
                                if guard.len() >= 16 {
                                    guard.pop_front();
                                }
                                guard.push_back(clean);
                            }
                        }
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
}
