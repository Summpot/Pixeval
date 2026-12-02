use crate::archive::backing_file;
use crate::novel_style::NovelAppearance;
use base64::{Engine, engine::general_purpose::STANDARD};
use pixeval_native::app::mobile::MobileRuntime;
use roxmltree::{Document, Node, ParsingOptions};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Mutex;
use zip::ZipArchive;

#[path = "novel_export.rs"]
mod export;

const MAX_TEXT: u64 = 2 * 1024 * 1024;
pub(super) const MAX_IMAGE_BYTES_PER_PAGE: usize = 6 * 1024 * 1024;
const MAX_IMAGE_PIXELS_PER_PAGE: u64 = 16_000_000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ParagraphAnchor {
    pub block: u32,
    /// Positive thousandths into the block or negative thousandths of its preceding gap.
    pub offset: i16,
}

impl ParagraphAnchor {
    pub fn valid(self) -> bool {
        (-1000..=1000).contains(&self.offset)
    }
}

pub struct Epub {
    archive: Mutex<ZipArchive<File>>,
    original: File,
    pub title: String,
    pub pages: Vec<String>,
    pub chapter_titles: Vec<String>,
    images: HashSet<String>,
    pub(super) online_images: HashMap<String, String>,
    pub(super) offline: bool,
    pub(super) origin: Option<crate::online_novel::OnlineOrigin>,
    pub digest: String,
}

fn read_entry(archive: &mut ZipArchive<File>, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let entry = archive
        .by_name(name)
        .map_err(|_| format!("EPUB 缺少 {name}"))?;
    if entry.size() > limit {
        return Err(format!("EPUB 资源过大：{name}"));
    }
    let mut bytes = Vec::new();
    entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("EPUB 资源过大：{name}"));
    }
    Ok(bytes)
}

fn xml(bytes: &[u8]) -> Result<Document<'_>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "EPUB 文本不是 UTF-8")?;
    // Pixeval emits an HTML5 doctype before XHTML. Consume this exact prolog
    // without enabling XML entity declarations in documents from the picker.
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let text = if text.starts_with("<?xml ") {
        text.split_once("?>")
            .ok_or("EPUB XML 声明不完整")?
            .1
            .trim_start()
    } else {
        text
    };
    let text = text.strip_prefix("<!DOCTYPE html>").unwrap_or(text);
    Document::parse_with_options(
        text,
        ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|e| format!("无法解析 EPUB 文本：{e}"))
}

