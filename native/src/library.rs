use super::Bar;
use super::{
    epub::normalize, err, fa, media::Bitmap, platform, reading::Reader, rows, App, Card, Item,
    Reply,
};
use novelfa_core::Library;
use serde_json::{json, Value};
use slint::{Image, Model, SharedString};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const PAGE: usize = 35;
const NAV: [(&str, &str); 8] = [
    ("all", "همهٔ کتاب‌ها"),
    ("fav", "علاقه‌مندی‌ها"),
    ("reading", "در حال مطالعه"),
    ("done", "تمام‌شده"),
    ("latest", "اخیراً بازشده"),
    ("marked", "نشانک‌دار"),
    ("new", "خوانده‌نشده"),
    ("trash", "سطل زباله"),
];
fn matches(b: &Value, key: &str) -> bool {
    let s = &b["state"];
    if key == "trash" {
        return b["trashed"] == true;
    }
    if b["trashed"] == true {
        return false;
    }
    let read = s["opened"].as_u64().unwrap_or(0) > 0;
    match key {
        "fav" => s["fav"] == true,
        "reading" => read && s["finished"] != true,
        "done" => s["finished"] == true,
        "latest" => read,
        "new" => !read && s["finished"] != true,
        "marked" => s["marks"].as_array().is_some_and(|a| !a.is_empty()),
        "all" => true,
        group => s["groups"]
            .as_array()
            .is_some_and(|gs| gs.iter().any(|g| g == group.trim_start_matches("g:"))),
    }
}
fn title(b: &Value) -> &str {
    b["title"].as_str().unwrap_or("")
}
fn key(b: &Value) -> &str {
    b["id"].as_str().unwrap_or("")
}
fn opened(b: &Value) -> u64 {
    b["state"]["opened"].as_u64().unwrap_or(0)
}
fn card(b: &Value, covers: &HashMap<String, Image>) -> Card {
    let img = covers.get(key(b));
    let author = b["author"].as_str().unwrap_or("");
    let kind = b["kind"].as_str().unwrap_or("").to_uppercase();
    let count = b["count"]
        .as_u64()
        .filter(|x| *x > 0)
        .or_else(|| b["state"]["pages"].as_u64())
        .unwrap_or(0);
    let mut data = vec![];
    if !author.is_empty() {
        data.push(author.to_owned())
    }
    data.push(kind.clone());
    if count > 0 {
        data.push(format!(
            "{} {}",
            fa(count),
            if kind == "PDF" || kind == "CBZ" {
                "صفحه"
            } else {
                "بخش"
            }
        ))
    }
    let pct = b["state"]["progress"].as_u64().unwrap_or(0).min(100);
    if opened(b) > 0 {
        data.push(format!("{}٪", fa(pct)))
    }
    Card {
        key: key(b).into(),
        name: title(b).into(),
        author: if author.is_empty() {
            kind.as_str().into()
        } else {
            author.into()
        },
        kind: kind.into(),
        cover: img.cloned().unwrap_or_default(),
        has_cover: img.is_some(),
        progress: pct as i32,
        fav: b["state"]["fav"] == true,
        details: data.join("   ·   ").into(),
        started: opened(b) > 0,
    }
}
pub fn command(db: &mut Library, req: Value) -> Reply<Value> {
    serde_json::from_slice(&db.run(req).map_err(err)?).map_err(err)
}
pub fn save(db: &mut Library, b: &Value) -> Reply<()> {
    db.run(json!({"op":"save","id":key(b),"state":b["state"]}))
        .map_err(err)?;
    Ok(())
}

