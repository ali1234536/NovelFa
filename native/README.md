# ناول‌فا Beta 4 — Native 0.4.0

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

نسخه‌ی آماده‌ی ویندوز را از بخش [Releases](https://github.com/ali1234536/NovelFa/releases) دانلود کنید: نسخه‌ی نصبی با `NovelFa-Native-0.4-Setup.exe` یا نسخه‌ی ZIP که باید استخراج شود و `NovelFa-Native.exe` اجرا شود؛ هر دو فایل DLL باید کنار برنامه بمانند. راهنمای فارسی داخل فایل `README-FA.txt` است.

---

# NovelFa Native 0.4.0 preview 1

Persian desktop book reader for Windows x86-64. See README-FA.txt for usage, limitations and backup instructions. Beta 2 and this build share the same per-user library. Back up your data before testing and run one instance at a time.

## Design

* The main executable uses Slint, winit and a software renderer. The SQLite catalog starts on a worker while Slint initializes. Covers are decoded off the UI thread for the current 35-book shelf page. The native event loop can paint the window before the catalog is ready. Each cover replaces one model row. The About panel reports separate process-internal durations to window creation and shelf availability. External launch latency and first paint require a separate Windows measurement.
* The core uses the version 2 schema and book identifiers. Physical book files and the SQLite database stay under the same library directory. Group updates are transactional. Snapshots use SQLite VACUUM INTO and include book payloads. Settings and reading state preserve unrecognized fields on updates.
* Only the EPUB reader creates a Wry child WebView2 instance. The GNU binary links the small WebView2 loader at process start. A private protocol serves bundled code and size-limited chapter assets. The trusted shell sanitizes markup using DOMPurify and renders in a sandbox with scripting disabled. The native controller owns the archive, prefetch, search, navigation, bookmarks, notes and position. In paged mode the sandboxed document flows through single-viewport CSS columns. Its trusted parent handles page turns and sends a boundary event back to Rust. Use the scroll mode for layouts unsuited to columns. Dropping the reader releases the child view. WebView2 can retain its own subprocesses and disk caches.
* PDFium loads from the executable directory only when a PDF opens. The PDF stays on a single worker thread. Text requests for search are interleaved one page at a time with rendering. Search reads up to 300,000 characters per page, returning the first matching excerpt per page up to 250 pages. It does not perform OCR. CBZ pages and text formats use the native Slint viewer. Importing DOCX or FB2 retains the extracted text in the library. Keep the original files.

## Build

Use Rust 1.94, a Windows x64 target and the platform C toolchain for bundled SQLite and icon resources. This preview was cross-compiled on Linux with MinGW-w64. Install the x86_64-w64-mingw32 C compiler, linker and windres. Run from this directory.

    rustup target add x86_64-pc-windows-gnu
    cargo build --locked --release --target x86_64-pc-windows-gnu

Run the resulting novelfa-native.exe on Windows with the two x64 DLLs next to it. WebView2Loader.dll is from webview2-com-sys 0.39.1, x64 subdirectory in the Cargo registry. pdfium.dll is from the Windows amd64 wheel for pypdfium2 5.13.0, under pypdfium2_raw. The prebuilt archive contains both. Microsoft Edge WebView2 Runtime is required for EPUB. The release is unsigned.

Package the GNU build using Python 3.11+ with the release DLLs in a separate folder.

    python3 tools/package.py /path/to/dll-folder /path/to/NovelFa-Native-Win64.zip

To build the optional Farsi, per-user setup package use NSIS 3 with the Modern UI 2 headers. Use an absolute path to the folder containing the same two DLLs as the ZIP and run the command from the repository root.

    makensis -NOCD -DDLLDIR=/absolute/path/to/dll-folder tools/windows.nsi

The installer writes the program to the current user's local Programs directory, registers an uninstaller in HKCU and offers a desktop shortcut. It does not download WebView2. Uninstall removes packaged files and shortcuts, leaving the user profile and backups alone.

## Tests

    cargo test --release --locked -p novelfa-core --lib
    npm install
    npm test

The shell test expects Chromium at /usr/bin/chromium or CHROME, and provides mocked Wry IPC and resource routing. The Linux integration harness runs actual Slint components with a headless software buffer in a temporary profile. It can also exercise PDFium when libpdfium.so is next to the Linux binary and NF_TEST_PDF points to a PDF fixture. Optionally point NF_TEST_LOCKED_PDF to a local sample PDF protected with the test password sample-123.

    cargo build --release --locked --target x86_64-unknown-linux-gnu
    NF_TEST_CAPTURE=/tmp/novelfa-preview NF_TEST_PDF=/path/to/test.pdf target/x86_64-unknown-linux-gnu/release/novelfa-native

For release validation on Windows, measure time from a direct EXE launch to the first usable shelf and then to visible covers. Check a cold start, a warm start, scaling at 100 and 150 percent, file selection with Persian paths, opening and closing two EPUBs in sequence, changing chapters and resizing panels, restoring progress after restarting, and loading both ordinary and password-protected PDFs. Linux checks do not verify Windows event dispatch, native dialogs or the WebView2 bridge.

For repeatable PDF tests install reportlab in a Python environment and choose an unused temporary path for the sample folder. No user PDFs or existing library are needed.

    python3 tests/pdf_samples.py /tmp/novelfa-demo-pdfs
    NF_TEST_CAPTURE=/tmp/novelfa-preview NF_TEST_PDF=/tmp/novelfa-demo-pdfs/pages.pdf NF_TEST_LOCKED_PDF=/tmp/novelfa-demo-pdfs/protected.pdf target/x86_64-unknown-linux-gnu/release/novelfa-native

## Checks on the preview build

Seven core unit tests passed. The headless Linux Slint check used an isolated catalog, simulated pointer clicks, checked multi-file import and pagination, opened EPUB resources, saved text position and bookmarks, re-opened the book, rendered PDFs including a password-protected sample, and made a backup. The bundled EPUB shell passed its Chromium test with local fonts, CSS, SVG, image, footnote, selection, highlighting, resume and blocked external requests. The Windows PE and its DLL exports were inspected. The 0.4 tests also cover RTL/LTR pagination, reflow, notes, PDF text search and fitting, a leap-day boundary, and renaming and removing collections. The complete desktop process and the installer have yet to be run on Windows. This preview has no verified Windows latency, memory, frame rate or full C# parity claim.
