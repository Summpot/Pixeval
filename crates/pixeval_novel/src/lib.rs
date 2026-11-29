uniffi::setup_scaffolding!();

// Copyright (c) Pixeval.
// Licensed under the GPL-3.0 License.

pub mod ast;
pub mod parser;
pub mod render;

use std::collections::HashMap;

use render::epub::build_epub as build_epub_doc;
use render::html::render_export_html as render_export_html_doc;
use render::markdown::{
    render_export_markdown as render_export_markdown_doc,
    render_pages_markdown as render_pages_markdown_doc,
};

pub use ast::*;
pub use parser::*;
pub use render::epub::EpubMetadata;

#[boltffi::data]
#[derive(uniffi::Record, Clone, Debug, Default)]
pub struct NovelImageRenderDto {
    pub image_id: i64,
    pub url: String,
    pub filename: String,
}

#[boltffi::data]
#[derive(uniffi::Record, Clone, Debug, Default)]
pub struct NovelIllustRenderDto {
    pub illust_id: i64,
    pub page: i32,
    pub url: String,
    pub app_uri: String,
    pub web_uri: String,
    pub filename: String,
}

#[boltffi::data]
#[derive(uniffi::Record, Clone, Debug, Default)]
pub struct NovelEpubMetadataDto {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub description: String,
    pub language: String,
    pub cover_filename: Option<String>,
}

#[boltffi::error]
#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum NovelError {
    #[error("Render error: {message}")]
    RenderError { message: String },
    #[error("EPUB build error: {message}")]
    EpubError { message: String },
    #[error("IO error: {message}")]
    IoError { message: String },
}