enum Done {
    Cover(String, Option<Bitmap>),
    Added(Reply<String>),
    Snapshot(Reply<String>),
}
pub struct Desktop {
    pub db: Library,
    dir: PathBuf,
    prefs: Value,
    books: Vec<Value>,
    section: String,
    sort: usize,
    offset: usize,
    selected: String,
    query: String,
    images: HashMap<String, Image>,
    queued: HashSet<String>,
    covers: mpsc::Sender<String>,
    tx: mpsc::Sender<Done>,
    rx: mpsc::Receiver<Done>,
    pub reader: Option<Reader>,
    notice: Option<Instant>,
    clock: Instant,
    library_scroll: f32,
}
pub type Startup = Reply<(Library, Value)>;
pub fn startup(dir: PathBuf) -> Startup {
    let mut db = Library::open(dir).map_err(err)?;
    let data = command(&mut db, json!({"op":"start"}))?;
    if !data["prefs"].is_object()
        || !data["books"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|b| b["state"].is_object()))
    {
        return Err("ساختار کتابخانه شناخته نشد. پوشهٔ کتابخانه را بررسی کنید.".into());
    }
    Ok((db, data))
}
impl Desktop {
    pub fn new(ui: &App, dir: PathBuf, db: Library, mut data: Value) -> Self {
        let (tx, rx) = mpsc::channel();
        let (covers, requests) = mpsc::channel::<String>();
        let out = tx.clone();
        let base = dir.clone();
        thread::spawn(move || {
            let mut db = Library::open(base).ok();
            for id in requests {
                let img = db
                    .as_mut()
                    .and_then(|db| db.run(json!({"op":"cover","id":id})).ok())
                    .and_then(|b| Bitmap::decode(&b, true).ok());
                if out.send(Done::Cover(id, img)).is_err() {
                    break;
                }
            }
        });
        let mut prefs = data["prefs"].take();
        let books = match data["books"].take() {
            Value::Array(v) => v,
            _ => vec![],
        };
        if !prefs["groups"].is_array() {
            prefs["groups"] = json!([])
        }
        if !prefs["history"].is_object() {
            prefs["history"] = json!({})
        }
        if !prefs["goal"].is_number() {
            prefs["goal"] = json!(20)
        }
        if prefs["date"] != platform::today() {
            prefs["date"] = json!(platform::today());
            prefs["seconds"] = json!(0)
        }
        ui.set_light(prefs["theme"] == "light");
        let app = Self {
            db,
            dir,
            prefs,
            books,
            section: "all".into(),
            sort: 0,
            offset: 0,
            selected: String::new(),
            query: String::new(),
            images: HashMap::new(),
            queued: HashSet::new(),
            covers,
            tx,
            rx,
            reader: None,
            notice: None,
            clock: Instant::now(),
            library_scroll: 0.,
        };
        app.refresh(ui);
        app
    }
    fn goal(&self, ui: &App) {
        let min = self.prefs["seconds"].as_f64().unwrap_or(0.) / 60.;
        let goal = self.prefs["goal"].as_u64().unwrap_or(20).clamp(5, 300);
        ui.set_goal_label(format!("{} از {} دقیقه", fa(min as u64), fa(goal)).into());
        ui.set_goal_ratio((min / goal as f64) as f32);
    }
    fn refresh(&self, ui: &App) {
        let nav = NAV
            .iter()
            .map(|(name, label)| Item {
                key: (*name).into(),
                label: (*label).into(),
                count: fa(self.books.iter().filter(|b| matches(b, name)).count()).into(),
                selected: *name == self.section,
            })
            .collect();
        ui.set_menu(rows(nav));
        ui.set_section(self.section.as_str().into());
        let heading = if self.section == "all" {
            "کتابخانهٔ من"
        } else {
            NAV.iter()
                .find(|x| x.0 == self.section)
                .map(|x| x.1)
                .unwrap_or(self.section.strip_prefix("g:").unwrap_or(""))
        };
        ui.set_heading(heading.into());
        ui.set_group_selected(self.section.starts_with("g:"));
        let groups = self.prefs["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g.as_str())
            .map(|g| {
                let k = format!("g:{g}");
                let selected = if ui.get_modal() == "group" {
                    self.books
                        .iter()
                        .any(|b| key(b) == self.selected && matches(b, &k))
                } else {
                    k == self.section
                };
                Item {
                    key: k.as_str().into(),
                    label: g.into(),
                    count: fa(self.books.iter().filter(|b| matches(b, &k)).count()).into(),
                    selected,
                }
            })
            .collect();
        ui.set_groups(rows(groups));
        self.goal(ui)
    }
    pub fn list(&mut self, ui: &App) {
        let query = normalize(&self.query);
        let mut shown = self
            .books
            .iter()
            .filter(|b| {
                matches(b, &self.section)
                    && (query.is_empty()
                        || normalize(&format!(
                            "{} {} {}",
                            title(b),
                            b["author"].as_str().unwrap_or(""),
                            b["kind"]
                        ))
                        .contains(&query))
            })
            .collect::<Vec<_>>();
        let sort = if self.sort == 0 && self.section == "latest" {
            2
        } else {
            self.sort
        };
        match sort {
            1 => shown.sort_by(|a, b| title(a).cmp(title(b))),
            2 => shown.sort_by_key(|b| std::cmp::Reverse(opened(b))),
            3 => shown
                .sort_by_key(|b| std::cmp::Reverse(b["state"]["progress"].as_u64().unwrap_or(0))),
            _ => {}
        }
        ui.set_sort_label(["جدیدترین", "نام کتاب", "آخرین مطالعه", "پیشرفت"][sort].into());
        ui.set_count(
            format!(
                "{}   ·   {}",
                if query.is_empty() {
                    "کتاب‌ها"
                } else {
                    "نتایج جست‌وجو"
                },
                fa(shown.len())
            )
            .into(),
        );
        self.offset = self.offset.min(shown.len().saturating_sub(1) / PAGE * PAGE);
        ui.set_more(shown.len() > self.offset + PAGE);
        ui.set_previous(self.offset != 0);
        let visible = &shown[self.offset..shown.len().min(self.offset + PAGE)];
        let ids: HashSet<_> = visible.iter().map(|b| key(b)).collect();
        self.images.retain(|id, _| ids.contains(id.as_str()));
        self.queued.retain(|id| ids.contains(id.as_str()));
        let cards = visible
            .iter()
            .map(|b| {
                let id = key(b);
                if !b["cover"].as_str().unwrap_or("").is_empty()
                    && !self.images.contains_key(id)
                    && self.queued.insert(id.to_owned())
                {
                    let _ = self.covers.send(id.to_owned());
                }
                card(b, &self.images)
            })
            .collect();
        ui.set_cards(rows(cards));
        let hero = self
            .books
            .iter()
            .filter(|b| matches(b, "all") && b["state"]["finished"] != true && opened(b) > 0)
            .max_by_key(|b| opened(b))
            .or_else(|| {
                self.books
                    .iter()
                    .find(|b| matches(b, "all") && b["state"]["finished"] != true)
            });
        ui.set_hero(hero.map(|b| card(b, &self.images)).unwrap_or_default());
    }
    fn reset(&mut self, ui: &App, section: &str) {
        self.section = section.into();
        self.query.clear();
        self.sort = 0;
        self.offset = 0;
        ui.set_query(SharedString::new());
        ui.set_shelf_y(0.);
        self.refresh(ui);
        self.list(ui);
    }
    fn change_group(&mut self, ui: &App, new_name: Option<&str>) -> Reply<()> {
        let old = self
            .section
            .strip_prefix("g:")
            .ok_or("مجموعه انتخاب نشده است.")?;
        let mut prefs = self.prefs.clone();
        let groups = prefs["groups"].as_array().ok_or("مجموعه‌ها پیدا نشدند.")?;
        if !groups.iter().any(|v| v == old) {
            return Err("مجموعه پیدا نشد.".into());
        }
        let next = new_name.map(str::trim);
        if let Some(s) = next {
            if s.is_empty() || s.chars().count() > 40 {
                return Err("نامی بین ۱ تا ۴۰ حرف وارد کنید.".into());
            }
            if old != s && groups.iter().any(|v| v == s) {
                return Err("این نام قبلاً استفاده شده است.".into());
            }
        }
        let replace = |items: &mut Value| {
            let Some(a) = items.as_array_mut() else {
                return false;
            };
            if !a.iter().any(|v| v == old) {
                return false;
            }
            if let Some(s) = next {
                for val in a.iter_mut().filter(|v| **v == old) {
                    *val = json!(s);
                }
            } else {
                a.retain(|v| v != old);
            }
            true
        };
        replace(&mut prefs["groups"]);
        if prefs["pinned"].is_array() {
            replace(&mut prefs["pinned"]);
        }
        let mut updates = Vec::new();
        for book in &self.books {
            if book["state"]["groups"].is_array() {
                let mut state = book["state"].clone();
                if replace(&mut state["groups"]) {
                    updates.push(json!({"id":key(book),"state":state}));
                }
            }
        }
        self.db
            .run(json!({"op":"batch","state":{"books":updates,"prefs":prefs}}))
            .map_err(err)?;
        self.prefs = prefs;
        for book in &mut self.books {
            if book["state"]["groups"].is_array() {
                replace(&mut book["state"]["groups"]);
            }
        }
        ui.set_modal("".into());
        let section = next.map(|s| format!("g:{s}")).unwrap_or("all".into());
        self.reset(ui, &section);
        Ok(())
    }
    fn report(&self, ui: &App) {
        let counts = |k| fa(self.books.iter().filter(|b| matches(b, k)).count());
        let history = &self.prefs["history"];
        let week = platform::week()
            .into_iter()
            .map(|(key, day)| {
                let secs = history[&key].as_f64().unwrap_or(0.).max(0.);
                (day, secs / 60.)
            })
            .collect::<Vec<_>>();
        let goal = self.prefs["goal"].as_f64().unwrap_or(20.).max(1.);
        let max = week.iter().map(|day| day.1).fold(goal, f64::max);
        let sum = week.iter().map(|d| d.1).sum::<f64>();
        ui.set_week(rows(
            week.iter()
                .map(|&(day, value)| Bar {
                    label: day.into(),
                    minutes: fa(value as u64).into(),
                    ratio: (value / max) as f32,
                    reached: value >= goal,
                })
                .collect(),
        ));
        ui.set_report(format!("{} کتاب   ·   {} در حال مطالعه   ·   {} تمام‌شده\n۷ روز اخیر  {} دقیقه    ·    مجموع  {} دقیقه",counts("all"),counts("reading"),counts("done"),fa(sum as u64),fa((self.prefs["lifetime"].as_f64().unwrap_or(0.)/60.)as u64)).into());
    }
    fn settings(&mut self) -> Reply<()> {
        self.db
            .run(json!({"op":"prefs","state":self.prefs}))
            .map_err(err)?;
        Ok(())
    }
    pub fn message(&mut self, ui: &App, text: impl Into<SharedString>) {
        ui.set_status(text.into());
        self.notice = Some(Instant::now() + Duration::from_millis(3500))
    }
    pub fn import(&mut self, ui: &App, paths: Vec<PathBuf>) {
        if paths.is_empty() || ui.get_busy() {
            return;
        }
        let tx = self.tx.clone();
        let dir = self.dir.clone();
        ui.set_busy(true);
        ui.set_status("در حال افزودن کتاب‌ها…".into());
        self.notice = None;
        thread::spawn(move || {
            let result = (|| -> Reply<String> {
                let mut db = Library::open(dir).map_err(err)?;
                let (mut fresh, mut old, mut failed) = (0usize, 0usize, 0usize);
                for path in paths {
                    let name = path
                        .file_name()
                        .and_then(|v| v.to_str())
                        .unwrap_or_default();
                    if !path.is_file()
                        || path.metadata().map_or(true, |m| m.len() > 96 * 1024 * 1024)
                        || !matches!(
                            path.extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_lowercase()
                                .as_str(),
                            "epub"
                                | "txt"
                                | "text"
                                | "fbz"
                                | "fb2"
                                | "md"
                                | "mdown"
                                | "markdown"
                                | "pdf"
                                | "cbz"
                                | "zip"
                                | "docx"
                        )
                    {
                        failed += 1;
                        continue;
                    }
                    let result = std::fs::read(&path)
                        .ok()
                        .and_then(|data| db.add(name, data).ok())
                        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                    let Some(v) = result else {
                        failed += 1;
                        continue;
                    };
                    for item in v["items"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or(std::slice::from_ref(&v))
                    {
                        if item["fresh"] == true {
                            fresh += 1
                        } else {
                            old += 1
                        }
                    }
                    failed += v["errors"].as_array().map_or(0, Vec::len);
                }
                Ok(format!(
                    "{} کتاب جدید   ·   {} تکراری   ·   {} ناموفق",
                    fa(fresh),
                    fa(old),
                    fa(failed)
                ))
            })();
            let _ = tx.send(Done::Added(result));
        });
    }
    fn index(&self, id: &str) -> Reply<usize> {
        self.books
            .iter()
            .position(|b| key(b) == id)
            .ok_or_else(|| "کتاب پیدا نشد.".into())
    }
    fn open(&mut self, ui: &App, id: &str, password: &str) -> Reply<()> {
        let book = self.books[self.index(id)?].clone();
        if matches(&book, "trash") {
            return self.action(ui, "more", id);
        }
        self.library_scroll = ui.get_shelf_y();
        ui.set_modal("".into());
        let description = command(&mut self.db, json!({"op":"details","id":id}))?;
        match Reader::new(
            ui,
            &self.dir,
            book,
            description,
            &self.prefs,
            password,
            &mut self.db,
        ) {
            Ok(reader) => {
                self.reader = Some(reader);
                self.clock = Instant::now();
                Ok(())
            }
            Err(s) => {
                ui.set_mode(0);
                ui.set_panel("".into());
                self.list(ui);
                if s == "password" {
                    self.selected = id.to_owned();
                    ui.set_modal("password".into());
                    if !password.is_empty() {
                        self.message(ui, "رمز درست نبود.")
                    }
                    Ok(())
                } else {
                    Err(s)
                }
            }
        }
    }
    pub fn action(&mut self, ui: &App, code: &str, arg: &str) -> Reply<()> {
        if code == "theme" {
            ui.set_light(!ui.get_light());
            self.prefs["theme"] = json!(if ui.get_light() { "light" } else { "dark" });
            self.settings()?;
            if let Some(r) = self.reader.as_mut() {
                r.apply_style(ui)?
            }
            return Ok(());
        }
        if code == "back" {
            return self.leave(ui);
        }
        if let Some(r) = self.reader.as_mut() {
            let result = r.action(ui, code, arg, &mut self.db)?;
            if result == "back" {
                return self.leave(ui);
            }
            if !result.is_empty() {
                self.message(ui, result)
            }
            return Ok(());
        }
        if ui.get_busy() {
            return Ok(());
        }
        match code {
            "filter" => self.reset(ui, arg),
            "sort" => {
                self.sort = (self.sort + 1) % 4;
                self.offset = 0;
                ui.set_shelf_y(0.);
                self.list(ui)
            }
            "query" => {
                self.query = arg.to_owned();
                ui.set_shelf_y(0.);
                self.offset = 0;
                self.list(ui)
            }
            "morecards" => {
                self.offset += PAGE;
                ui.set_shelf_y(0.);
                self.list(ui)
            }
            "prevcards" => {
                self.offset = self.offset.saturating_sub(PAGE);
                ui.set_shelf_y(0.);
                self.list(ui)
            }
            "dismiss" => {
                ui.set_modal("".into());
                ui.set_password("".into());
                self.refresh(ui)
            }
            "add" => self.import(ui, platform::choose(ui)),
            "more" => {
                let i = self.index(arg)?;
                self.selected = arg.into();
                ui.set_selected_title(title(&self.books[i]).into());
                ui.set_modal("more".into())
            }
            "selected" => {
                ui.set_modal("".into());
                return self.action(ui, arg, &self.selected.clone());
            }
            "open" => return self.open(ui, arg, ""),
            "unlock" => {
                ui.set_password("".into());
                return self.open(ui, &self.selected.clone(), arg);
            }
            "fav" | "finish" => {
                let i = self.index(arg)?;
                let mut b = self.books[i].clone();
                if code == "fav" {
                    b["state"]["fav"] = json!(b["state"]["fav"] != true)
                } else {
                    let done = b["state"]["finished"] != true;
                    b["state"]["finished"] = json!(done);
                    b["state"]["progress"] = json!(if done { 100 } else { 0 });
                    if !done {
                        b["state"]["index"] = json!(0);
                        b["state"]["ratio"] = json!(0);
                    }
                }
                save(&mut self.db, &b)?;
                self.books[i] = b;
                self.refresh(ui);
                self.list(ui)
            }
            "trash" => {
                let i = self.index(arg)?;
                let trash = self.books[i]["trashed"] != true;
                self.db
                    .run(json!({"op":if trash{"trash"}else{"restore"},"state":[arg]}))
                    .map_err(err)?;
                self.books[i]["trashed"] = json!(trash);
                self.refresh(ui);
                self.list(ui);
                self.message(
                    ui,
                    if trash {
                        "کتاب به سطل زباله منتقل شد."
                    } else {
                        "کتاب بازیابی شد."
                    },
                )
            }
            "stats" | "goal" => {
                if code == "goal" {
                    let goal =
                        self.prefs["goal"].as_i64().unwrap_or(20) + arg.parse::<i64>().unwrap_or(0);
                    self.prefs["goal"] = json!(goal.clamp(5, 300));
                    self.settings()?;
                    self.goal(ui)
                }
                self.report(ui);
                ui.set_modal("stats".into())
            }
            "editgroup" => {
                if let Some(name) = self.section.strip_prefix("g:") {
                    ui.set_group_name(name.into());
                    ui.set_modal("change-group".into());
                }
            }
            "renamegroup" => self.change_group(ui, Some(arg))?,
            "dropgroup" if ui.get_modal() == "drop-group" => self.change_group(ui, None)?,
            "group" => {
                self.selected = arg.into();
                ui.set_modal("group".into());
                ui.set_group_name("".into());
                self.refresh(ui)
            }
            "membership" | "newgroup" => {
                let name = arg.trim();
                if name.is_empty() || name.chars().count() > 40 {
                    return Err("نامی بین ۱ تا ۴۰ حرف وارد کنید.".into());
                }
                let mut prefs = self.prefs.clone();
                let names = prefs["groups"].as_array_mut().unwrap();
                if code == "newgroup" {
                    if names.iter().any(|v| v == name) {
                        return Err("این مجموعه از قبل وجود دارد.".into());
                    }
                    names.push(json!(name));
                }
                let mut updates = vec![];
                if !self.selected.is_empty() {
                    let i = self.index(&self.selected)?;
                    let mut row = self.books[i].clone();
                    let mut list = row["state"]["groups"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    if list.iter().any(|v| v == name) {
                        list.retain(|v| v != name)
                    } else {
                        list.push(json!(name))
                    }
                    row["state"]["groups"] = json!(list);
                    updates.push((i, row))
                }
                let change: Vec<Value> = updates
                    .iter()
                    .map(|(_, v)| json!({"id":v["id"],"state":v["state"]}))
                    .collect();
                self.db
                    .run(json!({"op":"batch","state":{"books":change,"prefs":prefs}}))
                    .map_err(err)?;
                self.prefs = prefs;
                for (i, b) in updates {
                    self.books[i] = b
                }
                ui.set_modal("".into());
                if self.selected.is_empty() {
                    self.reset(ui, &format!("g:{name}"))
                } else {
                    self.refresh(ui);
                    self.list(ui)
                }
            }
            "settings" => ui.set_modal("settings".into()),
            "backup" => {
                ui.set_modal("".into());
                ui.set_busy(true);
                ui.set_status("در حال پشتیبان‌گیری…".into());
                self.notice = None;
                let tx = self.tx.clone();
                let dir = self.dir.clone();
                thread::spawn(move || {
                    let r = Library::open(dir)
                        .map_err(err)
                        .and_then(|mut db| command(&mut db, json!({"op":"snapshot"})))
                        .map(|data| data["path"].as_str().unwrap_or_default().to_owned());
                    let _ = tx.send(Done::Snapshot(r));
                });
            }
            "cache" => {
                self.db.run(json!({"op":"clearCache"})).map_err(err)?;
                self.images.clear();
                self.queued.clear();
                ui.set_modal("".into());
                self.list(ui);
                self.message(ui, "حافظهٔ جلدها پاک شد.")
            }
            _ => {}
        }
        Ok(())
    }
    fn track(&mut self, ui: &App) -> Reply<()> {
        let seconds = self.clock.elapsed().as_secs_f64().min(16.);
        self.clock = Instant::now();
        if ui.window().is_minimized() || !platform::focused(ui) {
            return Ok(());
        }
        let today = platform::today();
        if self.prefs["date"] != today {
            self.prefs["date"] = json!(&today);
            self.prefs["seconds"] = json!(0)
        }
        for k in ["seconds", "lifetime"] {
            self.prefs[k] = json!(self.prefs[k].as_f64().unwrap_or(0.) + seconds)
        }
        self.prefs["history"][today] = self.prefs["seconds"].clone();
        self.settings()
    }
    pub fn leave(&mut self, ui: &App) -> Reply<()> {
        if self.reader.is_none() {
            return Ok(());
        }
        let tracked = self.track(ui);
        let reader = self.reader.as_mut().unwrap();
        reader.persist(&mut self.db)?;
        let reader = self.reader.take().unwrap();
        let i = self.index(key(&reader.book))?;
        self.books[i] = reader.book.clone();
        drop(reader);
        ui.set_panel("".into());
        ui.set_mode(0);
        ui.set_sheet(Image::default());
        ui.set_page_text("".into());
        ui.set_entries(rows(vec![]));
        self.refresh(ui);
        self.list(ui);
        ui.set_shelf_y(self.library_scroll);
        tracked
    }
    pub fn poll(&mut self, ui: &App) -> Reply<()> {
        if self.notice.is_some_and(|t| Instant::now() > t) {
            ui.set_status("".into());
            self.notice = None
        }

        for _ in 0..6 {
            let Ok(msg) = self.rx.try_recv() else { break };
            match msg {
                Done::Cover(id, img) => {
                    if let Some(img) = img {
                        if !self.queued.contains(&id) {
                            continue;
                        }
                        let picture = img.image();
                        let cards = ui.get_cards();
                        if let Some((idx, mut card)) = cards
                            .iter()
                            .enumerate()
                            .find(|(_, card)| card.key.as_str() == id)
                        {
                            card.cover = picture.clone();
                            card.has_cover = true;
                            cards.set_row_data(idx, card);
                        }
                        self.images.insert(id, picture);
                    }
                }
                Done::Added(r) => {
                    ui.set_busy(false);
                    self.message(ui, r.unwrap_or_else(|e| e));
                    self.books = command(&mut self.db, json!({"op":"library"}))?["books"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    self.reset(ui, "all");
                }
                Done::Snapshot(r) => {
                    ui.set_busy(false);
                    ui.set_status("".into());
                    ui.set_report(
                        match r {
                            Ok(path) => format!("پشتیبان ذخیره شد.\n{path}"),
                            Err(e) => e,
                        }
                        .into(),
                    );
                    ui.set_modal("message".into());
                }
            }
        }
        if let Some(r) = self.reader.as_mut() {
            let event = r.poll(ui, &mut self.db)?;
            if event == "back" {
                return self.leave(ui);
            }
            if !event.is_empty() {
                self.message(ui, event)
            }
            if self.clock.elapsed().as_secs() >= 12 {
                self.track(ui)?
            }
        }
        Ok(())
    }
}
use slint::ComponentHandle;
