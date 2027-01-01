use super::{epub::Epub, App};
use serde_json::Value;
#[cfg(windows)]
use slint::ComponentHandle;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
};
#[cfg(windows)]
use wry::{
    dpi::{PhysicalPosition, PhysicalSize},
    Rect, WebContext, WebViewBuilder, WebViewBuilderExtWindows,
};

// The only place in the application that instantiates a browser.
// All of its state is dropped when a reader session ends.
pub struct View {
    #[cfg(windows)]
    inner: wry::WebView,
    #[cfg(windows)]
    _context: WebContext,
    #[cfg(windows)]
    rect: (u32, u32, u32),
    pub inbox: mpsc::Receiver<Value>,
    pub ready: bool,
}
#[cfg(windows)]
fn bounds(ui: &App) -> (u32, u32, u32) {
    let factor = ui.window().scale_factor();
    (
        (ui.get_page_width() * factor).round().max(1.) as u32,
        (ui.get_page_height() * factor).round().max(1.) as u32,
        (64. * factor).round() as u32,
    )
}
#[cfg(windows)]
fn rect((w, h, y): (u32, u32, u32)) -> Rect {
    Rect {
        position: PhysicalPosition::new(0, y as i32).into(),
        size: PhysicalSize::new(w, h).into(),
    }
}
#[cfg(windows)]
impl View {
    pub fn new(ui: &App, book: Arc<Epub>, dir: PathBuf) -> Result<Self, String> {
        use std::borrow::Cow;
        use wry::http::Response;
        let (tx, inbox) = mpsc::channel();
        let r = bounds(ui);
        let mut context = WebContext::new(Some(dir));
        let inner = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(rect(r))
            .with_devtools(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(false)
            .with_back_forward_navigation_gestures(false)
            .with_navigation_handler(|uri| {
                matches!(
                    uri.as_str(),
                    "http://nfbook.localhost/" | "nfbook://localhost/" | "about:blank"
                )
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_background_color((21, 20, 33, 255))
            .with_custom_protocol("nfbook".into(), move |_, req| {
                let path = req.uri().path();
                let (mime, bytes): (&str, Cow<'static, [u8]>) = match path {
                    "/" => (
                        "text/html; charset=utf-8",
                        Cow::Borrowed(include_bytes!("../ui/reader.html")),
                    ),
                    "/reader.js" => (
                        "text/javascript; charset=utf-8",
                        Cow::Borrowed(include_bytes!("../ui/reader.js")),
                    ),
                    "/purify.js" => (
                        "text/javascript; charset=utf-8",
                        Cow::Borrowed(include_bytes!("../assets/purify.min.js")),
                    ),
                    "/v.ttf" => (
                        "font/ttf",
                        Cow::Borrowed(include_bytes!("../assets/Vazirmatn-Regular.ttf")),
                    ),
                    _ => match book.resource(path) {
                        Some((mime, data)) => (mime, Cow::Owned(data)),
                        None => {
                            return Response::builder()
                                .status(404)
                                .body(Cow::Borrowed(&[][..]))
                                .unwrap()
                        }
                    },
                };
                let mut reply = Response::builder()
                    .header("Content-Type", mime)
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Cache-Control", "no-store");
                if path.starts_with("/files/") {
                    reply = reply.header(
                        "Content-Security-Policy",
                        "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox",
                    );
                }
                reply.body(bytes).unwrap()
            })
            .with_ipc_handler(move |request| {
                if request.body().len() <= 16000 {
                    if let Ok(data) = serde_json::from_str::<Value>(request.body()) {
                        let _ = tx.send(data);
                    }
                }
            })
            .with_url("nfbook://localhost/")
            .build_as_child(&ui.window().window_handle())
            .map_err(|e| format!("WebView2 · {e}"))?;
        Ok(Self {
            inner,
            _context: context,
            rect: r,
            inbox,
            ready: false,
        })
    }
    pub fn resize(&mut self, ui: &App) {
        let r = bounds(ui);
        if r != self.rect && self.inner.set_bounds(rect(r)).is_ok() {
            self.rect = r
        }
    }
    pub fn send(&self, method: &'static str, data: &Value) -> Result<(), String> {
        if !self.ready {
            return Ok(());
        }
        self.inner
            .evaluate_script(&format!("window.reader.{method}({data});"))
            .map_err(|e| e.to_string())
    }
}
#[cfg(not(windows))]
impl View {
    pub fn new(_: &App, _: Arc<Epub>, _: PathBuf) -> Result<Self, String> {
        Err("WebView2 در نسخهٔ ویندوز در دسترس است.".into())
    }
    pub fn resize(&mut self, _: &App) {}
    pub fn send(&self, _: &'static str, _: &Value) -> Result<(), String> {
        Ok(())
    }
}
