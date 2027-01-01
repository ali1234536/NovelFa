#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use novelfa::Library;
use percent_encoding::percent_decode_str;
use serde_json::Value;
use std::{sync::Mutex, thread, time::Instant};
struct Ready {
    db: Library,
    first: Option<Vec<u8>>,
}
type Boot = Result<Ready, String>;
struct Backend {
    pending: Option<thread::JoinHandle<Boot>>,
    ready: Option<Boot>,
}
impl Backend {
    fn get(&mut self) -> Result<&mut Ready, String> {
        if let Some(handle) = self.pending.take() {
            self.ready = Some(
                handle
                    .join()
                    .unwrap_or_else(|_| Err("خطا در راه‌اندازی کتابخانه".into())),
            );
        }
        self.ready
            .as_mut()
            .ok_or("کتابخانه آماده نیست.")?
            .as_mut()
            .map_err(|s| s.clone())
    }
}
struct Clock(Instant);
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager,
};

async fn execute(
    app: AppHandle,
    f: impl FnOnce(&mut Ready) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>>
        + Send
        + 'static,
) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Backend>>();
        let mut db = state
            .lock()
            .map_err(|_| "برنامه را دوباره باز کنید.".to_string())?;
        f(db.get()?).map(Response::new).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn action(app: AppHandle, req: Value) -> Result<Response, String> {
    if req["op"] == "painted" {
        return Ok(Response::new(
            app.state::<Clock>()
                .0
                .elapsed()
                .as_millis()
                .to_string()
                .into_bytes(),
        ));
    }
    execute(app, move |ready| {
        if let Some(snapshot) = ready.first.take() {
            if req["op"] == "start" {
                return Ok(snapshot);
            }
        }
        ready.db.run(req)
    })
    .await
}

#[tauri::command]
async fn import_book(app: AppHandle, request: Request<'_>) -> Result<Response, String> {
    let name = request
        .headers()
        .get("x-book")
        .and_then(|n| n.to_str().ok())
        .ok_or("نام فایل مشخص نیست.")?;
    let name = percent_decode_str(name).decode_utf8_lossy().into_owned();
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("خواندن فایل ممکن نشد.".into());
    };
    let data = bytes.clone();
    execute(app, move |ready| ready.db.add(&name, data)).await
}
fn main() {
    let clock = Clock(Instant::now());
    let app = tauri::Builder::default()
        .manage(clock)
        .invoke_handler(tauri::generate_handler![action, import_book])
        .build(tauri::generate_context!())
        .expect("NovelFa could not start");
    // Start the SQLite read before run() creates the WebView2 window.
    let path = app
        .path()
        .app_local_data_dir()
        .map(|p| p.join("library"))
        .map_err(|e| e.to_string());
    let pending = thread::spawn(move || {
        let mut db = Library::open(path?).map_err(|e| e.to_string())?;
        let first = db.start().ok();
        Ok(Ready { db, first })
    });
    app.manage(Mutex::new(Backend {
        pending: Some(pending),
        ready: None,
    }));
    app.run(|_, _| {});
}
