use base64::Engine;
use libloading::Library;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    ffi::{c_char, c_void, CString},
    io::Cursor,
    sync::{Mutex, MutexGuard},
};

pub struct Bitmap {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
impl Bitmap {
    pub fn image(&self) -> Image {
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &self.pixels,
            self.width,
            self.height,
        ))
    }
    pub fn decode(bytes: &[u8], thumb: bool) -> Result<Self, String> {
        let decoded;
        let bytes = if let Some(src) = bytes.strip_prefix(b"data:image/jpeg;base64,") {
            decoded = base64::engine::general_purpose::STANDARD
                .decode(src)
                .map_err(|e| e.to_string())?;
            &decoded[..]
        } else {
            bytes
        };
        let mut reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(180 * 1024 * 1024);
        limits.max_image_width = Some(12000);
        limits.max_image_height = Some(24000);
        reader.limits(limits);
        let image = reader.decode().map_err(|e| e.to_string())?;
        let img = if thumb {
            image.thumbnail(252, 360)
        } else {
            image.thumbnail(2400, 6200)
        }
        .to_rgba8();
        Ok(Self {
            width: img.width(),
            height: img.height(),
            pixels: img.into_raw(),
        })
    }
}
type Ptr = *mut c_void;
type Call = unsafe extern "system" fn();
type Close = unsafe extern "system" fn(Ptr);
type Dimension = unsafe extern "system" fn(Ptr) -> f32;
type Render = unsafe extern "system" fn(Ptr, Ptr, i32, i32, i32, i32, i32, i32);
type Make = unsafe extern "system" fn(i32, i32, i32, Ptr, i32) -> Ptr;
static SINGLE: Mutex<()> = Mutex::new(());

