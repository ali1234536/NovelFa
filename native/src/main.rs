#![cfg_attr(windows, windows_subsystem = "windows")]
mod epub;
mod library;
mod media;
mod platform;
#[cfg(not(windows))]
mod preview;
mod reading;
mod view;
use library::{startup, Desktop};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
slint::slint! {export {App, Card, Item} from "../ui/main.slint";}
type Reply<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn rows<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn fa(i: impl ToString) -> String {
    i.to_string()
        .chars()
        .map(|c| {
            c.to_digit(10)
                .map_or(c, |n| char::from_u32(0x6f0 + n).unwrap())
        })
        .collect()
}
fn data_dir() -> Reply<PathBuf> {
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA").ok_or("پوشهٔ داده‌های ویندوز پیدا نشد.")?;
    #[cfg(not(windows))]
    let root =
        std::env::temp_dir().join(format!("nf-native-test-{}-{}", std::process::id(), now()));
    Ok(PathBuf::from(root)
        .join("ir.novelfa.reader.beta")
        .join("library"))
}
fn startup_error(text: &str) {
    #[cfg(windows)]
    unsafe {
        let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            windows_sys::core::w!("NovelFa Native"),
            0x10,
        );
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}
fn run() -> Reply<()> {
    let begun = Instant::now();
    let dir = data_dir()?;
    #[cfg(not(windows))]
    if let Some(path) = std::env::var_os("NF_TEST_CAPTURE") {
        return preview::test(dir, PathBuf::from(path));
    }
    // Keep a second Native process from overwriting a live session's state.
    // Beta 2 predates the lock and must be closed separately.
    std::fs::create_dir_all(&dir).map_err(err)?;
    let guard = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".native-session"))
        .map_err(err)?;
    guard
        .try_lock()
        .map_err(|_| "کتابخانه در پنجرهٔ دیگری باز است یا امکان قفل کردن آن وجود ندارد.")?;
    let store = dir.clone();
    let boot = std::thread::spawn(move || startup(store));
    let ui = App::new().map_err(err)?;
    let (db, data) = boot.join().map_err(|_| "راه‌اندازی کتابخانه ممکن نشد.")??;
    let mut app = Desktop::new(&ui, dir, db, data);
    app.list(&ui);
    let state = Rc::new(RefCell::new(app));
    let weak = ui.as_weak();
    let handler = Rc::clone(&state);
    ui.on_action(move |code, arg| {
        let Some(window) = weak.upgrade() else { return };
        let Ok(mut s) = handler.try_borrow_mut() else {
            return;
        };
        if let Err(msg) = s.action(&window, code.as_str(), arg.as_str()) {
            s.message(&window, msg)
        }
    });
    let clock = Timer::default();
    let weak = ui.as_weak();
    let updater = Rc::clone(&state);
    clock.start(TimerMode::Repeated, Duration::from_millis(36), move || {
        let Some(window) = weak.upgrade() else { return };
        let Ok(mut s) = updater.try_borrow_mut() else {
            return;
        };
        if let Err(msg) = s.poll(&window) {
            s.message(&window, msg)
        }
    });
    ui.show().map_err(err)?;
    ui.set_timing(
        format!(
            "آماده شدن مدل و پنجره   {} میلی‌ثانیه",
            fa(begun.elapsed().as_millis())
        )
        .into(),
    );
    let paths: Vec<_> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();
    if !paths.is_empty() {
        state.borrow_mut().import(&ui, paths)
    }
    slint::run_event_loop().map_err(err)?;
    clock.stop();
    let result = state.borrow_mut().leave(&ui);
    result
}
fn main() {
    if let Err(e) = run() {
        startup_error(&e)
    }
}
