// Linux-only harness for rendering and testing the actual Slint components
// without a display server. Never linked into the Windows executable.
use super::*;
use slint::{
    platform::{
        self as backend,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
    Model, PhysicalSize,
};
struct Test(Rc<MinimalSoftwareWindow>);
impl backend::Platform for Test {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn backend::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(window: &MinimalSoftwareWindow, path: PathBuf, w: u32, h: u32) -> Reply<()> {
    backend::update_timers_and_animations();
    window.request_redraw();
    let mut buf = vec![slint::Rgb8Pixel::default(); (w * h) as usize];
    assert!(window.draw_if_needed(|renderer| {
        renderer.render(&mut buf, w as usize);
    }));
    let rgb: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::save_buffer(&path, &rgb, w, h, image::ColorType::Rgb8).map_err(err)
}
pub fn test(dir: PathBuf, out: PathBuf) -> Reply<()> {
    std::fs::create_dir_all(&out).map_err(err)?;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    backend::set_platform(Box::new(Test(window.clone()))).map_err(err)?;
    let ui = App::new().map_err(err)?;
    let (db, mut data) = startup(dir.clone())?;
    let week = super::platform::week();
    assert_eq!(week[1].0, "Thu Feb 29 2024");
    for (i, minutes) in [18, 23, 11, 37, 7, 19, 25].iter().enumerate() {
        data["prefs"]["history"][&week[i].0] = serde_json::json!(minutes * 60);
    }
    data["prefs"]["date"] = serde_json::json!(week[0].0);
    data["prefs"]["seconds"] = serde_json::json!(18 * 60);
    data["prefs"]["lifetime"] = serde_json::json!(140 * 60);

    let mut app = Desktop::new(&ui, dir.clone(), db, data);
    app.list(&ui);
    window.set_size(PhysicalSize::new(1240, 800));
    ui.show().map_err(err)?;
    for _ in 0..100 {
        app.poll(&ui)?;
        if ui.get_cards().iter().all(|b| b.has_cover) {
            break;
        };
        std::thread::sleep(Duration::from_millis(30))
    }
    assert_eq!(ui.get_cards().row_count(), 5);
    assert!(ui.get_cards().iter().all(|b| b.has_cover));
    render(&window, out.join("library.png"), 1240, 800)?;
    let id = ui.get_hero().key.to_string();
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let log = clicks.clone();
    ui.on_action(move |op, arg| log.borrow_mut().push((op.to_string(), arg.to_string())));
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        let button = backend::PointerEventButton::Left;
        window.dispatch_event(backend::WindowEvent::PointerPressed { position, button });
        window.dispatch_event(backend::WindowEvent::PointerReleased { position, button });
    };
    click(109., 47.);
    click(211., 48.);
    click(899., 500.);
    click(823., 430.);
    assert_eq!(
        *clicks.borrow(),
        vec![
            ("add".into(), String::new()),
            ("theme".into(), String::new()),
            ("open".into(), id.clone()),
            ("fav".into(), id.clone())
        ]
    );
    println!("PASS pointer hit tests for import, theme, open and favorite");
    app.action(&ui, "stats", "")?;
    assert_eq!(ui.get_week().row_count(), 7);
    assert_eq!(ui.get_week().row_data(1).unwrap().minutes.as_str(), "۲۳");
    assert!(ui.get_week().row_data(1).unwrap().reached);
    render(&window, out.join("stats.png"), 1240, 800)?;
    app.action(&ui, "dismiss", "")?;
    app.action(&ui, "more", &id)?;
    render(&window, out.join("actions.png"), 1240, 800)?;
    app.action(&ui, "dismiss", "")?;
    app.action(&ui, "settings", "")?;
    render(&window, out.join("settings.png"), 1240, 800)?;
    app.action(&ui, "dismiss", "")?;
    app.action(&ui, "query", "هیچ‌نتیجه‌ای‌نیست")?;
    assert_eq!(ui.get_cards().row_count(), 0);
    app.action(&ui, "query", "")?;
    app.action(&ui, "fav", &id)?;
    app.action(&ui, "filter", "fav")?;
    assert_eq!(ui.get_cards().row_count(), 1);
    app.action(&ui, "group", &id)?;
    app.action(&ui, "newgroup", "داستان")?;
    app.action(&ui, "filter", "g:داستان")?;
    assert_eq!(ui.get_cards().row_count(), 1);
    app.action(&ui, "editgroup", "")?;
    assert!(app.action(&ui, "renamegroup", " ").is_err());
    app.action(&ui, "renamegroup", "داستان کوتاه")?;
    assert_eq!(ui.get_cards().row_count(), 1);
    assert_eq!(ui.get_heading().as_str(), "داستان کوتاه");
    app.action(&ui, "trash", &id)?;
    assert_eq!(ui.get_cards().row_count(), 0);
    app.action(&ui, "filter", "trash")?;
    app.action(&ui, "trash", &id)?;
    app.action(&ui, "filter", "g:داستان کوتاه")?;
    assert_eq!(ui.get_cards().row_count(), 1);
    app.action(&ui, "editgroup", "")?;
    ui.set_modal("drop-group".into());
    app.action(&ui, "dropgroup", "")?;
    assert_eq!(ui.get_groups().row_count(), 0);
    assert_eq!(ui.get_cards().row_count(), 5);
    println!("PASS seven-day statistics, leap day, group rename and safe removal");
    let details = library::command(&mut app.db, serde_json::json!({"op":"details","id":id}))?;
    let container = epub::Epub::open(&dir.join(format!("{id}.book")), &details)?;
    assert!(container.page(0)?["html"].as_str().unwrap().len() > 10);
    assert!(container.resource("/files/../../shelf.sqlite").is_none());
    assert!(container.resource("/files/%2e%2e/test.jpg").is_none());
    assert!(container.resource("/files/chapter.xhtml").is_none());
    assert!(container
        .resource(&format!("/files/{}", details["cover"].as_str().unwrap()))
        .is_some());
    assert!(epub::normalize("يك كتاب").contains("یک کتاب"));
    app.action(&ui, "theme", "")?;
    for _ in 0..100 {
        app.poll(&ui)?;
        if ui.get_cards().iter().all(|b| b.has_cover) {
            break;
        }
        std::thread::sleep(Duration::from_millis(25))
    }
    ui.set_status("".into());
    window.set_size(PhysicalSize::new(900, 625));
    render(&window, out.join("compact.png"), 900, 625)?;
    app.action(&ui, "theme", "")?;
    window.set_size(PhysicalSize::new(1240, 800));
    ui.set_mode(1);
    ui.set_panel("style".into());
    ui.set_paged(true);
    ui.set_notes(true);
    ui.set_spacing_label("۲٫۱".into());
    ui.set_width_label("۸۵۰".into());
    ui.set_size_label("۲۲".into());
    render(&window, out.join("epub-controls.png"), 1240, 800)?;
    ui.set_panel("".into());
    ui.set_mode(0);
    let input = dir.join("آزمایش مطالعه.txt");
    std::fs::write(&input,"در کنار دریاچه، روشنایی ماه روی آب می‌درخشید. صدای پارو از دور می‌آمد و خانه هنوز روشن بود.\n\n".repeat(210)).map_err(err)?;
    app.import(&ui, vec![input]);
    wait(&ui, &mut app)?;
    let textid = ui.get_cards().row_data(0).unwrap().key;
    app.action(&ui, "open", &textid)?;
    assert_eq!(ui.get_mode(), 2);
    app.action(&ui, "panel", "style")?;
    app.action(&ui, "scale", "1")?;
    app.action(&ui, "sepia", "")?;
    window.set_size(PhysicalSize::new(1240, 800));
    app.poll(&ui)?;
    render(&window, out.join("native-text.png"), 1240, 800)?;
    backend::update_timers_and_animations();
    println!(
        "text height {} viewport {}",
        ui.get_body_height(),
        ui.get_page_height()
    );
    assert!(ui.get_body_height() > ui.get_page_height());
    app.action(&ui, "next", "")?;
    backend::update_timers_and_animations();
    app.poll(&ui)?;
    ui.set_scroll_y(-300.);
    app.action(&ui, "scroll", "")?;
    let saved = ui.get_fraction();
    app.action(&ui, "bookmark", "")?;
    app.action(&ui, "panel", "marks")?;
    app.action(&ui, "edit-note", "0")?;
    ui.set_memo("بعداً این بخش را دوباره بخوانم.".into());
    render(&window, out.join("note.png"), 1240, 800)?;
    app.action(&ui, "write-note", "")?;
    assert_eq!(ui.get_panel().as_str(), "marks");
    assert_eq!(
        ui.get_entries().row_data(0).unwrap().label.as_str(),
        "بعداً این بخش را دوباره بخوانم."
    );
    app.action(&ui, "width", "-1")?;
    app.action(&ui, "font", "")?;
    app.action(&ui, "panel", "find")?;
    app.action(&ui, "find", "دریاچه")?;
    for _ in 0..100 {
        app.poll(&ui)?;
        if ui.get_entries().row_count() > 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25))
    }
    assert!(ui.get_entries().row_count() > 1);
    app.action(&ui, "back", "")?;
    app.action(&ui, "open", &textid)?;
    assert!(ui.get_bookmarked());
    assert!((ui.get_fraction() - saved).abs() < 0.00001 && saved > 0.33);
    app.poll(&ui)?;
    assert!(ui.get_scroll_y() < 0.);
    assert_eq!(ui.get_scale(), 24.);
    assert_eq!(ui.get_line_width(), 800);
    assert_eq!(ui.get_typeface(), 1);
    app.action(&ui, "panel", "marks")?;
    app.action(&ui, "edit-note", "0")?;
    assert_eq!(ui.get_memo().as_str(), "بعداً این بخش را دوباره بخوانم.");
    println!("PASS note and per-book settings after re-open");
    app.action(&ui, "back", "")?;
    if let Some(p) = std::env::var_os("NF_TEST_PDF") {
        app.import(&ui, vec![PathBuf::from(p)]);
        wait(&ui, &mut app)?;
        let pdfid = ui.get_cards().row_data(0).unwrap().key;
        app.action(&ui, "open", &pdfid)?;
        assert_eq!(ui.get_mode(), 3);
        for _ in 0..100 {
            app.poll(&ui)?;
            if ui.get_sheet().size().width > 10 {
                break;
            }
            std::thread::sleep(Duration::from_millis(25))
        }
        assert!(ui.get_sheet().size().width > 10);
        app.action(&ui, "fit", "")?;
        app.action(&ui, "panel", "find")?;
        ui.set_needle("PDF sample".into());
        app.action(&ui, "find", "PDF sample")?;
        for _ in 0..150 {
            app.poll(&ui)?;
            if ui.get_entries().row_count() >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20))
        }
        assert_eq!(ui.get_entries().row_count(), 2);
        assert!(ui.get_fit_page());
        assert!(ui.get_body_height() <= ui.get_page_height() + 1.);
        ui.set_status("".into());
        render(&window, out.join("native-pdf.png"), 1240, 800)?;
        app.action(&ui, "entry", "1")?;
        for _ in 0..20 {
            app.poll(&ui)?;
            std::thread::sleep(Duration::from_millis(20))
        }
        assert!(ui.get_position().as_str().contains("صفحه ۲"));
        println!("PASS searchable PDF, fit-page and jump to result");
        app.action(&ui, "back", "")?;
    }
    if let Some(p) = std::env::var_os("NF_TEST_LOCKED_PDF") {
        app.import(&ui, vec![PathBuf::from(p)]);
        wait(&ui, &mut app)?;
        let pdfid = ui.get_cards().row_data(0).unwrap().key;
        app.action(&ui, "open", &pdfid)?;
        assert_eq!(ui.get_modal().as_str(), "password");
        app.action(&ui, "unlock", "wrong")?;
        assert_eq!(ui.get_modal().as_str(), "password");
        app.action(&ui, "unlock", "sample-123")?;
        assert_eq!(ui.get_mode(), 3);
        for _ in 0..100 {
            app.poll(&ui)?;
            if ui.get_sheet().size().width > 10 {
                break;
            }
            std::thread::sleep(Duration::from_millis(25))
        }
        assert!(ui.get_sheet().size().width > 10);
        app.action(&ui, "back", "")?;
        println!("PASS PDF password prompt, incorrect password, correct password and rendering");
    }
    let paths = (0..40)
        .map(|i| {
            let path = dir.join(format!("shelf-{i}.txt"));
            std::fs::write(&path, format!("test {i}")).unwrap();
            path
        })
        .collect();
    app.import(&ui, paths);
    wait(&ui, &mut app)?;
    assert_eq!(ui.get_cards().row_count(), 35);
    assert!(ui.get_more());
    app.action(&ui, "morecards", "")?;
    assert!(ui.get_previous() && !ui.get_more());
    assert!(ui.get_cards().row_count() >= 10);
    app.action(&ui, "prevcards", "")?;
    assert!(ui.get_more() && !ui.get_previous());
    app.action(&ui, "backup", "")?;
    wait(&ui, &mut app)?;
    assert!(ui.get_report().as_str().contains("NovelFa-"));
    println!("PASS pagination, multi-file import and backup");
    println!("PASS native Slint, sample covers, EPUB resources, groups, undo, text, search, marks and PDFium (if supplied)");
    ui.hide().map_err(err)?;
    drop(app);
    let test_root = dir.parent().unwrap().parent().unwrap();
    assert!(test_root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("nf-native-test-"));
    std::fs::remove_dir_all(test_root).map_err(err)?;
    Ok(())
}
fn wait(ui: &App, app: &mut Desktop) -> Reply<()> {
    for _ in 0..200 {
        app.poll(ui)?;
        if !ui.get_busy() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25))
    }
    Err("Timed out".into())
}
