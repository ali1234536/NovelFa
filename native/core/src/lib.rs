mod formats;
pub use formats::decode as decode_text;
mod shelf;

use formats::Book;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct Library {
    base: PathBuf,
    db: Connection,
}
impl Library {
    pub fn open(base: PathBuf) -> Result<Self> {
        fs::create_dir_all(&base)?;
        let db = Connection::open(base.join("shelf.sqlite"))?;
        db.execute_batch("PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS books(id TEXT PRIMARY KEY, info TEXT NOT NULL, state TEXT NOT NULL DEFAULT '{}');
            CREATE TABLE IF NOT EXISTS fonts(id TEXT PRIMARY KEY,name TEXT NOT NULL,data BLOB NOT NULL);
            CREATE TABLE IF NOT EXISTS prefs(key TEXT PRIMARY KEY, data TEXT NOT NULL);")?;
        if db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? < 2 {
            db.execute_batch(include_str!("catalog.sql"))?;
        }
        Ok(Self { db, base })
    }
    fn file(&self, id: &str) -> PathBuf {
        self.base.join(format!("{id}.book"))
    }
    pub fn add(&mut self, name: &str, mut data: Vec<u8>) -> Result<Vec<u8>> {
        if matches!(
            name.rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "ttf" | "otf"
        ) {
            return self.user_font(name, &data);
        }
        if name.to_ascii_lowercase().ends_with(".zip") {
            let files = formats::bundle(&data)?;
            if files.is_empty() {
                return self.add(&format!("{}.cbz", &name[..name.len() - 4]), data);
            }
            let mut items = vec![];
            let mut errors = vec![];
            for (file, body) in files {
                match self.add(&file, body) {
                    Ok(response) => items.push(serde_json::from_slice::<Value>(&response)?),
                    Err(e) => errors.push(format!("{file} · {e}")),
                }
            }
            return Ok(serde_json::to_vec(&json!({"items":items,"errors":errors}))?);
        }
        let book = formats::parse(name, &mut data)?;
        let path = self.file(&book.id);
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if !path.exists() {
            let tmp = path.with_extension("part");
            fs::write(&tmp, &data)?;
            fs::rename(tmp, &path)?;
        }
        let fresh = tx.execute(
            "INSERT OR IGNORE INTO books(id,info) VALUES(?1,?2)",
            params![book.id, serde_json::to_string(&book)?],
        )? == 1;
        tx.commit()?;
        Ok(serde_json::to_vec(&json!({"id":book.id,"fresh":fresh}))?)
    }
    pub fn run(&mut self, req: Value) -> Result<Vec<u8>> {
        let op = req["op"].as_str().unwrap_or("");
        match op {
            "fonts" => return self.font_names(),
            "start" => return self.start(),
            "snapshot" => return self.snapshot(),
            "library" => return self.shelf(std::time::Instant::now()),
            "batch" => return self.batch(&req["state"]),
            "trash" | "restore" => return self.move_books(op, &req["state"]),
            "clearCache" => {
                self.db.execute("DELETE FROM covers", [])?;
                return Ok(b"true".to_vec());
            }
            _ => {}
        }
        if op == "prefs" {
            self.db.execute(
                "INSERT OR REPLACE INTO prefs VALUES('settings',?1)",
                [req["state"].to_string()],
            )?;
            return Ok(b"true".to_vec());
        }
        let id = req["id"]
            .as_str()
            .filter(|v| shelf::valid(v))
            .ok_or("شناسهٔ کتاب معتبر نیست.")?;
        match op {
            "font" => {
                return Ok(self
                    .db
                    .query_row("SELECT data FROM fonts WHERE id=?1", [id], |r| {
                        r.get::<_, Vec<u8>>(0)
                    })?)
            }
            "forgetFont" => {
                self.db.execute("DELETE FROM fonts WHERE id=?1", [id])?;
            }
            "thumb" => {
                let input = req["state"]
                    .as_str()
                    .filter(|s| s.len() <= 160000 && s.starts_with("data:image/jpeg;base64,"))
                    .ok_or("تصویر نامعتبر")?;
                self.db.execute("INSERT OR REPLACE INTO covers SELECT id,?2 FROM books WHERE id=?1 AND json_extract(info,'$.kind')='pdf'",params![id,input.as_bytes()])?;
            }
            "details" => return self.detail(id),
            "range" => return self.range(id, &req),
            "cover" => return self.cover(id),
            "save" => {
                self.db.execute(
                    "UPDATE books SET state=?2 WHERE id=?1",
                    params![id, req["state"].to_string()],
                )?;
            }
            "remove" => {
                let path = self.file(id);
                let tx = self
                    .db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let removed = tx.execute(
                    "DELETE FROM books WHERE id=?1 AND id IN (SELECT id FROM trash)",
                    [id],
                )?;
                if removed == 0 {
                    return Err("ابتدا کتاب را به سطل زباله منتقل کنید.".into());
                }
                tx.commit()?;
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
            "read" | "image" => {
                let raw: String =
                    self.db
                        .query_row("SELECT info FROM books WHERE id=?1", [id], |row| row.get(0))?;
                let book: Book = serde_json::from_str(&raw)?;
                return formats::content(
                    fs::File::open(self.file(id))?,
                    &book,
                    op,
                    req["index"].as_u64().unwrap_or_default() as usize,
                    req["src"].as_str().unwrap_or_default(),
                );
            }
            _ => return Err("درخواست نامعتبر است.".into()),
        }
        Ok(b"true".to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistence() {
        let dir = std::env::temp_dir().join(format!("nf-test-{}", std::process::id()));
        let mut shelf = Library::open(dir.clone()).unwrap();
        let text = "شبِ مهتابی\n".repeat(4500).into_bytes();
        let a: Value =
            serde_json::from_slice(&shelf.add("اول.txt", text.clone()).unwrap()).unwrap();
        let id = &a["id"];
        let duplicate: Value =
            serde_json::from_slice(&shelf.add("دوم.txt", text.clone()).unwrap()).unwrap();
        assert_eq!(duplicate["fresh"], false);
        shelf
            .run(json!({"op":"save","id":id,"state":{"index":1,"fav":true}}))
            .unwrap();
        drop(shelf);
        let mut shelf = Library::open(dir.clone()).unwrap();
        let result: Value =
            serde_json::from_slice(&shelf.run(json!({"op":"library"})).unwrap()).unwrap();
        assert_eq!(result["books"][0]["state"]["index"], 1);
        let mut whole = vec![];
        for i in 0..result["books"][0]["count"].as_u64().unwrap() {
            whole.extend(shelf.run(json!({"op":"read","id":id,"index":i})).unwrap());
        }
        assert_eq!(whole, text);
        assert!(shelf.run(json!({"op":"remove","id":"../../"})).is_err());
        assert!(shelf.run(json!({"op":"remove","id":id})).is_err());
        shelf.run(json!({"op":"trash","state":[id]})).unwrap();
        shelf.run(json!({"op":"remove","id":id})).unwrap();
        assert!(!shelf.file(id.as_str().unwrap()).exists());
        drop(shelf);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    fn reply(db: &mut Library, req: Value) -> Value {
        serde_json::from_slice(&db.run(req).unwrap()).unwrap()
    }
    #[test]
    fn beta1_upgrade_and_rollback() {
        let dir = std::env::temp_dir().join(format!("nf-migrate-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let db = Connection::open(dir.join("shelf.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE books(id TEXT PRIMARY KEY,info TEXT NOT NULL,state TEXT NOT NULL DEFAULT '{}');
            CREATE TABLE prefs(key TEXT PRIMARY KEY,data TEXT NOT NULL);
            INSERT INTO prefs VALUES('settings','{\"initialized\":true,\"goal\":55}');").unwrap();
        let id = "a".repeat(64);
        let info = json!({"id":id,"title":"قدیمی","author":"","kind":"txt","cover":"","chapters":[{"label":"","path":"0:4"}]});
        db.execute(
            "INSERT INTO books VALUES(?1,?2,?3)",
            params![
                id,
                info.to_string(),
                r#"{"fav":true,"marks":[{"text":"kept"}]}"#
            ],
        )
        .unwrap();
        drop(db);
        fs::write(dir.join(format!("{id}.book")), b"Book").unwrap();
        let mut db = Library::open(dir.clone()).unwrap();
        let data = reply(&mut db, json!({"op":"start"}));
        assert_eq!(data["books"].as_array().unwrap().len(), 1);
        assert!(data["books"][0].get("chapters").is_none());
        assert_eq!(data["books"][0]["count"], 1);
        assert_eq!(data["prefs"]["goal"], 55);
        let detail = reply(&mut db, json!({"op":"details","id":id}));
        assert_eq!(detail["chapters"], info["chapters"]);
        assert_eq!(
            db.run(json!({"op":"range","id":id,"begin":1,"end":4}))
                .unwrap(),
            b"ook"
        );
        assert!(db
            .run(json!({"op":"range","id":id,"begin":0,"end":5}))
            .is_err());
        assert!(db.run(json!({"op":"batch","state":{"books":[{"id":id,"state":{}},{"id":"bad","state":{}}]}})).is_err());
        reply(&mut db, json!({"op":"trash","state":[id]}));
        drop(db);
        let mut db = Library::open(dir.clone()).unwrap();
        assert_eq!(
            reply(&mut db, json!({"op":"library"}))["books"][0]["trashed"],
            true
        );
        reply(&mut db, json!({"op":"restore","state":[id]}));
        assert_eq!(
            reply(&mut db, json!({"op":"library"}))["books"][0]["state"]["marks"][0]["text"],
            "kept"
        );
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn snapshot_reopens_independently() {
        let root = std::env::temp_dir().join(format!("nf-snapshot-{}", std::process::id()));
        let mut db = Library::open(root.join("library")).unwrap();
        let data = reply(&mut db, json!({"op":"start"}));
        let id = &data["books"][0]["id"];
        let copy = reply(&mut db, json!({"op":"snapshot"}));
        assert_eq!(copy["count"], 5);
        let mut restored = Library::open(copy["path"].as_str().unwrap().into()).unwrap();
        let req = json!({"op":"read","id":id,"index":0});
        assert_eq!(restored.run(req.clone()).unwrap(), db.run(req).unwrap());
        reply(&mut db, json!({"op":"trash","state":[id]}));
        assert!(reply(&mut restored, json!({"op":"start"}))["books"][0]
            .get("trashed")
            .is_none());
        drop(db);
        drop(restored);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn first_run_and_cover_cache() {
        let dir = std::env::temp_dir().join(format!("nf-seed-{}", std::process::id()));
        let mut db = Library::open(dir.clone()).unwrap();
        for _ in 0..2 {
            let data = reply(&mut db, json!({"op":"start"}));
            assert_eq!(data["books"].as_array().unwrap().len(), 5);
            let req = json!({"op":"cover","id":data["books"][0]["id"]});
            assert_eq!(db.run(req.clone()).unwrap(), db.run(req).unwrap());
            assert_eq!(
                db.db
                    .query_row("SELECT count(*) FROM covers", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                1
            );
            reply(&mut db, json!({"op":"clearCache"}));
            assert_eq!(
                db.db
                    .query_row("SELECT count(*) FROM covers", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                0
            );
        }
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }
}

impl Library {
    pub fn text_source(&self, id: &str) -> Result<Vec<String>> {
        if !shelf::valid(id) {
            return Err("شناسه".into());
        }
        let raw: String = self
            .db
            .query_row("SELECT info FROM books WHERE id=?1", [id], |row| row.get(0))?;
        let b: Book = serde_json::from_str(&raw)?;
        if !matches!(b.kind.as_str(), "txt" | "docx" | "md" | "fb2" | "fbz") {
            return Err("متن".into());
        }
        let data = fs::read_to_string(self.file(id))?;
        b.chapters
            .iter()
            .map(|ch| {
                let (a, z) = ch.path.split_once(':').ok_or("قسمت")?;
                Ok(data
                    .get(a.parse::<usize>()?..z.parse::<usize>()?)
                    .ok_or("قسمت")?
                    .to_owned())
            })
            .collect()
    }
}