// Resolve within the ZIP namespace only. Never resolve a picker document's
// links against a host directory or a network origin.
fn member(base: &str, href: &str) -> Option<String> {
    if href.is_empty() || href.starts_with('/') || href.contains([':', '\\', '?', '#', '\0']) {
        return None;
    }
    let mut parts: Vec<_> = base.split('/').collect();
    parts.pop();
    for part in href.split('/') {
        match part {
            "." => (),
            ".." => {
                parts.pop()?;
            }
            "" => return None,
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

// Navigation is optional. Only its text labels are used, keyed by local
// chapter path so the spine still determines the reading order.
fn toc_labels(archive: &mut ZipArchive<File>, path: &str) -> Option<HashMap<String, String>> {
    let bytes = read_entry(archive, path, MAX_TEXT).ok()?;
    let doc = xml(&bytes).ok()?;
    let toc = doc.descendants().find(|node| {
        node.has_tag_name("nav")
            && node
                .attribute(("http://www.idpf.org/2007/ops", "type"))
                .is_some_and(|kind| kind.split_ascii_whitespace().any(|word| word == "toc"))
    })?;
    let mut labels = HashMap::new();
    for link in toc.descendants().filter(|node| node.has_tag_name("a")) {
        let Some(href) = link.attribute("href") else {
            continue;
        };
        let Some(target) = member(path, href.split('#').next()?) else {
            continue;
        };
        let text: String = link
            .descendants()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect();
        if !text.trim().is_empty() {
            labels
                .entry(target)
                .or_insert_with(|| text.trim().to_owned());
        }
    }
    Some(labels)
}

impl Epub {
    pub fn open(bytes: &[u8], directory: &Path, filename: String) -> Result<Self, String> {
        let file = backing_file(bytes, directory).map_err(|_| "无法读取 EPUB 文件")?;
        Self::from_file(file, hex::encode(Sha256::digest(bytes)), filename)
    }

    pub(super) fn from_file(
        original: File,
        digest: String,
        filename: String,
    ) -> Result<Self, String> {
        let reader = original.try_clone().map_err(|e| e.to_string())?;
        let mut archive = ZipArchive::new(reader).map_err(|_| "无法读取 EPUB 文件")?;
        let container = read_entry(&mut archive, "META-INF/container.xml", MAX_TEXT)?;
        let container = xml(&container)?;
        let package = container
            .descendants()
            .find(|n| n.has_tag_name("rootfile"))
            .and_then(|n| member("", n.attribute("full-path")?))
            .ok_or("EPUB 缺少书籍描述")?;
        let opf = read_entry(&mut archive, &package, MAX_TEXT)?;
        let opf = xml(&opf)?;
        let title = opf
            .descendants()
            .find(|n| n.has_tag_name("title"))
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or(filename);
        let mut chapters = HashMap::new();
        let mut navigation = None;
        let mut images = HashSet::new();
        for item in opf.descendants().filter(|n| n.has_tag_name("item")) {
            let Some(path) = item.attribute("href").and_then(|h| member(&package, h)) else {
                continue;
            };
            match item.attribute("media-type") {
                Some("application/xhtml+xml") => {
                    if item.attribute("properties").is_some_and(|value| {
                        value
                            .split_ascii_whitespace()
                            .any(|property| property == "nav")
                    }) {
                        navigation = Some(path.clone());
                    }
                    if let Some(id) = item.attribute("id") {
                        chapters.insert(id, path);
                    }
                }
                Some("image/jpeg" | "image/png" | "image/webp") => {
                    images.insert(path);
                }
                _ => (),
            }
        }
        let spine = opf
            .descendants()
            .find(|n| n.has_tag_name("spine"))
            .ok_or("EPUB 缺少阅读顺序")?;
        let pages = spine
            .children()
            .filter(|n| n.has_tag_name("itemref"))
            .map(|n| {
                n.attribute("idref")
                    .and_then(|id| chapters.get(id))
                    .cloned()
                    .ok_or("EPUB 章节不可读取")
            })
            .collect::<Result<Vec<_>, _>>()?;
        if pages.is_empty() {
            return Err("EPUB 中没有可阅读的章节".into());
        }
        let labels = navigation
            .and_then(|path| toc_labels(&mut archive, &path))
            .unwrap_or_default();
        let chapter_titles = pages
            .iter()
            .map(|page| labels.get(page).cloned().unwrap_or_default())
            .collect();
        Ok(Self {
            archive: Mutex::new(archive),
            original,
            pages,
            chapter_titles,
            title,
            images,
            online_images: HashMap::new(),
            origin: None,
            offline: false,
            digest,
        })
    }

    fn read(&self, path: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut archive = self.archive.lock().map_err(|_| "EPUB 读取已中断")?;
        read_entry(&mut archive, path, limit)
    }

    pub(super) fn chapter_images(&self, page: u32) -> Result<Vec<String>, String> {
        let path = self.pages.get(page as usize).ok_or("章节超出范围")?;
        let bytes = self.read(path, MAX_TEXT)?;
        let doc = xml(&bytes)?;
        let mut urls = Vec::new();
        for image in doc.descendants().filter(|n| n.has_tag_name("img")) {
            let url = image
                .attribute("src")
                .and_then(|src| member(path, src))
                .and_then(|member| self.online_images.get(&member));
            if let Some(url) = url {
                if !urls.contains(url) {
                    urls.push(url.clone());
                }
            }
        }
        Ok(urls)
    }

    #[cfg(test)]
    pub fn render(
        &self, index: u32, runtime: &MobileRuntime, anchor: ParagraphAnchor,
        document: u32, style: &NovelAppearance,
    ) -> Result<String, String> {
        self.render_chapter(index, runtime, anchor, document, style).map(|page| page.html)
    }

    pub(super) fn render_chapter(
        &self,
        index: u32,
        runtime: &MobileRuntime,
        anchor: ParagraphAnchor,
        document: u32,
        style: &NovelAppearance,
    ) -> Result<RenderedChapter, String> {
        let path = self.pages.get(index as usize).ok_or("章节超出范围")?;
        let bytes = self.read(path, MAX_TEXT)?;
        let doc = xml(&bytes)?;
        let body = doc
            .descendants()
            .find(|n| n.has_tag_name("body"))
            .ok_or("章节缺少正文")?;
        let mut page = Page {
            book: self,
            path,
            runtime,
            bytes_left: MAX_IMAGE_BYTES_PER_PAGE,
            pixels_left: MAX_IMAGE_PIXELS_PER_PAGE,
            html: include_str!("novel-head.html").to_owned(),
            portable: false,
            links: Vec::new(),
        };
        page.html.push_str("<script nonce=\"pixeval-reader\">");
        page.html.push_str(include_str!("novel-font.js"));
        page.html.push_str("</script>");
        page.html.push_str(&format!(
            "<style id=\"reader-appearance\">{}</style></head><body data-document=\"{document}\" data-block=\"{}\" data-offset=\"{}\">",
            style.css(), anchor.block, anchor.offset
        ));
        let start = page.html.len();
        page.write(body, 0)?;
        let body = start..page.html.len();
        page.html.push_str("</body></html>");
        Ok(RenderedChapter { html: page.html, links: page.links, body })
    }
}

pub(super) struct RenderedChapter {
    pub html: String,
    pub links: Vec<String>,
    pub body: std::ops::Range<usize>,
}

fn web_link(href: &str) -> Option<url::Url> {
    if href.len() > 8192 || href.contains(['\\', '\n', '\r', '\t']) { return None; }
    let link = url::Url::parse(href).ok()?;
    (matches!(link.scheme(), "https" | "http") && link.has_host() &&
        link.username().is_empty() && link.password().is_none()).then_some(link)
}

struct Page<'a> {
    book: &'a Epub,
    path: &'a str,
    runtime: &'a MobileRuntime,
    bytes_left: usize,
    pixels_left: u64,
    html: String,
    portable: bool,
    links: Vec<String>,
}

impl Page<'_> {
    fn write(&mut self, node: Node<'_, '_>, depth: usize) -> Result<(), String> {
        if depth > 64 {
            return Err("章节排版嵌套过深".into());
        }
        if node.is_text() {
            escape(&mut self.html, node.text().unwrap_or(""));
            return Ok(());
        }
        let tag = node.tag_name().name();
        let element = match tag {
            "body" | "section" | "div" | "span" => None,
            "p" | "h1" | "h2" | "h3" | "strong" | "em" | "b" | "i" | "ruby" | "rp" | "rt" => {
                Some(tag)
            }
            "br" => {
                self.html.push_str("<br>");
                return Ok(());
            }
            "img" => {
                self.image(node)?;
                return Ok(());
            }
            "a" => {
                let href = node.attribute("href").unwrap_or_default();
                let target = member(self.path, href);
                if let Some(index) =
                    target.and_then(|p| self.book.pages.iter().position(|v| v == &p))
                {
                    if self.portable {
                        self.html.push_str(&format!("<a href=\"#chapter-{}\">", index + 1));
                    } else {
                        self.html.push_str(&format!("<button data-page=\"{index}\">"));
                    }
                } else if let Some(link) = web_link(href) {
                    if self.portable {
                        self.html.push_str("<a href=\"");
                        escape(&mut self.html, link.as_str());
                        self.html.push_str("\">");
                    } else {
                        self.html.push_str(&format!("<button data-link=\"{}\">", self.links.len()));
                        self.links.push(link.into());
                    }
                } else {
                    for child in node.children() { self.write(child, depth + 1)?; }
                    return Ok(());
                }
                for child in node.children() { self.write(child, depth + 1)?; }
                self.html.push_str(if self.portable { "</a>" } else { "</button>" });
                return Ok(());
            }
            _ => return Ok(()),
        };
        if let Some(tag) = element {
            self.html.push('<');
            self.html.push_str(tag);
            if tag == "ruby" && node.attribute("style") == Some("ruby-position: under") {
                self.html.push_str(" class=\"emphasis\"");
            }
            self.html.push('>');
        }
        for child in node.children() {
            self.write(child, depth + 1)?;
        }
        if let Some(tag) = element {
            self.html.push_str("</");
            self.html.push_str(tag);
            self.html.push('>');
        }
        Ok(())
    }

    fn image(&mut self, node: Node<'_, '_>) -> Result<(), String> {
        let alt = node.attribute("alt").unwrap_or("插图");
        let image = node
            .attribute("src")
            .and_then(|src| member(self.path, src))
            .filter(|path| self.book.images.contains(path))
            .and_then(|path| self.load_image(&path));
        if let Some((mime, bytes)) = image {
            self.html.push_str("<img src=\"data:");
            self.html.push_str(mime);
            self.html.push_str(";base64,");
            STANDARD.encode_string(bytes, &mut self.html);
            self.html.push_str("\" alt=\"");
            escape(&mut self.html, alt);
            self.html.push_str("\">");
        } else if self.portable {
            return Err(format!("无法导出插图：{alt}"));
        } else {
            self.html.push_str(if self.book.online_images.is_empty() {
                "<p>无法显示本地插图（"
            } else {
                "<p>无法显示插图（"
            });
            escape(&mut self.html, alt);
            self.html.push_str("）</p>");
        }
        Ok(())
    }

    fn load_image(&mut self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        let online = self.book.online_images.get(path);
        let key = online
            .cloned()
            .unwrap_or_else(|| format!("epub:{}:{path}", self.book.digest));
        let cache = self.runtime.cache();
        let cached = cache.get(key.clone());
        let store = online.is_none() && cached.is_none();
        let bytes = cached.or_else(|| self.book.read(path, self.bytes_left as u64).ok())?;
        if bytes.len() > self.bytes_left {
            return None;
        }
        let reader = image::ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?;
        let mime = match reader.format()? {
            image::ImageFormat::Png => "image/png",
            image::ImageFormat::Jpeg => "image/jpeg",
            image::ImageFormat::WebP => "image/webp",
            _ => return None,
        };
        let (w, h) = reader.into_dimensions().ok()?;
        self.pixels_left = self.pixels_left.checked_sub(u64::from(w) * u64::from(h))?;
        self.bytes_left -= bytes.len();
        if store {
            let _ = cache.put(key, bytes.clone());
        }
        Some((mime, bytes))
    }
}

fn escape(html: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '&' => html.push_str("&amp;"),
            '"' => html.push_str("&quot;"),
            _ => html.push(ch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn renders_book_markup_and_keeps_reading_past_a_missing_image() {
        let dir = tempfile::tempdir().unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in [
            (
                "META-INF/container.xml",
                r#"<container><rootfile full-path="books/index.opf"/></container>"#,
            ),
            (
                "books/index.opf",
                r#"<package><manifest>
                <item id="first" href="text/one.xhtml" media-type="application/xhtml+xml"/>
                <item id="second" href="two.xhtml" media-type="application/xhtml+xml"/>
                <item id="contents" href="meta/toc.xhtml" media-type="application/xhtml+xml" properties="nav"/>
                <item href="img.png" media-type="image/png"/>
                </manifest><spine><itemref idref="second"/><itemref idref="first"/></spine></package>"#,
            ),
            (
                "books/meta/toc.xhtml",
                r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body>
                <nav epub:type="landmarks"><a href="../two.xhtml">Not a chapter</a></nav>
                <nav epub:type="toc"><a href="../text/one.xhtml#first">章<span>一</span></a>
                <a href="../text/one.xhtml#later">次節</a><a href="https://example.org/two.xhtml">外部</a>
                </nav></body></html>"#,
            ),
            (
                "books/text/one.xhtml",
                r#"<html><body>
                <h2>章</h2><ruby>星<rt>ほし</rt></ruby><ruby style="ruby-position: under">遠<rt>・</rt></ruby>
                <img src="../img.png" alt="42"/><strong>続き</strong><em>夜</em>
                <a href="../two.xhtml">前へ</a><script>unwanted()</script>
                <a href="https://www.pixiv.net/novel/show.php?id=42&amp;lang=ja">原作</a>
                <a href="file:///book.txt">注記</a>
                <img src="https://example.org/test.png" alt="外部"/>
                <p>&lt;tag&gt; &amp; 文字</p></body></html>"#,
            ),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let book = Epub::open(&bytes, dir.path(), "本.epub".into()).unwrap();
        assert_eq!(book.title, "本.epub");
        assert_eq!(book.chapter_titles, ["", "章一"]);
        let _single_runtime = crate::RUNTIME_TEST.lock().unwrap();
        let runtime = crate::open_runtime(dir.path()).unwrap();
        let html = book
            .render(
                1,
                &runtime,
                ParagraphAnchor::default(),
                17,
                &Default::default(),
            )
            .unwrap();
        for part in [
            r#"<body data-document="17""#,
            "<h2>章</h2>",
            "<ruby>星<rt>ほし</rt>",
            r#"<ruby class="emphasis">遠"#,
            "<strong>続き</strong><em>夜</em>",
            "无法显示本地插图（42）",
            "&lt;tag&gt; &amp; 文字",
            r#"<button data-page="0">前へ</button>"#,
        ] {
            assert!(html.contains(part), "{part}");
        }
        assert!(!html.contains("example.org"));
        assert!(!html.contains("unwanted()"));
        let chapter = book.render_chapter(1, &runtime, ParagraphAnchor::default(), 18, &Default::default()).unwrap();
        assert_eq!(chapter.links, ["https://www.pixiv.net/novel/show.php?id=42&lang=ja"]);
        assert!(chapter.html.contains(r#"<button data-link="0">原作</button>"#));
        assert!(!chapter.html.contains("file:///book.txt"));
        for unsupported in ["mailto:user@example.com", "//example.org", "https://name:password@example.org"] {
            assert!(web_link(unsupported).is_none());
        }
        assert!(
            book.render(
                0,
                &runtime,
                ParagraphAnchor::default(),
                18,
                &Default::default()
            )
            .unwrap_err()
            .contains("two.xhtml")
        );
        assert!(member("books/text/one.xhtml", "../../../outside").is_none());
    }
}
