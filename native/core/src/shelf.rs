use super::*;
use std::io::{Read, Seek, SeekFrom};
use std::time::Instant;

pub fn valid(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Library {
    fn prefs(&self) -> Result<Value> {
        let prefs: String = self.db.query_row(
            "SELECT coalesce((SELECT data FROM prefs WHERE key='settings'),'{}')",
            [],
            |r| r.get(0),
        )?;
        Ok(serde_json::from_str(&prefs)?)
    }

    // First launch takes a single native request. If interrupted, INSERT OR IGNORE
    // makes seeding idempotent and initialized is set only after all five imports.
    pub fn start(&mut self) -> Result<Vec<u8>> {
        let begin = Instant::now();
        let mut prefs = self.prefs()?;
        if prefs["initialized"] != true {
            for data in [
                &include_bytes!("../../assets/samples/4.epub")[..],
                include_bytes!("../../assets/samples/3.epub"),
                include_bytes!("../../assets/samples/2.epub"),
                include_bytes!("../../assets/samples/1.epub"),
                include_bytes!("../../assets/samples/0.epub"),
            ] {
                self.add("sample.epub", data.to_vec())?;
            }
            prefs["initialized"] = json!(true);
            self.run(json!({"op":"prefs","state":prefs}))?;
        }
        self.shelf(begin)
    }
    pub fn shelf(&self, begin: Instant) -> Result<Vec<u8>> {
        let mut stmt=self.db.prepare("SELECT c.summary,b.state,t.id IS NOT NULL, EXISTS (SELECT 1 FROM covers WHERE id=b.id) FROM books b JOIN catalog c ON c.id=b.id LEFT JOIN trash t ON t.id=b.id ORDER BY b.rowid DESC")?;
        let mut rows = stmt.query([])?;
        let mut books = Vec::new();
        while let Some(row) = rows.next()? {
            let mut info: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
            info["state"] = serde_json::from_str(&row.get::<_, String>(1)?)?;
            if row.get::<_, bool>(2)? {
                info["trashed"] = Value::Bool(true)
            }
            if info["kind"] == "pdf" && row.get::<_, bool>(3)? {
                info["cover"] = json!("thumb")
            }
            books.push(info);
        }
        let prefs = self.prefs()?;
        Ok(serde_json::to_vec(
            &json!({"books":books,"prefs":prefs,"listMs":begin.elapsed().as_secs_f64()*1000.0}),
        )?)
    }
    pub fn detail(&self, id: &str) -> Result<Vec<u8>> {
        let raw: String = self
            .db
            .query_row("SELECT info FROM books WHERE id=?1", [id], |r| r.get(0))?;
        let mut book: Value = serde_json::from_str(&raw)?;
        book["length"] = json!(fs::metadata(self.file(id))?.len());
        Ok(serde_json::to_vec(&book)?)
    }
    pub fn range(&self, id: &str, req: &Value) -> Result<Vec<u8>> {
        let start = req["begin"].as_u64().ok_or("begin")?;
        let end = req["end"].as_u64().ok_or("end")?;
        let mut f = fs::File::open(self.file(id))?;
        if start >= end || end - start > 2 * 1024 * 1024 || end > f.metadata()?.len() {
            return Err("بازهٔ نامعتبر".into());
        }
        f.seek(SeekFrom::Start(start))?;
        let mut data = vec![0; (end - start) as usize];
        f.read_exact(&mut data)?;
        Ok(data)
    }
    // Group changes and their settings must survive a crash together.
    pub fn batch(&mut self, data: &Value) -> Result<Vec<u8>> {
        let tx = self.db.transaction()?;
        for row in data["books"].as_array().ok_or("books")? {
            let id = row["id"].as_str().filter(|s| valid(s)).ok_or("id")?;
            if !row["state"].is_object() {
                return Err("state".into());
            }
            if tx.execute(
                "UPDATE books SET state=?2 WHERE id=?1",
                params![id, row["state"].to_string()],
            )? != 1
            {
                return Err("کتاب پیدا نشد.".into());
            }
        }
        if data["prefs"].is_object() {
            tx.execute(
                "INSERT OR REPLACE INTO prefs VALUES('settings',?1)",
                [data["prefs"].to_string()],
            )?;
        }
        tx.commit()?;
        Ok(b"true".to_vec())
    }
    pub fn move_books(&mut self, op: &str, ids: &Value) -> Result<Vec<u8>> {
        let tx = self.db.transaction()?;
        for item in ids.as_array().ok_or("books")? {
            let id = item.as_str().filter(|s| valid(s)).ok_or("id")?;
            tx.execute(
                if op == "trash" {
                    "INSERT OR IGNORE INTO trash SELECT id FROM books WHERE id=?1"
                } else {
                    "DELETE FROM trash WHERE id=?1"
                },
                [id],
            )?;
        }
        tx.commit()?;
        Ok(b"true".to_vec())
    }
    pub fn cover(&mut self, id: &str) -> Result<Vec<u8>> {
        use rusqlite::OptionalExtension;
        if let Some(bytes) = self
            .db
            .query_row("SELECT data FROM covers WHERE id=?1", [id], |r| {
                r.get::<_, Vec<u8>>(0)
            })
            .optional()?
        {
            return Ok(bytes);
        }
        let raw: String = self
            .db
            .query_row("SELECT info FROM books WHERE id=?1", [id], |r| r.get(0))?;
        let book: Book = serde_json::from_str(&raw)?;
        let data = formats::content(fs::File::open(self.file(id))?, &book, "cover", 0, "")?;
        if data.len() <= 300_000 {
            let _ = self.db.execute(
                "INSERT OR REPLACE INTO covers VALUES(?1,?2)",
                params![id, data],
            );
        }
        Ok(data)
    }
}

impl Library {
    /// An independent complete copy next to the live library. Never publishes a
    /// partial snapshot. The app lock is held by the command for this operation.
    pub fn snapshot(&mut self) -> Result<Vec<u8>> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let parent = self
            .base
            .parent()
            .ok_or("پوشهٔ پشتیبان پیدا نشد.")?
            .join("backups");
        fs::create_dir_all(&parent)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let tmp = parent.join(format!(".copy-{stamp}-{}", std::process::id()));
        let dir = parent.join(format!("NovelFa-{stamp}"));
        fs::create_dir(&tmp)?;
        let copy = || -> Result<Vec<u8>> {
            let dest = tmp.join("shelf.sqlite");
            self.db.execute(
                "VACUUM INTO ?1",
                [dest.to_str().ok_or("نام مسیر نامعتبر است.")?],
            )?;
            let snapshot = Connection::open(&dest)?;
            let ok: String = snapshot.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
            if ok != "ok" {
                return Err("خطا در بررسی پایگاه داده".into());
            }
            let mut files = snapshot.prepare("SELECT id FROM books")?;
            let mut n = 0;
            for row in files.query_map([], |row| row.get::<_, String>(0))? {
                let id = row?;
                if !valid(&id) {
                    return Err("شناسهٔ نامعتبر".into());
                }
                let file = self.file(&id);
                let size = fs::metadata(&file)?.len();
                if fs::copy(&file, tmp.join(format!("{id}.book")))? != size {
                    return Err("خطا در کپی کتاب".into());
                }
                n += 1;
            }
            drop(files);
            drop(snapshot);
            fs::rename(&tmp, &dir)?;
            Ok(serde_json::to_vec(
                &json!({"count":n,"path":dir.to_string_lossy()}),
            )?)
        };
        let result = copy();
        if result.is_err() {
            let _ = fs::remove_dir_all(tmp);
        }
        result
    }
}

impl Library {
    pub fn user_font(&mut self, name: &str, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() > 8 * 1024 * 1024
            || !(data.starts_with(b"OTTO") || data.starts_with(&[0, 1, 0, 0]))
        {
            return Err("قلم باید TTF یا OTF و حداکثر ۸ مگابایت باشد.".into());
        }
        let id = format!("{:x}", Sha256::digest(data));
        let label: String = name.chars().take(100).collect();
        self.db.execute(
            "INSERT OR IGNORE INTO fonts(id,name,data) VALUES(?1,?2,?3)",
            params![id, label, data],
        )?;
        Ok(serde_json::to_vec(&json!({"id":id,"name":label}))?)
    }
    pub fn font_names(&self) -> Result<Vec<u8>> {
        let mut stmt = self
            .db
            .prepare("SELECT id,name FROM fonts ORDER BY rowid")?;
        let mut list = vec![];
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            list.push(json!({"id":row.get::<_,String>(0)?,"name":row.get::<_,String>(1)?}));
        }
        Ok(serde_json::to_vec(&list)?)
    }
}