// The C API holds a pointer into _data until CloseDocument. Keep the module and
// buffer alive for that entire time. All PDF calls run on a single worker.
pub struct Pdf {
    _module: Library,
    _data: Vec<u8>,
    _guard: MutexGuard<'static, ()>,
    doc: Ptr,
    close: Close,
    destroy: Call,
    open_page: unsafe extern "system" fn(Ptr, i32) -> Ptr,
    close_page: Close,
    text_open: unsafe extern "system" fn(Ptr) -> Ptr,
    text_count: unsafe extern "system" fn(Ptr) -> i32,
    text_char: unsafe extern "system" fn(Ptr, i32) -> u32,
    text_close: Close,
    width: Dimension,
    height: Dimension,
    alloc: Make,
    free: Close,
    render: Render,
    pub count: usize,
}
impl Pdf {
    pub fn open(data: Vec<u8>, pw: &str) -> Result<Self, String> {
        let guard = SINGLE.lock().map_err(|_| "PDFium")?;
        let pass = CString::new(pw).map_err(|_| "رمز نامعتبر")?;
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(if cfg!(windows) {
                "pdfium.dll"
            } else {
                "libpdfium.so"
            });
        unsafe {
            let module = Library::new(path)
                .map_err(|_| "برای باز کردن PDF، فایل pdfium.dll باید کنار برنامه باشد.")?;
            macro_rules! fun {
                ($n:literal,$t:ty) => {
                    *module.get::<$t>($n).map_err(|e| e.to_string())?
                };
            }
            let init = fun!(b"FPDF_InitLibrary", Call);
            let destroy = fun!(b"FPDF_DestroyLibrary", Call);
            let load = fun!(
                b"FPDF_LoadMemDocument64",
                unsafe extern "system" fn(*const u8, usize, *const c_char) -> Ptr
            );
            let last = fun!(
                b"FPDF_GetLastError",
                unsafe extern "system" fn() -> std::os::raw::c_ulong
            );
            let count = fun!(b"FPDF_GetPageCount", unsafe extern "system" fn(Ptr) -> i32);
            let close = fun!(b"FPDF_CloseDocument", Close);
            let open_page = fun!(b"FPDF_LoadPage", unsafe extern "system" fn(Ptr, i32) -> Ptr);
            let close_page = fun!(b"FPDF_ClosePage", Close);
            let width = fun!(b"FPDF_GetPageWidthF", Dimension);
            let height = fun!(b"FPDF_GetPageHeightF", Dimension);
            let alloc = fun!(b"FPDFBitmap_CreateEx", Make);
            let free = fun!(b"FPDFBitmap_Destroy", Close);
            let render = fun!(b"FPDF_RenderPageBitmap", Render);
            let text_open = fun!(b"FPDFText_LoadPage", unsafe extern "system" fn(Ptr) -> Ptr);
            let text_count = fun!(
                b"FPDFText_CountChars",
                unsafe extern "system" fn(Ptr) -> i32
            );
            let text_char = fun!(
                b"FPDFText_GetUnicode",
                unsafe extern "system" fn(Ptr, i32) -> u32
            );
            let text_close = fun!(b"FPDFText_ClosePage", Close);
            init();
            let doc = load(data.as_ptr(), data.len(), pass.as_ptr());
            if doc.is_null() {
                let code = last();
                destroy();
                return Err(if code == 4 {
                    "password"
                } else {
                    "فایل PDF باز نشد."
                }
                .into());
            }
            let n = count(doc);
            if !(1..=100000).contains(&n) {
                close(doc);
                destroy();
                return Err("تعداد صفحه‌های PDF مجاز نیست.".into());
            }
            Ok(Self {
                _module: module,
                _data: data,
                _guard: guard,
                doc,
                close,
                destroy,
                open_page,
                close_page,
                text_open,
                text_count,
                text_char,
                text_close,
                width,
                height,
                alloc,
                free,
                render,
                count: n as usize,
            })
        }
    }
    pub fn text(&self, num: usize) -> String {
        if num >= self.count {
            return String::new();
        }
        let mut content = String::new();
        // The text handle is borrowed from the page and must be closed first.
        unsafe {
            let page = (self.open_page)(self.doc, num as i32);
            if page.is_null() {
                return content;
            }
            let text = (self.text_open)(page);
            if !text.is_null() {
                let n = (self.text_count)(text).clamp(0, 300_000);
                for i in 0..n {
                    if let Some(c) =
                        char::from_u32((self.text_char)(text, i)).filter(|c| *c != '\0')
                    {
                        content.push(c)
                    }
                }
                (self.text_close)(text);
            }
            (self.close_page)(page);
        }
        content
    }
    pub fn draw(&self, num: usize) -> Result<Bitmap, String> {
        if num >= self.count {
            return Err("شمارهٔ صفحه نامعتبر است.".into());
        }
        unsafe {
            let page = (self.open_page)(self.doc, num as i32);
            if page.is_null() {
                return Err("خطای صفحه".into());
            }
            let (w, h) = ((self.width)(page), (self.height)(page));
            if !(w.is_finite() && h.is_finite() && w > 0. && h > 0.) {
                (self.close_page)(page);
                return Err("اندازهٔ صفحه نامعتبر است.".into());
            }
            let scale = (1760. / w).min(3300. / h);
            let width = (w * scale).round().clamp(1., 1760.) as i32;
            let height = (h * scale).round().clamp(1., 3300.) as i32;
            let mut pixels = vec![255u8; (width * height * 4) as usize];
            // BGRA buffer using FPDF_REVERSE_BYTE_ORDER for Slint RGBA.
            let bm = (self.alloc)(width, height, 4, pixels.as_mut_ptr().cast(), width * 4);
            if !bm.is_null() {
                (self.render)(bm, page, 0, 0, width, height, 0, 0x10 | 1);
                (self.free)(bm);
            }
            (self.close_page)(page);
            if bm.is_null() {
                return Err("حافظهٔ تصویر کافی نیست.".into());
            }
            Ok(Bitmap {
                pixels,
                width: width as u32,
                height: height as u32,
            })
        }
    }
}
impl Drop for Pdf {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.doc);
            (self.destroy)()
        }
    }
}
