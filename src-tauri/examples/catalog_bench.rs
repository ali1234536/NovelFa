// Compare the exact beta 1 list query and JSON construction to beta 2.
// No WebView, no user books, same database, warmed caches, alternating order.
use novelfa::Library;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{fs, time::Instant};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn baseline(db: &Connection) -> Result<Vec<u8>> {
    let mut stmt = db.prepare("SELECT info,state FROM books ORDER BY rowid DESC")?;
    let mut rows = stmt.query([])?;
    let mut books = vec![];
    while let Some(row) = rows.next()? {
        let mut info: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
        info["state"] = serde_json::from_str(&row.get::<_, String>(1)?)?;
        books.push(info);
    }
    let prefs: String = db.query_row(
        "SELECT coalesce((SELECT data FROM prefs WHERE key='settings'),'{}')",
        [],
        |r| r.get(0),
    )?;
    Ok(serde_json::to_vec(
        &json!({"books":books,"prefs":serde_json::from_str::<Value>(&prefs)?}),
    )?)
}
fn main() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "catalog-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis()
    ));
    let mut lib = Library::open(path.clone())?;
    let mut db = Connection::open(path.join("shelf.sqlite"))?;
    let tx = db.transaction()?;
    let chapters=(1..=100).map(|i|json!({"path":format!("OEBPS/Text/chapter{i}.xhtml"),"label":format!("فصل شمارهٔ {i}")})).collect::<Vec<_>>();
    for i in 0..500 {
        let id = format!("{i:064x}");
        let meta = json!({"id":id,"title":format!("کتاب {i}"),"author":"نویسنده","cover":"cover.jpg","kind":"epub","chapters":chapters});
        tx.execute(
            "INSERT INTO books (id,info) VALUES(?1,?2)",
            params![id, meta.to_string()],
        )?;
    }
    tx.commit()?;
    let mut times = [vec![], vec![]];
    let mut sizes = [0, 0];
    for run in 0..13 {
        for index in [run % 2, 1 - run % 2] {
            let start = Instant::now();
            let data = if index == 0 {
                baseline(&db)?
            } else {
                lib.run(json!({"op":"library"}))?
            };
            if run >= 2 {
                times[index].push(start.elapsed().as_micros())
            }
            sizes[index] = data.len();
            let decoded: Value = serde_json::from_slice(&data)?;
            assert_eq!(decoded["books"].as_array().unwrap().len(), 500);
        }
    }
    for i in 0..2 {
        times[i].sort();
        println!(
            "beta {}: {} bytes, median {} us, 11 runs",
            i + 1,
            sizes[i],
            times[i][5]
        )
    }
    drop(db);
    drop(lib);
    fs::remove_dir_all(path)?;
    Ok(())
}
