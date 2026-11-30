use super::*;
use std::io::{Seek, Write};
use zip::write::SimpleFileOptions;

impl Epub {
    pub(crate) fn export_file(
        &self,
        format: &str,
        root: &Path,
        runtime: &MobileRuntime,
    ) -> Result<String, String> {
        if !matches!(format, "epub" | "html" | "md" | "txt") {
            return Err("未知小说格式".into());
        }
        let mut name = String::from("Pixeval-");
        for ch in self.title.chars() {
            if name.len() + ch.len_utf8() > 160 {
                break;
            }
            name.push(if ch.is_control() || r#"<>:"/\|?*"#.contains(ch) {
                '_'
            } else {
                ch
            });
        }
        let filename = format!("{}.{format}", name.trim_end_matches(['.', ' ']));
        let stage = |file: &mut File| {
            file.rewind().map_err(|e| e.to_string())?;
            crate::shared_page::stage_reader(root, filename.as_ref(), file)
        };
        if format == "epub" && self.online_images.is_empty() {
            // The duplicate descriptors share a cursor. Hold the ZIP lock for this copy.
            let _archive = self.archive.lock().map_err(|_| "EPUB 读取已中断")?;
            let mut source = self.original.try_clone().map_err(|e| e.to_string())?;
            return stage(&mut source);
        }
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let mut out = tempfile::tempfile_in(root).map_err(|e| e.to_string())?;
        if format == "epub" {
            self.write_online_epub(&mut out, runtime)?;
        } else {
            self.write_chapters(format, &mut out, runtime)?;
        }
        stage(&mut out)
    }

    fn write_online_epub(&self, out: &mut File, runtime: &MobileRuntime) -> Result<(), String> {
        let mut archive = self.archive.lock().map_err(|_| "EPUB 读取已中断")?;
        let mut zip = zip::ZipWriter::new(out);
        let cache = runtime.cache();
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(|e| e.to_string())?;
            if let Some(url) = self.online_images.get(entry.name()) {
                let bytes = cache
                    .get(url.clone())
                    .ok_or_else(|| format!("缺少插图：{}", entry.name()))?;
                image::ImageReader::new(Cursor::new(&bytes))
                    .with_guessed_format()
                    .map_err(|e| e.to_string())?
                    .into_dimensions()
                    .map_err(|_| "插图文件无法读取")?;
                zip.start_file(
                    entry.name(),
                    SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
                )
                .map_err(|e| e.to_string())?;
                zip.write_all(&bytes).map_err(|e| e.to_string())?;
            } else {
                zip.raw_copy_file(entry).map_err(|e| e.to_string())?;
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn write_chapters(
        &self,
        format: &str,
        output: &mut File,
        runtime: &MobileRuntime,
    ) -> Result<(), String> {
        let write =
            |out: &mut File, text: &str| out.write_all(text.as_bytes()).map_err(|e| e.to_string());
        let mut header = String::new();
        match format {
            "html" => {
                header.push_str("<!doctype html><meta charset=\"utf-8\"><title>");
                escape(&mut header, &self.title);
                header.push_str("</title><style>img{max-width:100%}.emphasis{ruby-position:under}</style><body>");
            }
            "md" => {
                header.push_str("# ");
                markdown_text(&mut header, &self.title);
                header.push_str("\n\n");
            }
            _ => {
                header.push_str(&self.title);
                header.push_str("\n\n");
            }
        }
        write(output, &header)?;
        for (index, path) in self.pages.iter().enumerate() {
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
                html: String::new(),
                portable: true,
                links: Vec::new(),
            };
            match format {
                "html" => {
                    page.html
                        .push_str(&format!("<section id=\"chapter-{}\">", index + 1));
                    page.write(body, 0)?;
                    page.html.push_str("</section>\n");
                }
                other => {
                    if other == "md" {
                        page.html
                            .push_str(&format!("<a id=\"chapter-{}\"></a>\n\n", index + 1));
                    }
                    write_text(&mut page, body, 0, other == "md")?;
                    page.html.push_str("\n\n");
                }
            }
            write(output, &page.html)?;
        }
        if format == "html" {
            write(output, "</body>")?;
        }
        Ok(())
    }
}

fn markdown_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        if ch.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn write_text(
    page: &mut Page<'_>,
    node: Node<'_, '_>,
    depth: usize,
    md: bool,
) -> Result<(), String> {
    if depth > 64 {
        return Err("章节排版嵌套过深".into());
    }
    if node.is_text() {
        let text = node.text().unwrap_or_default();
        if md {
            markdown_text(&mut page.html, text);
        } else {
            page.html.push_str(text);
        }
        return Ok(());
    }
    if !node.is_element() {
        return Ok(());
    }
    let tag = node.tag_name().name();
    let (start, end) = match tag {
        "body" | "span" | "section" | "div" => ("", ""),
        "p" => ("", "\n\n"),
        "br" => (if md { "  \n" } else { "\n" }, ""),
        "h1" | "h2" | "h3" => (if md { "## " } else { "" }, "\n\n"),
        "strong" | "b" => (if md { "**" } else { "" }, if md { "**" } else { "" }),
        "em" | "i" => (if md { "*" } else { "" }, if md { "*" } else { "" }),
        "ruby" | "a" | "img" if md => return page.write(node, depth),
        "ruby" | "a" => ("", ""),
        "rt" => ("（", "）"),
        "rp" => return Ok(()),
        "img" => {
            page.html.push_str(node.attribute("alt").unwrap_or("插图"));
            return Ok(());
        }
        _ => return Ok(()),
    };
    page.html.push_str(start);
    for child in node.children() {
        write_text(page, child, depth + 1, md)?;
    }
    page.html.push_str(end);
    Ok(())
}
