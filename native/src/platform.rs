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

// Use local calendar dates just like Date.toDateString() in Beta 2.
// Subtract calendar days, not 86400-second intervals across clock changes.
fn local_date() -> (u16, usize, u16, usize) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
        let mut t = SYSTEMTIME::default();
        unsafe {
            GetLocalTime(&mut t);
        }
        (t.wYear, t.wMonth as usize, t.wDay, t.wDayOfWeek as usize)
    }
    #[cfg(not(windows))]
    {
        (2024, 3, 1, 5)
    }
}
fn day_key((year, month, day, weekday): (u16, usize, u16, usize)) -> String {
    let wd = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][weekday];
    let mon = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][month - 1];
    format!("{wd} {mon} {day:02} {year}")
}
pub fn today() -> String {
    day_key(local_date())
}
pub fn week() -> Vec<(String, &'static str)> {
    let (mut y, mut m, mut d, mut w) = local_date();
    let mut days = vec![];
    for i in 0..7 {
        let label = if i == 0 {
            "امروز"
        } else {
            ["ی‌", "د", "س", "چ", "پ", "ج", "ش"][w]
        };
        days.push((day_key((y, m, d, w)), label));
        w = (w + 6) % 7;
        if d > 1 {
            d -= 1;
        } else {
            if m == 1 {
                m = 12;
                y -= 1;
            } else {
                m -= 1;
            }
            let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
            d = [
                31,
                if leap { 29 } else { 28 },
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ][m - 1];
        }
    }
    days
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
