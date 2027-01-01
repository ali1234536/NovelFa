# ناول‌فا — کتاب‌خوان فارسی برای ویندوز

## دانلود Beta 4 — Native 0.4.0

- [دانلود نسخه نصبی ویندوز ۶۴ بیتی — ۱۰ مگابایت](https://github.com/ali1234536/NovelFa/releases/download/v0.4.0-beta.4/NovelFa-Native-0.4-Setup.exe)
- [دانلود نسخه بدون نصب ZIP — ۱۴ مگابایت](https://github.com/ali1234536/NovelFa/releases/download/v0.4.0-beta.4/NovelFa-Native-0.4-Win64.zip)
- [دانلود سورس کامل](https://github.com/ali1234536/NovelFa/releases/download/v0.4.0-beta.4/NovelFa-Native-0.4-Source.zip)

## قابلیت‌های جدید

| قابلیت | وضعیت |
|---|---|
| ورق زدن صفحه‌ای EPUB | ✅ |
| تنظیم فونت، فاصله خطوط و عرض متن | ✅ |
| جست‌وجوی متن PDF | ✅ |
| یادداشت‌گذاری روی نشانک‌ها | ✅ |
| نمودار هفتگی مطالعه | ✅ |
| ویرایش و حذف مجموعه‌ها | ✅ |
| بهینه‌سازی بارگذاری کتابخانه | ✅ |
| نصاب فارسی ویندوز | ✅ |

نسخه‌ی آماده‌ی ویندوز را از بخش [Releases](https://github.com/ali1234536/NovelFa/releases) دانلود کنید؛ فایل ZIP را استخراج و `NovelFa.exe` را اجرا کنید. راهنمای فارسی داخل فایل `راهنما.txt` است.


> **نسخه‌ی جدید Beta 4 (Native 0.4.0)** با معماری Rust + Slint در پوشه‌ی [`native/`](native/) است و فایل آماده‌ی ویندوزش در [Releases](https://github.com/ali1234536/NovelFa/releases) قرار دارد. کد زیر مربوط به Beta 2 است.

---

# NovelFa desktop beta 0.2.0-beta.2

Persian RTL desktop reading app with a Rust core, SQLite, Tauri 2, Svelte 5, TypeScript, and PDF.js. The supplied v28 logo, icon and Vazirmatn fonts are reused. The interface and native application are new. There is no C# runtime dependency. See راهنما.txt for the Persian user guide and beta limitations.

## Windows x64 build

Use a 64-bit Windows system with Node 22.12+ or Node 24, Rust 1.94 or newer (MSVC stable), Visual Studio C++ Build Tools with the Windows SDK, and an up-to-date Edge WebView2 Runtime. Run these commands from the folder containing package.json.

```powershell
npm ci
npm run check
npm run windows
```

The MSVC executable is src-tauri/target/release/novelfa.exe. WebView2Loader uses static linkage with MSVC. The prebuilt ZIP uses the GNU target and requires the adjacent WebView2Loader.dll. Always build the UI before building the desktop executable. The UI is embedded by Tauri, so there is no separate server or dev service at runtime. npm run check reports deprecation warnings for Svelte 5 compatibility syntax. Both dependency lock files are included.

## Cross compilation used for this beta

The release used Rust 1.94, MinGW-w64 GCC 14, MinGW binutils and Node 24. WebView2Loader.dll is the x64 redistributable from the webview2-com-sys version in Cargo.lock.

```sh
rustup target add x86_64-pc-windows-gnu
npm ci
npm run build
cd src-tauri
cargo build --locked --release --target x86_64-pc-windows-gnu
```

## Test coverage

On Linux with Chromium, Python 3 and ReportLab, from the source root after npm ci and npm run build

```sh
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --lib
cargo build --manifest-path src-tauri/Cargo.toml --locked --no-default-features --example probe
python3 tests/fixtures.py
node tests/smoke.mjs
cargo run --manifest-path src-tauri/Cargo.toml --locked --release --no-default-features --example catalog_bench
python3 tools/roadmap.py ../NovelFa-Roadmap.html
node tests/roadmap.mjs ../NovelFa-Roadmap.html
```

The test calls the same Rust library via the local probe process in place of native Tauri IPC. It uses a temporary SQLite library and a headless browser with the app CSP. An intentionally unsafe fixture tests removal of event handlers, scripts, embedded frames and external image sources. A blocked event-handler warning may appear in the Chromium log. No production data is needed. Set CHROME and PROBE to override the two executable paths. Sample EPUBs and art are already included, with optional regeneration via node tools/art.mjs then python3 tools/books.py.

The release is unsigned. The Windows shell, native IPC, WebView2 behavior, local voices, file download prompts and comparative Windows startup have not been tested on Windows. See docs/VALIDATION.md. This beta still lacks some v28 features. docs/plan.json is the Persian source of the offline roadmap.

## Data and upgrade model

The Windows application ID remains ir.novelfa.reader.beta so the first two betas share the library. Close beta 1 before starting beta 2. Copy the entire library directory first. The additive SQLite migration keeps the original books and preferences, adds a trigger-maintained catalog of summaries, and loads chapter metadata when a reader opens. The library worker starts before Tauri enters its event loop. Sample books are seeded in the Rust layer only for an uninitialized profile.

Reading is offline. Rust resolves OPF, NCX and HTML navigation, normalizes ZIP paths and reads archive resources on demand. Unpacked bundle paths are never used as output paths. Text document imports store decoded or extracted text under the digest of the input file. Keep the originals. Reading position, book preferences, marks, fonts, history, collections and cover cache use SQLite. The trash is recoverable until permanent deletion. Only one instance per profile is supported.

A complete local snapshot uses SQLite VACUUM INTO, quick_check and independent file copies. A completed backup is renamed into the backups directory. The Persian guide covers manual restore. JSON records export is a separate non-encrypted portable reading record format. Only records matching the SHA-256 of an active imported file can be merged, after review. The v28 reading_records.json file may contain only some books. The old novelfabak container is not imported.

The daily goal measures active window time. EPUB progress weights chapters equally and incorporates scroll position. DOCX/FB2 are text extraction only. ZIP archives may contain up to 250 supported documents and 192 MiB of expanded book data. File limit is 96 MiB. Large PDF reading uses a bounded IPC range command. The password callback only supplies the password to the local PDF.js loading task.
