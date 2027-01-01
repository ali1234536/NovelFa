use super::*;
use percent_encoding::percent_decode_str;
use roxmltree::{Document, ParsingOptions};
use std::{
    collections::HashMap,
    io::{Cursor, Read, Seek},
};
use zip::ZipArchive;

const MB: u64 = 1024 * 1024;
const INVALID: &str = "ساختار فایل کتاب معتبر نیست.";
type Archive<R> = ZipArchive<R>;

#[derive(Serialize, Deserialize, Debug)]
pub struct Chapter {
    pub path: String,
    pub label: String,
}

#[derive(Serialize, Deserialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: String,
    pub kind: String,
    pub cover: String,
    pub chapters: Vec<Chapter>,
}

fn path(base: &str, child: &str) -> Option<String> {
    let raw = child.split(['?', '#']).next()?;
    let decoded = percent_decode_str(raw)
        .decode_utf8()
        .ok()?
        .replace('\\', "/");
    if decoded.contains(':') || decoded.contains('\0') || decoded.starts_with("//") {
        return None;
    }
    let mut parts: Vec<&str> = if decoded.starts_with('/') {
        vec![]
    } else {
        base.rsplit_once('/')
            .map(|(p, _)| p.split('/').collect())
            .unwrap_or_default()
    };
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

fn read<R: Read + Seek>(z: &mut Archive<R>, entry: &str, limit: u64) -> Result<Vec<u8>> {
    let file = z.by_name(entry).map_err(|_| "بخشی از کتاب پیدا نشد.")?;
    if file.size() > limit {
        return Err("حجم این بخش بیشتر از حد مجاز است.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(INVALID.into());
    }
    Ok(bytes)
}
pub fn decode(data: &[u8]) -> String {
    if let Some((encoding, start)) = encoding_rs::Encoding::for_bom(data) {
        return encoding.decode(&data[start..]).0.into_owned();
    }
    match std::str::from_utf8(data) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1256.decode(data).0.into_owned(),
    }
}
fn xml(text: &str) -> Result<Document<'_>> {
    Ok(Document::parse_with_options(
        text,
        ParsingOptions {
            nodes_limit: 150000,
            ..Default::default()
        },
    )
    .map_err(|_| "ساختار فهرست EPUB قابل خواندن نیست.")?)
}
fn tag_text(node: roxmltree::Node) -> String {
    node.descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(260)
        .collect()
}
fn toc<R: Read + Seek>(z: &mut Archive<R>, file: &str) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    let data = decode(&read(z, file, 3 * MB)?).replace("&nbsp;", " ");
    let data = data
        .find("<!DOCTYPE")
        .and_then(|i| data[i..].find('>').map(|j| data[i + j + 1..].to_string()))
        .unwrap_or(data);
    let doc = xml(&data)?;
    for n in doc
        .descendants()
        .filter(|n| n.has_tag_name("a") || n.has_tag_name("navPoint"))
    {
        let (src, label) = if n.has_tag_name("a") {
            (n.attribute("href"), Some(n))
        } else {
            (
                n.children()
                    .find(|c| c.has_tag_name("content"))
                    .and_then(|c| c.attribute("src")),
                n.children().find(|c| c.has_tag_name("navLabel")),
            )
        };
        if let (Some(p), Some(t)) = (src.and_then(|s| path(file, s)), label) {
            let l = tag_text(t);
            if !l.is_empty() {
                map.entry(p).or_insert(l);
            }
        }
    }
    Ok(map)
}
fn epub<R: Read + Seek>(z: &mut Archive<R>, book: &mut Book) -> Result<()> {
    let container = read(z, "META-INF/container.xml", MB)
        .ok()
        .map(|s| decode(&s));
    let opf = container
        .as_deref()
        .and_then(|s| xml(s).ok())
        .and_then(|d| {
            d.descendants()
                .find(|n| n.has_tag_name("rootfile"))
                .and_then(|n| n.attribute("full-path"))
                .map(str::to_owned)
        })
        .or_else(|| {
            z.file_names()
                .find(|p| p.to_lowercase().ends_with(".opf"))
                .map(str::to_owned)
        })
        .ok_or(INVALID)?;
    let raw = decode(&read(z, &opf, 5 * MB)?);
    let doc = xml(&raw)?;
    for (name, field) in [("title", &mut book.title), ("creator", &mut book.author)] {
        if let Some(value) = doc
            .descendants()
            .find(|n| n.has_tag_name(name))
            .map(tag_text)
            .filter(|v| !v.is_empty())
        {
            *field = value;
        }
    }
    let cover = doc
        .descendants()
        .find(|n| n.has_tag_name("meta") && n.attribute("name") == Some("cover"))
        .and_then(|n| n.attribute("content"));
    let mut items = HashMap::new();
    let mut nav = String::new();
    let mut ncx = String::new();
    let mut first_image = String::new();
    for item in doc.descendants().filter(|n| n.has_tag_name("item")) {
        let Some(id) = item.attribute("id") else {
            continue;
        };
        let Some(p) = item.attribute("href").and_then(|s| path(&opf, s)) else {
            continue;
        };
        let mime = item.attribute("media-type").unwrap_or("");
        let prop = |name: &str| {
            item.attribute("properties")
                .unwrap_or("")
                .split_whitespace()
                .any(|s| s == name)
        };
        if prop("nav") {
            nav = p.clone();
        }
        if mime.contains("ncx") {
            ncx = p.clone();
        }
        if mime.starts_with("image/") && !mime.contains("svg") {
            if first_image.is_empty() {
                first_image = p.clone();
            }
            if prop("cover-image")
                || Some(id) == cover
                || (book.cover.is_empty() && p.to_lowercase().contains("cover"))
            {
                book.cover = p.clone();
            }
        }
        items.insert(id, p);
    }
    if book.cover.is_empty() {
        book.cover = first_image;
    }
    let mut names = toc(z, &nav).unwrap_or_default();
    if names.is_empty() {
        names = toc(z, &ncx).unwrap_or_default();
    }
    for item in doc.descendants().filter(|n| n.has_tag_name("itemref")) {
        if let Some(p) = item.attribute("idref").and_then(|id| items.get(id)) {
            if z.index_for_name(p).is_some() {
                book.chapters.push(Chapter {
                    path: p.clone(),
                    label: names.get(p).cloned().unwrap_or_default(),
                });
            }
        }
    }
    Ok(())
}

