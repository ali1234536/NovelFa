use super::App;
use std::path::PathBuf;

#[cfg(windows)]
pub fn choose(ui: &App) -> Vec<PathBuf> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::ComponentHandle;
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buffer = vec![0u16; 65536];
    let filter:Vec<_>="Books (EPUB, PDF, TXT, DOCX, FB2, MD, CBZ, ZIP)\0*.epub;*.pdf;*.txt;*.text;*.docx;*.fb2;*.fbz;*.md;*.markdown;*.mdown;*.zip;*.cbz\0\0".encode_utf16().collect();
    let owner = ui.window().window_handle();
    let handle = match owner.window_handle().ok().map(|w| w.as_raw()) {
        Some(RawWindowHandle::Win32(h)) => h.hwnd.get() as *mut _,
        _ => std::ptr::null_mut(),
    };
    let mut opts = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: handle,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_ALLOWMULTISELECT
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_FILEMUSTEXIST,
        ..Default::default()
    };
    // Win32 writes only to the fixed-size UTF-16 buffer above.
    if unsafe { GetOpenFileNameW(&mut opts) } == 0 {
        return vec![];
    }
    let mut items = buffer
        .split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(OsString::from_wide(s)));
    let Some(first) = items.next() else {
        return vec![];
    };
    let files: Vec<_> = items.map(|name| first.join(name)).collect();
    if files.is_empty() {
        vec![first]
    } else {
        files
    }
}
#[cfg(not(windows))]
pub fn choose(_: &App) -> Vec<PathBuf> {
    vec![]
}

#[cfg(windows)]
pub fn today() -> String {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let t = unsafe {
        let mut t = SYSTEMTIME::default();
        GetLocalTime(&mut t);
        t
    };
    let wd = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.wDayOfWeek as usize];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][t.wMonth as usize - 1];
    format!("{wd} {month} {:02} {}", t.wDay, t.wYear)
}
#[cfg(not(windows))]
pub fn today() -> String {
    "test-day".into()
}

#[cfg(windows)]
pub fn focused(ui: &App) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::ComponentHandle;
    let handle = ui.window().window_handle();
    match handle.window_handle().ok().map(|h| h.as_raw()) {
        Some(RawWindowHandle::Win32(h)) => unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
                == h.hwnd.get() as *mut _
        },
        _ => false,
    }
}
#[cfg(not(windows))]
pub fn focused(_: &App) -> bool {
    true
}
