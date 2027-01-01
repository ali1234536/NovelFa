// Only files inside the current EPUB can be read. No archive names become disk paths.
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::Read,
    path::Path,
    sync::{Arc, Mutex},
};
use zip::ZipArchive;
type Output<T> = Result<T, String>;
const MB: u64 = 1024 * 1024;
struct Container {
    zip: ZipArchive<File>,
    recent: VecDeque<(usize, Arc<str>)>,
}
pub struct Epub {
    file: Mutex<Container>,
    paths: Vec<String>,
    links: HashMap<String, usize>,
}
fn get(z: &mut ZipArchive<File>, name: &str, max: u64) -> Output<Vec<u8>> {
    let member = z
        .by_name(name)
        .map_err(|_| "بخش مورد نظر در کتاب پیدا نشد.")?;
    if member.size() > max {
        return Err("حجم بخش کتاب بیش از حد مجاز است.".into());
    }
    let mut data = vec![];
    member
        .take(max + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > max {
        return Err("دادهٔ نامعتبر".into());
    }
    Ok(data)
}
fn safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 4096
        && !s.contains([':', '\\', '\0'])
        && s.split('/').all(|part| !matches!(part, "" | "." | ".."))
}
pub fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'ي' | 'ى' => Some('ی'),
            'ك' => Some('ک'),
            '\u{0640}' | '\u{064b}'..='\u{065f}' | '\u{200c}' | '\u{200d}' => None,
            _ => Some(c),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn visible_text(html: &str) -> String {
    let stripped = if let Some(pos) = html.find("<!DOCTYPE") {
        html[pos..]
            .find('>')
            .map(|offset| &html[pos + offset + 1..])
            .unwrap_or(html)
    } else {
        html
    };
    let stripped = stripped.replace("&nbsp;", " ");
    if let Ok(doc) = roxmltree::Document::parse_with_options(
        &stripped,
        roxmltree::ParsingOptions {
            nodes_limit: 150000,
            ..Default::default()
        },
    ) {
        return doc
            .descendants()
            .filter(|node| {
                node.is_text()
                    && !node
                        .ancestors()
                        .any(|n| matches!(n.tag_name().name(), "head" | "style" | "script"))
            })
            .filter_map(|n| n.text())
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut text = String::new();
    let mut tag = false;
    for ch in stripped.chars() {
        match ch {
            '<' => tag = true,
            '>' => {
                tag = false;
                text.push(' ')
            }
            _ if !tag => text.push(ch),
            _ => {}
        }
    }
    text
}
pub fn excerpt(text: &str, term: &str) -> Option<String> {
    let s = normalize(text);
    let i = s.find(term)?;
    let begin = s[..i]
        .char_indices()
        .rev()
        .nth(21)
        .map(|(offset, _)| offset)
        .unwrap_or(0);
    Some(s[begin..].chars().take(86).collect())
}
impl Epub {
    pub fn open(path: &Path, details: &Value) -> Output<Arc<Self>> {
        let paths = details["chapters"]
            .as_array()
            .ok_or("فهرست وجود ندارد")?
            .iter()
            .map(|v| v["path"].as_str().unwrap_or("").to_owned())
            .collect::<Vec<_>>();
        if paths.is_empty() || paths.iter().any(|s| !safe(s)) {
            return Err("مسیر فصل معتبر نیست.".into());
        }
        let links = paths
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), i))
            .collect();
        let zip = ZipArchive::new(File::open(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(Self {
            paths,
            links,
            file: Mutex::new(Container {
                zip,
                recent: VecDeque::new(),
            }),
        }))
    }
    pub fn chapter(&self, index: usize) -> Output<Arc<str>> {
        let mut cache = self.file.lock().map_err(|_| "خطای خواندن")?;
        if let Some((_, data)) = cache.recent.iter().find(|(i, _)| *i == index) {
            return Ok(data.clone());
        }
        let name = self.paths.get(index).ok_or("فصل نامعتبر")?;
        let data = get(&mut cache.zip, name, 8 * MB)?;
        let html: Arc<str> = novelfa_core::decode_text(&data).into();
        if cache.recent.len() == 3 {
            cache.recent.pop_front();
        }
        cache.recent.push_back((index, html.clone()));
        Ok(html)
    }
    pub fn page(self: &Arc<Self>, index: usize) -> Output<Value> {
        let html = self.chapter(index)?;
        if index + 1 < self.paths.len() {
            let copy = self.clone();
            std::thread::spawn(move || {
                let _ = copy.chapter(index + 1);
            });
        }
        Ok(json!({"html":html.as_ref(),"path":self.paths[index],"index":index}))
    }
    pub fn destination(&self, path: &str) -> Option<usize> {
        self.links.get(path).copied()
    }
    pub fn resource(&self, route: &str) -> Option<(&'static str, Vec<u8>)> {
        let path = percent_decode_str(route.strip_prefix("/files/")?)
            .decode_utf8()
            .ok()?;
        if !safe(&path) {
            return None;
        }
        let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
        let (mime, limit) = match ext.as_str() {
            "css" => ("text/css; charset=utf-8", 2),
            "svg" => ("image/svg+xml", 4),
            "jpg" | "jpeg" => ("image/jpeg", 16),
            "png" => ("image/png", 16),
            "webp" => ("image/webp", 16),
            "gif" => ("image/gif", 16),
            "bmp" => ("image/bmp", 16),
            "avif" => ("image/avif", 16),
            "woff" => ("font/woff", 8),
            "woff2" => ("font/woff2", 8),
            "otf" => ("font/otf", 8),
            "ttf" => ("font/ttf", 8),
            _ => return None,
        };
        Some((
            mime,
            get(&mut self.file.lock().ok()?.zip, &path, limit * MB).ok()?,
        ))
    }
}