pub fn parse(filename: &str, bytes: &mut Vec<u8>) -> Result<Book> {
    if bytes.is_empty() || bytes.len() > 96 * MB as usize {
        return Err("حجم فایل باید بین یک بایت و ۹۶ مگابایت باشد.".into());
    }
    let (title, ext) = filename.rsplit_once('.').ok_or(INVALID)?;
    let mut book = Book {
        id: format!("{:x}", Sha256::digest(&*bytes)),
        title: title.chars().take(240).collect(),
        kind: ext.to_ascii_lowercase(),
        author: String::new(),
        cover: String::new(),
        chapters: vec![],
    };
    match book.kind.as_str() {
        "txt" | "text" | "md" | "mdown" | "markdown" | "docx" | "fb2" | "fbz" => {
            let txt = match book.kind.as_str() {
                "docx" | "fb2" | "fbz" => document_text(&book.kind, bytes, &mut book.title)?,
                "mdown" | "markdown" => {
                    book.kind = "md".into();
                    decode(bytes)
                }
                "text" => {
                    book.kind = "txt".into();
                    decode(bytes)
                }
                _ => decode(bytes),
            };
            if txt.trim().is_empty() || txt.contains('\0') {
                return Err("فایل متنی خالی یا ناخوانا است.".into());
            }
            let mut start = 0;
            for (offset, c) in txt.char_indices() {
                if offset - start >= 24000 || (offset - start >= 15000 && c == '\n') {
                    book.chapters.push(Chapter {
                        path: format!("{start}:{offset}"),
                        label: String::new(),
                    });
                    start = offset;
                }
            }
            book.chapters.push(Chapter {
                path: format!("{}:{}", start, txt.len()),
                label: String::new(),
            });
            *bytes = txt.into_bytes();
        }
        "pdf" => {
            if !bytes
                .iter()
                .take(1024)
                .copied()
                .collect::<Vec<_>>()
                .windows(5)
                .any(|v| v == b"%PDF-")
            {
                return Err(INVALID.into());
            }
            return Ok(book);
        }
        "epub" | "cbz" => {
            let mut z = Archive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
            if z.len() > 40000 {
                return Err("تعداد فایل‌های داخل کتاب بیش از حد است.".into());
            }
            if book.kind == "epub" {
                epub(&mut z, &mut book)?;
            } else {
                let mut images: Vec<_> = z
                    .file_names()
                    .filter(|p| !p.starts_with("__MACOSX/") && is_image(p))
                    .map(str::to_owned)
                    .collect();
                images.sort_by_cached_key(|p| numeric_key(p));
                book.cover = images.first().cloned().unwrap_or_default();
                book.chapters = images
                    .into_iter()
                    .map(|path| Chapter {
                        path,
                        label: String::new(),
                    })
                    .collect();
            }
        }
        _ => return Err("این نوع فایل پشتیبانی نمی‌شود.".into()),
    }
    if book.chapters.is_empty() || book.chapters.len() > 12000 {
        return Err("بخش قابل خواندن پیدا نشد یا تعداد بخش‌ها بیش از حد است.".into());
    }
    Ok(book)
}
fn numeric_key(p: &str) -> String {
    let mut k = String::new();
    let mut digits = String::new();
    for c in p.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() {
                k.push_str(&format!("{digits:0>16}"));
                digits.clear();
            }
            k.push(c.to_ascii_lowercase());
        }
    }
    k
}
fn is_image(p: &str) -> bool {
    matches!(
        p.rsplit('.').next().unwrap_or("").to_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "avif"
    )
}
pub fn content(
    mut f: fs::File,
    book: &Book,
    op: &str,
    index: usize,
    resource: &str,
) -> Result<Vec<u8>> {
    if op == "cover" {
        return read(&mut Archive::new(f)?, &book.cover, 12 * MB);
    }
    if book.kind == "pdf" && op == "read" {
        let mut pdf = vec![];
        f.read_to_end(&mut pdf)?;
        return Ok(pdf);
    }
    let ch = book.chapters.get(index).ok_or(INVALID)?;
    if matches!(book.kind.as_str(), "txt" | "md" | "docx" | "fb2" | "fbz") {
        let (from, to) = ch.path.split_once(':').ok_or(INVALID)?;
        let start = from.parse::<u64>()?;
        f.seek(std::io::SeekFrom::Start(start))?;
        let mut out = vec![];
        f.take(to.parse::<u64>()?.saturating_sub(start))
            .read_to_end(&mut out)?;
        return Ok(out);
    }
    let mut z = Archive::new(f)?;
    if op == "image" {
        let p = path(&ch.path, resource)
            .filter(|s| is_image(s))
            .ok_or(INVALID)?;
        return read(&mut z, &p, 16 * MB);
    }
    if book.kind == "cbz" {
        return read(&mut z, &ch.path, 24 * MB);
    }
    Ok(decode(&read(&mut z, &ch.path, 8 * MB)?).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert_eq!(
            path("OEBPS/text/a.xhtml", "../b%20h.jpg#d").unwrap(),
            "OEBPS/b h.jpg"
        );
        for s in [
            "../c",
            "https://host/test",
            "%2e%2e/c",
            "//host/test",
            "file:///a",
        ] {
            assert!(path("a", s).is_none());
        }
    }
    #[test]
    fn numeric() {
        assert!(numeric_key("2.jpg") < numeric_key("10.jpg"));
    }
    #[test]
    fn invalid() {
        for name in ["x.pdf", "x.epub", "x.cbz", "x.bat"] {
            assert!(parse(name, &mut vec![1, 2, 3]).is_err())
        }
    }
}

