use super::{
    epub::{self, Epub},
    err, fa,
    library::save,
    media::{Bitmap, Pdf},
    now, rows,
    view::View,
    App, Item, Reply,
};
use novelfa_core::Library;
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

// PDFium remains on its owner thread and receives page numbers only.
enum PageJob {
    Draw(usize),
    Extract(usize, mpsc::Sender<String>),
}
struct Pages {
    input: mpsc::Sender<PageJob>,
    output: mpsc::Receiver<(usize, Reply<Bitmap>)>,
    count: usize,
}
impl Pages {
    fn start(data: Vec<u8>, pw: String) -> Reply<Self> {
        let (input, rx) = mpsc::channel();
        let (tx, output) = mpsc::channel();
        let (init, ready) = mpsc::channel();
        thread::spawn(move || match Pdf::open(data, &pw) {
            Err(e) => {
                let _ = init.send(Err(e));
            }
            Ok(doc) => {
                drop(pw);
                if init.send(Ok(doc.count)).is_err() {
                    return;
                }
                while let Ok(job) = rx.recv() {
                    let mut request = None;
                    for j in std::iter::once(job).chain(rx.try_iter().take(16)) {
                        match j {
                            PageJob::Draw(i) => request = Some(i),
                            PageJob::Extract(i, answer) => {
                                let _ = answer.send(doc.text(i));
                            }
                        }
                    }
                    if let Some(i) = request {
                        if tx.send((i, doc.draw(i))).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self {
            input,
            output,
            count: ready.recv().map_err(err)??,
        })
    }
}
struct Search {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<(usize, String)>,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed)
    }
}
pub struct Reader {
    pub book: Value,
    details: Value,
    idx: usize,
    total: usize,
    ratio: f64,
    mode: i32,
    view: Option<View>,
    epub: Option<Arc<Epub>>,
    pages: Option<Pages>,
    anchor: String,
    match_text: String,
    search: Option<Search>,
    hits: Vec<Item>,
    editing: Option<usize>,
    subpage: (u64, u64),
    dirty: bool,
    write_at: Instant,
    restore: Option<f64>,
    shown: bool,
    created: Instant,
}
fn percent(ratio: f64) -> f64 {
    if ratio.is_finite() {
        ratio.clamp(0., 1.)
    } else {
        0.
    }
}
impl Reader {
    pub fn new(
        ui: &App,
        dir: &Path,
        book: Value,
        details: Value,
        prefs: &Value,
        pw: &str,
        db: &mut Library,
    ) -> Reply<Self> {
        let kind = book["kind"].as_str().unwrap_or("");
        let id = book["id"].as_str().ok_or("کتاب ناشناخته")?;
        if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("شناسهٔ نامعتبر".into());
        }
        let mode = match kind {
            "epub" => 1,
            "pdf" | "cbz" => 3,
            _ => 2,
        };
        let mut pages = None;
        let mut total = details["chapters"].as_array().map_or(0, Vec::len);
        if kind == "pdf" {
            let data = db.run(json!({"op":"read","id":id})).map_err(err)?;
            let worker = Pages::start(data, pw.into())?;
            total = worker.count;
            pages = Some(worker);
        }
        if total == 0 {
            return Err("این کتاب صفحه‌ای ندارد.".into());
        }
        let state = &book["state"];
        let idx = (state["index"].as_u64().unwrap_or(0) as usize).min(total - 1);
        let ratio = percent(state["ratio"].as_f64().unwrap_or(0.));
        let scale = if mode == 3 {
            state["nativeZoom"].as_f64().unwrap_or(1.).clamp(0.5, 2.)
        } else {
            state["nativeSize"]
                .as_f64()
                .or_else(|| state["style"]["size"].as_f64())
                .or_else(|| prefs["size"].as_f64())
                .unwrap_or(22.)
                .clamp(14., 44.)
        };
        ui.set_scale(scale as f32);
        ui.set_can_search(kind != "cbz");
        ui.set_fit_page(mode == 3 && state["nativeFit"] == true);
        ui.set_paged(mode == 1 && state["nativePaged"] == true);
        ui.set_notes(state["nativeNotes"] != false);
        ui.set_typeface(state["nativeFont"].as_u64().unwrap_or(0).min(3) as i32);
        ui.set_leading(
            state["nativeLeading"]
                .as_i64()
                .unwrap_or_else(|| {
                    (state["style"]["spacing"]
                        .as_f64()
                        .or_else(|| prefs["spacing"].as_f64())
                        .unwrap_or(2.1)
                        * 10.)
                        .round() as i64
                })
                .clamp(13, 30) as i32,
        );
        ui.set_line_width(
            state["nativeWidth"]
                .as_u64()
                .or_else(|| state["style"]["width"].as_u64())
                .unwrap_or(850)
                .clamp(500, 1200) as i32,
        );
        ui.set_memo("".into());
        ui.set_original(state["nativeOriginal"] == true);
        ui.set_sepia(
            state["nativeSepia"] == true
                || state["nativeSepia"].is_null() && state["style"]["paper"] == "sepia",
        );
        ui.set_book_name(book["title"].as_str().unwrap_or("").into());
        ui.set_panel("".into());
        ui.set_needle("".into());
        ui.set_mode(mode);
        ui.set_scroll_y(0.);
        ui.set_status("".into());
        let mut view = None;
        let mut epub = None;
        if mode == 1 {
            let container = Epub::open(&dir.join(format!("{id}.book")), &details)?;
            let profile = dir.parent().unwrap_or(dir).join("native-epub-view");
            std::fs::create_dir_all(&profile).map_err(err)?;
            view = Some(View::new(ui, container.clone(), profile)?);
            epub = Some(container);
        }
        let mut reader = Self {
            book,
            details,
            idx,
            total,
            ratio,
            mode,
            view,
            epub,
            pages,
            anchor: String::new(),
            match_text: String::new(),
            search: None,
            hits: vec![],
            editing: None,
            subpage: (1, 1),
            dirty: false,
            write_at: Instant::now(),
            restore: None,
            shown: false,
            created: Instant::now(),
        };
        reader.load(ui, db)?;
        Ok(reader)
    }
    fn unit(&self) -> &'static str {
        if self.mode == 3 {
            "صفحه"
        } else {
            "بخش"
        }
    }
    fn label(&self, i: usize) -> String {
        self.details["chapters"][i]["label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("{} {}", self.unit(), fa(i + 1)))
    }
    fn marks(&self) -> Vec<Value> {
        self.book["state"]["marks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
    fn highlights(&self) -> Value {
        Value::Array(
            self.marks()
                .into_iter()
                .filter(|m| {
                    m["index"] == self.idx && m["kind"] == "highlight" && m["at"].is_number()
                })
                .collect(),
        )
    }
    fn mark_here(&self) -> Option<usize> {
        self.marks().iter().position(|m| {
            m["index"] == self.idx
                && m["kind"] != "quote"
                && m["kind"] != "highlight"
                && (m["ratio"].as_f64().unwrap_or(0.) - self.ratio).abs() < 0.016
        })
    }
    fn style(&self, ui: &App) -> Value {
        json!({"size":ui.get_scale(),"light":ui.get_light(),"sepia":ui.get_sepia(),"original":ui.get_original(),"font":ui.get_typeface(),"spacing":ui.get_leading() as f64/10.,"width":ui.get_line_width(),"paged":ui.get_paged(),"notes":ui.get_notes()})
    }
    pub fn apply_style(&mut self, ui: &App) -> Reply<()> {
        if let Some(view) = &self.view {
            view.send("style", &self.style(ui))?
        } else {
            self.restore = Some(self.ratio)
        }
        self.update_ui(ui);
        Ok(())
    }
    fn update_ui(&self, ui: &App) {
        let position = if ui.get_paged() {
            format!(
                "بخش {} از {}   ·   صفحهٔ {} از {}",
                fa(self.idx + 1),
                fa(self.total),
                fa(self.subpage.0),
                fa(self.subpage.1)
            )
        } else {
            format!("{} {} از {}", self.unit(), fa(self.idx + 1), fa(self.total))
        };
        ui.set_position(position.into());
        let spacing = ui.get_leading();
        ui.set_spacing_label(format!("{}٫{}", fa(spacing / 10), fa(spacing % 10)).into());
        ui.set_width_label(fa(ui.get_line_width()).into());
        ui.set_fraction(((self.idx as f64 + self.ratio) / self.total as f64) as f32);
        ui.set_bookmarked(self.mark_here().is_some());
        let label = if ui.get_fit_page() {
            "تمام صفحه".to_string()
        } else if self.mode == 3 {
            format!("{}٪", fa((ui.get_scale() * 100.).round() as i32))
        } else {
            fa(ui.get_scale() as i32)
        };
        ui.set_size_label(label.into())
    }
    fn entries(&self, ui: &App) {
        let items = match ui.get_panel().as_str() {
            "toc" => (0..self.total)
                .map(|i| Item {
                    key: i.to_string().into(),
                    label: self.label(i).into(),
                    selected: i == self.idx,
                    count: format!("{} {}", self.unit(), fa(i + 1)).into(),
                })
                .collect(),
            "marks" => self
                .marks()
                .iter()
                .enumerate()
                .map(|(j, m)| {
                    let i = m["index"].as_u64().unwrap_or(0) as usize;
                    Item {
                        key: j.to_string().into(),
                        label: m["note"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| m["text"].as_str())
                            .unwrap_or("")
                            .into(),
                        selected: i == self.idx,
                        count: format!("{} {}", self.unit(), fa(i + 1)).into(),
                    }
                })
                .collect(),
            "find" => self.hits.clone(),
            _ => vec![],
        };
        ui.set_entries(rows(items))
    }
    fn load(&mut self, ui: &App, db: &mut Library) -> Reply<()> {
        self.shown = false;
        self.subpage = (1, 1);
        self.restore = None;
        self.created = Instant::now();
        self.update_ui(ui);
        if ui.get_panel() == "toc" {
            self.entries(ui)
        }
        if let (Some(epub), Some(view)) = (&self.epub, &self.view) {
            if !view.ready {
                return Ok(());
            }
            let mut data = epub.page(self.idx)?;
            data["marks"] = self.highlights();
            data["style"] = self.style(ui);
            data["ratio"] = json!(self.ratio);
            data["anchor"] = json!(self.anchor);
            data["needle"] = json!(self.match_text);
            return view.send("display", &data);
        }
        if let Some(pages) = &self.pages {
            pages.input.send(PageJob::Draw(self.idx)).map_err(err)?;
            return Ok(());
        }
        let data = db
            .run(json!({"op":"read","id":self.book["id"],"index":self.idx}))
            .map_err(err)?;
        if self.mode == 2 {
            ui.set_page_text(String::from_utf8_lossy(&data).as_ref().into())
        } else {
            ui.set_sheet(Bitmap::decode(&data, false)?.image())
        }
        self.shown = true;
        self.restore = Some(self.ratio);
        self.persist(db)
    }
    fn jump(
        &mut self,
        ui: &App,
        db: &mut Library,
        index: usize,
        ratio: f64,
        anchor: &str,
        needle: &str,
    ) -> Reply<()> {
        if index >= self.total {
            return Ok(());
        }
        if self.dirty {
            self.persist(db)?
        }
        self.idx = index;
        self.ratio = percent(ratio);
        self.anchor = anchor.into();
        self.match_text = needle.into();
        self.load(ui, db)
    }
    fn moved(&mut self, ui: &App, ratio: f64) {
        self.ratio = percent(ratio);
        self.dirty = true;
        self.write_at = Instant::now() + Duration::from_millis(300);
        self.update_ui(ui)
    }
    pub fn persist(&mut self, db: &mut Library) -> Reply<()> {
        if self.shown {
            let state = &mut self.book["state"];
            state["index"] = json!(self.idx);
            state["ratio"] = json!(self.ratio);
            state["opened"] = json!(now());
            state["pages"] = json!(self.total);
            state["progress"] = json!(if state["finished"] == true {
                100
            } else {
                (100. * (self.idx as f64 + self.ratio) / self.total as f64)
                    .floor()
                    .min(99.) as u32
            });
        }
        save(db, &self.book)?;
        self.dirty = false;
        Ok(())
    }
    fn marks_changed(&mut self, ui: &App, db: &mut Library, marks: Vec<Value>) -> Reply<()> {
        self.book["state"]["marks"] = Value::Array(marks);
        self.update_ui(ui);
        self.entries(ui);
        if let Some(view) = &self.view {
            view.send("highlight", &self.highlights())?
        }
        self.persist(db)
    }
    fn start_search(&mut self, ui: &App, term: &str, db: &mut Library) -> Reply<()> {
        let term = epub::normalize(term);
        self.hits.clear();
        self.search = None;
        self.entries(ui);
        if term.is_empty() {
            return Ok(());
        }
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let n = self.total;
        let book = self.epub.clone();
        let pdf = self.pages.as_ref().map(|worker| worker.input.clone());
        let txt = if book.is_none() && pdf.is_none() {
            Some(
                db.text_source(self.book["id"].as_str().unwrap_or(""))
                    .map_err(err)?,
            )
        } else {
            None
        };
        thread::spawn(move || {
            let mut hits = 0;
            for i in 0..n {
                if cancel.load(Ordering::Relaxed) || hits >= 250 {
                    break;
                }
                let text = if let Some(epub) = &book {
                    match epub.chapter(i) {
                        Ok(body) => epub::visible_text(&body),
                        Err(_) => continue,
                    }
                } else if let Some(worker) = &pdf {
                    // At most one extraction is queued. A page turn can interrupt a search.
                    let (answer, reply) = mpsc::channel();
                    if worker.send(PageJob::Extract(i, answer)).is_err() {
                        break;
                    }
                    let Ok(text) = reply.recv() else {
                        break;
                    };
                    text
                } else if let Some(s) = &txt {
                    s.get(i).cloned().unwrap_or_default()
                } else {
                    break;
                };
                if let Some(label) = epub::excerpt(&text, &term) {
                    if tx.send((i, label)).is_err() {
                        break;
                    }
                    hits += 1;
                }
            }
        });
        self.search = Some(Search { stop, rx });
        Ok(())
    }
    pub fn action(&mut self, ui: &App, code: &str, arg: &str, db: &mut Library) -> Reply<String> {
        match code {
            "prev" | "next" if ui.get_paged() => {
                if self.shown {
                    if let Some(view) = &self.view {
                        view.send("turn", &json!(if code == "next" { 1 } else { -1 }))?;
                    }
                }
            }
            "edge-prev" if self.idx > 0 => self.jump(ui, db, self.idx - 1, 1., "", "")?,
            "edge-next" if self.idx + 1 < self.total => {
                self.jump(ui, db, self.idx + 1, 0., "", "")?
            }
            "prev" if self.idx > 0 => self.jump(ui, db, self.idx - 1, 0., "", "")?,
            "next" if self.idx + 1 < self.total => self.jump(ui, db, self.idx + 1, 0., "", "")?,
            "next" | "edge-next" if self.shown => {
                self.book["state"]["finished"] = json!(true);
                self.persist(db)?;
                return Ok("back".into());
            }
            "seek" => {
                let pos =
                    (arg.parse::<usize>().unwrap_or(0) * self.total / 10000).min(self.total - 1);
                self.jump(ui, db, pos, 0., "", "")?
            }
            "scroll" if self.restore.is_none() && self.mode != 1 && self.shown => {
                let h = (ui.get_body_height() - ui.get_page_height()).max(1.);
                self.moved(ui, (-ui.get_scroll_y() / h) as f64)
            }
            "panel" => {
                let panel = if ui.get_panel() == arg { "" } else { arg };
                if panel != "find" {
                    self.search = None
                }
                ui.set_panel(panel.into());
                self.entries(ui);
                if let Some(view) = self.view.as_mut() {
                    view.resize(ui)
                } else {
                    self.restore = Some(self.ratio)
                }
            }
            "entry" => {
                let index = arg.parse::<usize>().map_err(err)?;
                match ui.get_panel().as_str() {
                    "marks" => {
                        if let Some(m) = self.marks().get(index) {
                            self.jump(
                                ui,
                                db,
                                m["index"].as_u64().unwrap_or(0) as usize,
                                m["ratio"].as_f64().unwrap_or(0.),
                                "",
                                "",
                            )?
                        }
                    }
                    "find" => self.jump(ui, db, index, 0., "", ui.get_needle().as_str())?,
                    _ => self.jump(ui, db, index, 0., "", "")?,
                }
            }
            "find" if ui.get_can_search() => {
                self.start_search(ui, arg, db)?;
            }
            "bookmark" if self.shown => {
                let mut m = self.marks();
                if let Some(n) = self.mark_here() {
                    m.remove(n);
                } else {
                    m.insert(0,json!({"kind":"mark","index":self.idx,"ratio":self.ratio,"text":self.label(self.idx)}))
                }
                self.marks_changed(ui, db, m)?;
                return Ok(if ui.get_bookmarked() {
                    "نشانک ثبت شد."
                } else {
                    "نشانک برداشته شد."
                }
                .into());
            }
            "unmark" => {
                let mut m = self.marks();
                let j = arg.parse::<usize>().map_err(err)?;
                if j < m.len() {
                    m.remove(j);
                    self.marks_changed(ui, db, m)?
                }
            }
            "quote" if self.shown => {
                if let Some(view) = &self.view {
                    view.send("quote", &Value::Null)?
                }
            }
            "edit-note" => {
                let index = arg.parse::<usize>().map_err(err)?;
                let marks = self.marks();
                let m = marks.get(index).ok_or("نشانک پیدا نشد.")?;
                self.editing = Some(index);
                ui.set_memo(m["note"].as_str().unwrap_or("").into());
                ui.set_note_source(m["text"].as_str().unwrap_or("").into());
                ui.set_panel("note".into());
            }
            "write-note" => {
                let mut marks = self.marks();
                let index = self.editing.ok_or("نشانک انتخاب نشده است.")?;
                let m = marks.get_mut(index).ok_or("نشانک پیدا نشد.")?;
                let memo = ui.get_memo();
                if memo.chars().count() > 2000 {
                    return Err("حداکثر طول یادداشت ۲۰۰۰ حرف است.".into());
                }
                if memo.trim().is_empty() {
                    if let Some(object) = m.as_object_mut() {
                        object.remove("note");
                    }
                } else {
                    m["note"] = json!(memo.trim());
                }
                self.editing = None;
                ui.set_panel("marks".into());
                self.marks_changed(ui, db, marks)?;
                return Ok("یادداشت ذخیره شد.".into());
            }
            "paged" | "font" | "spacing" | "width" | "notes" | "fit" | "scale" | "original"
            | "sepia" => {
                let step = arg.parse::<i32>().unwrap_or(1).clamp(-1, 1);
                match code {
                    "fit" => {
                        ui.set_fit_page(!ui.get_fit_page());
                        self.book["state"]["nativeFit"] = json!(ui.get_fit_page());
                    }
                    "paged" => {
                        ui.set_paged(!ui.get_paged());
                        self.book["state"]["nativePaged"] = json!(ui.get_paged());
                    }
                    "notes" => {
                        ui.set_notes(!ui.get_notes());
                        self.book["state"]["nativeNotes"] = json!(ui.get_notes());
                    }
                    "font" => {
                        ui.set_typeface((ui.get_typeface() + 1) % 4);
                        self.book["state"]["nativeFont"] = json!(ui.get_typeface());
                    }
                    "spacing" => {
                        ui.set_leading((ui.get_leading() + step).clamp(13, 30));
                        self.book["state"]["nativeLeading"] = json!(ui.get_leading());
                    }
                    "width" => {
                        ui.set_line_width((ui.get_line_width() + 50 * step).clamp(500, 1200));
                        self.book["state"]["nativeWidth"] = json!(ui.get_line_width());
                    }
                    _ => {}
                }
                if code == "scale" {
                    let delta = arg.parse::<f32>().unwrap_or(1.);
                    if self.mode == 3 {
                        ui.set_fit_page(false);
                        self.book["state"]["nativeFit"] = json!(false);
                        ui.set_scale((ui.get_scale() + delta * 0.1).clamp(0.5, 2.));
                        self.book["state"]["nativeZoom"] = json!(ui.get_scale());
                    } else {
                        ui.set_scale((ui.get_scale() + delta * 2.).clamp(14., 44.));
                        self.book["state"]["nativeSize"] = json!(ui.get_scale());
                    }
                }
                if code == "original" {
                    ui.set_original(!ui.get_original());
                    self.book["state"]["nativeOriginal"] = json!(ui.get_original())
                }
                if code == "sepia" {
                    ui.set_sepia(!ui.get_sepia());
                    self.book["state"]["nativeSepia"] = json!(ui.get_sepia())
                }
                self.apply_style(ui)?;
                self.persist(db)?;
            }
            _ => {}
        }
        Ok(String::new())
    }
    fn event(&mut self, ui: &App, db: &mut Library, e: Value) -> Reply<String> {
        let active = e["index"].as_u64() == Some(self.idx as u64);
        match e["type"].as_str().unwrap_or("") {
            "ready" => {
                if let Some(view) = self.view.as_mut() {
                    view.ready = true
                }
                self.load(ui, db)?;
            }
            "shown" if active => {
                self.shown = true;
                self.persist(db)?
            }
            "scroll" if active && self.shown => {
                self.subpage = (
                    e["current"].as_u64().unwrap_or(1),
                    e["pages"].as_u64().unwrap_or(1),
                );
                self.moved(ui, e["ratio"].as_f64().unwrap_or(0.))
            }
            "edge" if active && self.shown && ui.get_paged() => match e["delta"].as_i64() {
                Some(1) => return self.action(ui, "edge-next", "", db),
                Some(-1) => return self.action(ui, "edge-prev", "", db),
                _ => {}
            },
            "empty" => return Ok("ابتدا متن را با ماوس انتخاب کنید.".into()),
            "quote" if active && self.shown => {
                if let (Some(text), Some(at), Some(len)) =
                    (e["text"].as_str(), e["at"].as_u64(), e["length"].as_u64())
                {
                    if text.len() <= 4000 && len <= 1000 && at < 10_000_000 {
                        let mut marks = self.marks();
                        marks.insert(0,json!({"kind":"highlight","text":text,"at":at,"length":len,"index":self.idx,"ratio":self.ratio}));
                        self.marks_changed(ui, db, marks)?;
                        return Ok("هایلایت و نقل‌قول ذخیره شد.".into());
                    }
                }
            }
            "jump" => {
                if let Some(i) = self
                    .epub
                    .as_ref()
                    .and_then(|b| b.destination(e["path"].as_str()?))
                {
                    self.jump(ui, db, i, 0., e["anchor"].as_str().unwrap_or(""), "")?;
                }
            }
            "key" => match e["key"].as_str().unwrap_or("") {
                "back" => return Ok("back".into()),
                "find" => return self.action(ui, "panel", "find", db),
                k @ ("next" | "prev" | "bookmark") => return self.action(ui, k, "", db),
                _ => {}
            },
            "error" => return Err("نمایش این فصل ممکن نشد. فصل دیگری را انتخاب کنید.".into()),
            _ => {}
        }
        Ok(String::new())
    }
    pub fn poll(&mut self, ui: &App, db: &mut Library) -> Reply<String> {
        if !self.shown && self.created.elapsed().as_secs() > 15 {
            self.created = Instant::now();
            return Err("بارگذاری طول کشید. نسخهٔ WebView2 و فایل کتاب را بررسی کنید.".into());
        }
        if let Some(view) = self.view.as_mut() {
            view.resize(ui);
            let events: Vec<_> = view.inbox.try_iter().take(30).collect();
            let mut msg = String::new();
            for ev in events {
                let s = self.event(ui, db, ev)?;
                if s == "back" {
                    return Ok(s);
                }
                if !s.is_empty() {
                    msg = s
                }
            }
            if !msg.is_empty() {
                return Ok(msg);
            }
        }
        if let Some(pages) = &self.pages {
            if let Ok((index, picture)) = pages.output.try_recv() {
                if self.idx == index {
                    ui.set_sheet(picture?.image());
                    self.shown = true;
                    self.persist(db)?;
                    self.restore = Some(self.ratio);
                    return Ok(String::new());
                }
            }
        }
        if let Some(r) = self.restore.take() {
            ui.set_scroll_y(-(ui.get_body_height() - ui.get_page_height()).max(0.) * r as f32)
        }
        if self.dirty && Instant::now() >= self.write_at {
            self.persist(db)?
        }
        if let Some(s) = &self.search {
            let mut done = false;
            let before = self.hits.len();
            for _ in 0..25 {
                match s.rx.try_recv() {
                    Ok((i, text)) => self.hits.push(Item {
                        key: i.to_string().into(),
                        label: text.into(),
                        selected: false,
                        count: format!("{} {}", self.unit(), fa(i + 1)).into(),
                    }),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                    _ => break,
                }
            }
            if before != self.hits.len() {
                self.entries(ui)
            }
            if done {
                self.search = None;
                return Ok(format!("{} {} مطابق", fa(self.hits.len()), self.unit()));
            }
        }
        Ok(String::new())
    }
}
