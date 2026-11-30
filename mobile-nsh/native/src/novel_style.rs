use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use serde::{Deserialize, Serialize};

const KEY: &str = "epub-appearance:v1";

const FONT: &[u8] = include_bytes!("../../../src/Pixeval/Assets/Fonts/NotoSansSC-Regular.otf");
const CHUNK: usize = 192 * 1024;

pub(super) fn font_chunk(index: u32, document: u32) -> Option<String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let start = (index as usize).checked_mul(CHUNK)?;
    if start >= FONT.len() { return None; }
    let end = (start + CHUNK).min(FONT.len());
    Some(serde_json::json!({
        "document": document, "fontpart": index, "offset": start, "total": FONT.len(),
        "bytes": STANDARD.encode(&FONT[start..end])
    }).to_string())
}

#[derive(Clone, Debug, PartialEq, JsObject, Serialize, Deserialize)]
#[serde(default)]
pub struct NovelAppearance {
    pub theme: String,
    pub font: String,
    pub size: u32,
    pub weight: u32,
    pub line_height: u32,
    pub margin: u32,
    pub wide_columns: u32,
    pub foreground: String,
    pub background: String,
}

impl Default for NovelAppearance {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            font: "serif".into(),
            size: 18,
            weight: 400,
            line_height: 190,
            margin: 18,
            wide_columns: 40,
            foreground: String::new(),
            background: String::new(),
        }
    }
}

impl NovelAppearance {
    fn valid(&self) -> bool {
        let color = |s: &str| {
            s.is_empty()
                || s.strip_prefix('#')
                    .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        matches!(
            self.theme.as_str(),
            "system" | "light" | "sepia" | "dark" | "black"
        ) && matches!(self.font.as_str(), "serif" | "sans-serif" | "system-ui" | "noto-sans-sc")
            && (12..=36).contains(&self.size)
            && (300..=800).contains(&self.weight)
            && (100..=260).contains(&self.line_height)
            && self.margin <= 40
            && (24..=70).contains(&self.wide_columns)
            && color(&self.foreground)
            && color(&self.background)
    }

    pub fn load() -> Self {
        Storage::get_item(&crate::accounts::scoped_key(KEY.into()))
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .filter(Self::valid)
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        if !self.valid() {
            return Err("排版数值超出范围，颜色请使用 #RRGGBB".into());
        }
        Storage::set_item(
            crate::accounts::scoped_key(KEY.into()),
            serde_json::to_string(self).map_err(|e| e.to_string())?,
        )
        .map_err(|_| "无法保存小说排版设置".to_string())
    }

    // Values originate from the validated preference, never from the EPUB.
    pub fn css(&self) -> String {
        let (scheme, mut fg, mut bg) = match self.theme.as_str() {
            "light" => ("light", "#202020", "#ffffff"),
            "sepia" => ("light", "#423a2e", "#f2e9cf"),
            "dark" => ("dark", "#dedede", "#242424"),
            "black" => ("dark", "#eeeeee", "#000000"),
            _ => ("light dark", "CanvasText", "Canvas"),
        };
        if !self.foreground.is_empty() {
            fg = &self.foreground;
        }
        if !self.background.is_empty() {
            bg = &self.background;
        }
        let family = if self.font == "noto-sans-sc" { "PixevalNoto,sans-serif" } else { &self.font };
        format!(
            ":root{{color-scheme:{scheme};background:{bg};color:{fg}}}body{{font-family:{family};font-size:{}rem;font-weight:{};line-height:{};padding:{}px}}@media(min-width:768px){{body{{max-width:{}em}}}}",
            self.size as f64 / 16.0,
            self.weight,
            self.line_height as f64 / 100.0,
            self.margin,
            self.wide_columns
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_supported_type_and_color_values() {
        let mut value = NovelAppearance {
            theme: "black".into(),
            ..Default::default()
        };
        assert!(value.valid());
        assert!(value.css().contains("background:#000000"));
        assert!(!value.css().contains("@font-face"));
        value.font = "noto-sans-sc".into();
        assert!(value.valid());
        assert!(value.css().contains("font-family:PixevalNoto,sans-serif"));
        value.foreground = "#abcdef".into();
        assert!(value.valid());
        assert!(value.css().contains("color:#abcdef"));
        value.background = "url(https://example.invalid)".into();
        assert!(!value.valid());
        value.background.clear();
        value.size = 400;
        assert!(!value.valid());
    }
}