// Never unpack user paths to disk. Limit both member count and actual inflated data.
pub fn bundle(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    if data.len() > 96 * MB as usize {
        return Err(INVALID.into());
    }
    let mut archive = Archive::new(Cursor::new(data)).map_err(|_| INVALID)?;
    if archive.len() > 40000 {
        return Err(INVALID.into());
    }
    let mut names: Vec<_> = archive
        .file_names()
        .filter(|p| {
            !p.starts_with("__MACOSX/")
                && matches!(
                    p.rsplit('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "epub"
                        | "cbz"
                        | "txt"
                        | "text"
                        | "pdf"
                        | "docx"
                        | "fb2"
                        | "fbz"
                        | "md"
                        | "markdown"
                        | "mdown"
                )
        })
        .map(str::to_owned)
        .collect();
    if names.len() > 250 {
        return Err("حداکثر ۲۵۰ کتاب در هر ZIP پذیرفته می‌شود.".into());
    }
    names.sort_by_cached_key(|s| numeric_key(s));
    let mut remaining = 192 * MB;
    let mut books = vec![];
    for path in names {
        let bytes = read(&mut archive, &path, remaining.min(96 * MB))?;
        remaining -= bytes.len() as u64;
        books.push((
            path.rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_owned(),
            bytes,
        ));
    }
    Ok(books)
}

fn document_text(kind: &str, bytes: &[u8], title: &mut String) -> Result<String> {
    let raw = match kind {
        "docx" => read(
            &mut Archive::new(Cursor::new(bytes))?,
            "word/document.xml",
            24 * MB,
        )?,
        "fbz" => {
            let mut z = Archive::new(Cursor::new(bytes))?;
            let path = z
                .file_names()
                .find(|p| p.to_ascii_lowercase().ends_with(".fb2"))
                .ok_or(INVALID)?
                .to_owned();
            read(&mut z, &path, 24 * MB)?
        }
        "fb2" if bytes.len() <= 24 * MB as usize => bytes.to_vec(),
        _ => return Err(INVALID.into()),
    };
    let text = decode(&raw);
    let doc = xml(&text)?;
    let mut out = String::new();
    if kind == "docx" {
        for p in doc.descendants().filter(|n| n.has_tag_name("p")) {
            for n in p.descendants().filter(|n| {
                n.is_element() && n.ancestors().find(|x| x.has_tag_name("p")) == Some(p)
            }) {
                match n.tag_name().name() {
                    "t" => out.push_str(n.text().unwrap_or("")),
                    "tab" => out.push('\t'),
                    "br" | "cr" => out.push('\n'),
                    _ => {}
                }
            }
            out.push_str("\n\n");
        }
    } else {
        if let Some(name) = doc
            .descendants()
            .find(|n| n.has_tag_name("book-title"))
            .map(tag_text)
            .filter(|s| !s.is_empty())
        {
            *title = name
        }
        for n in doc
            .descendants()
            .filter(|n| n.is_text() && n.ancestors().any(|x| x.has_tag_name("body")))
        {
            out.push_str(n.text().unwrap_or(""));
            if n.next_sibling().is_none()
                && n.parent()
                    .is_some_and(|p| p.has_tag_name("p") || p.has_tag_name("v"))
            {
                out.push_str("\n\n")
            }
        }
    }
    Ok(out)
}