fn url_lookups(
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> (HashMap<i64, String>, HashMap<(i64, i32), (String, String)>) {
    let img_lookup = images.into_iter().map(|img| (img.image_id, img.url)).collect();
    let ill_lookup = illusts
        .into_iter()
        .map(|ill| ((ill.illust_id, ill.page), (ill.url, ill.app_uri)))
        .collect();
    (img_lookup, ill_lookup)
}

fn filename_lookups(
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> (HashMap<i64, String>, HashMap<(i64, i32), (String, String)>) {
    let img_lookup = images
        .into_iter()
        .map(|img| (img.image_id, img.filename))
        .collect();
    let ill_lookup = illusts
        .into_iter()
        .map(|ill| ((ill.illust_id, ill.page), (ill.filename, ill.web_uri)))
        .collect();
    (img_lookup, ill_lookup)
}

/// Parses novel raw markup text into a structured AST document
#[boltffi::export]
#[uniffi::export]
pub fn parse_novel(text: String) -> NovelDocument {
    NovelParser::parse(&text)
}

/// Renders markdown pages for Avalonia UI display
#[boltffi::export]
#[uniffi::export]
pub fn render_pages_markdown(
    text: String,
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> Vec<String> {
    let doc = NovelParser::parse(&text);
    let (img_lookup, ill_lookup) = url_lookups(images, illusts);
    render_pages_markdown_doc(&doc, &img_lookup, &ill_lookup)
}

/// Renders full markdown document for file export
#[boltffi::export]
#[uniffi::export]
pub fn render_export_markdown(
    doc: NovelDocument,
    cover_filename: Option<String>,
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> String {
    let (img_lookup, ill_lookup) = filename_lookups(images, illusts);
    render_export_markdown_doc(&doc, cover_filename.as_deref(), &img_lookup, &ill_lookup)
}

/// Renders semantic HTML document for file export
#[boltffi::export]
#[uniffi::export]
pub fn render_export_html(
    doc: NovelDocument,
    title: String,
    cover_filename: Option<String>,
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> String {
    let (img_lookup, ill_lookup) = filename_lookups(images, illusts);
    render_export_html_doc(
        &doc,
        &title,
        cover_filename.as_deref(),
        &img_lookup,
        &ill_lookup,
    )
}

/// Builds an EPUB 3.0 electronic book
#[boltffi::export]
#[uniffi::export]
pub fn build_epub(
    metadata: NovelEpubMetadataDto,
    doc: NovelDocument,
    images: HashMap<String, Vec<u8>>,
) -> Result<Vec<u8>, NovelError> {
    let meta = EpubMetadata {
        id: metadata.id,
        title: metadata.title,
        author: metadata.author,
        description: metadata.description,
        language: metadata.language,
        cover_filename: metadata.cover_filename,
    };
    build_epub_doc(meta, &doc, &images).map_err(|e| NovelError::EpubError { message: e })
}

/// Renders full markdown document for file export directly from text
#[boltffi::export]
#[uniffi::export]
pub fn render_export_markdown_from_text(
    text: String,
    cover_filename: Option<String>,
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> String {
    let doc = NovelParser::parse(&text);
    render_export_markdown(doc, cover_filename, images, illusts)
}

/// Renders semantic HTML document for file export directly from text
#[boltffi::export]
#[uniffi::export]
pub fn render_export_html_from_text(
    text: String,
    title: String,
    cover_filename: Option<String>,
    images: Vec<NovelImageRenderDto>,
    illusts: Vec<NovelIllustRenderDto>,
) -> String {
    let doc = NovelParser::parse(&text);
    render_export_html(doc, title, cover_filename, images, illusts)
}

/// Builds an EPUB 3.0 electronic book directly from text
#[boltffi::export]
#[uniffi::export]
pub fn build_epub_from_text(
    metadata: NovelEpubMetadataDto,
    text: String,
    images: HashMap<String, Vec<u8>>,
) -> Result<Vec<u8>, NovelError> {
    let doc = NovelParser::parse(&text);
    build_epub(metadata, doc, images)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pixiv_tokens() {
        let text = "第一段文字\n[[rb:博麗霊夢 > はくれいれいむ]]が空を飞ぶ。\n[chapter:第一章]\n[[jumpuri:Pixiv > https://www.pixiv.net]]\n[jump:2]\n[uploadimage:12345]\n[pixivimage:67890-2]\n[newpage]\n第二页内容。";
        let doc = NovelParser::parse(text);

        assert_eq!(doc.pages.len(), 2);
        let page0 = &doc.pages[0];
        assert_eq!(page0.page_index, 0);

        let mut found_ruby = false;
        let mut found_chapter = false;
        let mut found_jumpuri = false;
        let mut found_jump = false;
        let mut found_upload = false;
        let mut found_pixiv = false;

        for node in &page0.nodes {
            match node {
                NovelNode::Ruby { kanji, ruby_text } => {
                    assert_eq!(kanji, "博麗霊夢");
                    assert_eq!(ruby_text, "はくれいれいむ");
                    found_ruby = true;
                }
                NovelNode::Chapter { title } => {
                    assert_eq!(title, "第一章");
                    found_chapter = true;
                }
                NovelNode::JumpUri { title, uri } => {
                    assert_eq!(title, "Pixiv");
                    assert_eq!(uri, "https://www.pixiv.net");
                    found_jumpuri = true;
                }
                NovelNode::JumpPage { page } => {
                    assert_eq!(*page, 2);
                    found_jump = true;
                }
                NovelNode::UploadImage { image_id } => {
                    assert_eq!(*image_id, 12345);
                    found_upload = true;
                }
                NovelNode::PixivImage { illust_id, page } => {
                    assert_eq!(*illust_id, 67890);
                    assert_eq!(*page, 2);
                    found_pixiv = true;
                }
                _ => {}
            }
        }

        assert!(found_ruby);
        assert!(found_chapter);
        assert!(found_jumpuri);
        assert!(found_jump);
        assert!(found_upload);
        assert!(found_pixiv);

        let page1 = &doc.pages[1];
        assert_eq!(page1.page_index, 1);
        assert_eq!(page1.nodes.len(), 1);
        if let NovelNode::Text { content } = &page1.nodes[0] {
            assert!(content.contains("第二页内容"));
        } else {
            panic!("Expected text node on page 1");
        }
    }

    #[test]
    fn test_render_markdown_and_html() {
        let text = "前言[chapter:序章]\n[[rb:漢字 > かんじ]][newpage]第二页";
        let pages_md = render_pages_markdown(text.to_string(), vec![], vec![]);
        assert_eq!(pages_md.len(), 2);
        assert!(pages_md[0].contains("## 序章"));
        assert!(pages_md[0].contains("<ruby>漢字<rp>（</rp><rt>かんじ</rt><rp>）</rp></ruby>"));

        let doc = parse_novel(text.to_string());
        let full_html = render_export_html(
            doc,
            "测试小说".to_string(),
            Some("cover.jpg".to_string()),
            vec![],
            vec![],
        );
        assert!(full_html.contains("<title>测试小说</title>"));
        assert!(full_html.contains("<h2>序章</h2>"));
        assert!(full_html.contains("<ruby>漢字<rp>（</rp><rt>かんじ</rt><rp>）</rp></ruby>"));
        assert!(full_html.contains("<hr/>"));
    }

    #[test]
    fn test_build_epub() {
        let text = "小说正文[chapter:开端]\n测试EPUB生成[newpage]第二章内容";
        let doc = parse_novel(text.to_string());
        let meta = NovelEpubMetadataDto {
            id: 11111,
            title: "EPUB测试".to_string(),
            author: "测试作者".to_string(),
            description: "描述".to_string(),
            language: "zh".to_string(),
            cover_filename: None,
        };
        let epub_bytes = build_epub(meta, doc, HashMap::new())
            .expect("EPUB build should succeed");
        assert!(!epub_bytes.is_empty());
        // Verify mimetype header in zip
        assert_eq!(&epub_bytes[0..2], b"PK");
    }

    #[test]
    fn epub_paragraphs_follow_source_lines_across_inline_markup() {
        use std::io::{Cursor, Read};
        let text = concat!(
            "[chapter:夜空]\r\n仰ぐ[[rb:星 > ほし]]と[b:月]、[i:光]。\r",
            "[[emphasismark:遠 > ・]]くへ[jump:2]\n\n",
            "before [uploadimage:42]after & <end>[newpage]続き",
        );
        let epub = build_epub_from_text(
            NovelEpubMetadataDto::default(), text.into(),
            [("42.png".into(), vec![])].into_iter().collect(),
        ).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(epub)).unwrap();
        let mut html = String::new();
        zip.by_name("OEBPS/page_0.xhtml").unwrap().read_to_string(&mut html).unwrap();
        assert!(html.contains(concat!(
            "<h2>夜空</h2>\n<p>仰ぐ<ruby>星<rp>（</rp><rt>ほし</rt><rp>）</rp></ruby>",
            "と<strong>月</strong>、<em>光</em>。</p>\n",
            "<p><ruby style=\"ruby-position: under\">遠<rp>（</rp><rt>・</rt><rp>）</rp></ruby>",
            "くへ<a href=\"page_1.xhtml\">第 2 页</a></p>\n<p><br/></p>\n",
            "<p>before </p>\n<img src=\"images/42.png\" alt=\"42\"/>\n<p>after &amp; &lt;end&gt;</p>",
        )), "{html}");
    }
}

#[cfg(test)]
mod upstream_formatting_tests {
    use super::*;

    #[test]
    fn empty_novel_is_one_blank_page() {
        assert_eq!(render_pages_markdown(String::new(), vec![], vec![]), vec![String::new()]);
        let pages = render_pages_markdown("[newpage]".into(), vec![], vec![]);
        assert_eq!(pages.len(), 2);
        assert!(pages[0].contains("page0"));
        assert!(pages[1].contains("page1"));
    }

    #[test]
    fn renders_formatting_and_grapheme_emphasis() {
        let text = "[b:bold][i:italic][[emphasismark:か\u{3099}👩‍💻 > ・]]";
        let pages = render_pages_markdown(text.into(), vec![], vec![]);
        assert!(pages[0].contains("**bold***italic*"));
        assert_eq!(pages[0].matches("ruby-position: under").count(), 2);
        let doc = parse_novel(text.into());
        let html = render::html::render_export_html(&doc, "test", None, &HashMap::new(), &HashMap::new());
        assert!(html.contains("<strong>bold</strong><em>italic</em>"));
        assert_eq!(html.matches("ruby-position: under").count(), 2);
    }

    #[test]
    fn malformed_ruby_does_not_consume_following_markup() {
        let doc = parse_novel("[[rb:broken]][b:valid]".into());
        assert!(doc.pages[0].nodes.iter().any(|node| matches!(node, NovelNode::Bold { content } if content == "valid")));
    }
}
