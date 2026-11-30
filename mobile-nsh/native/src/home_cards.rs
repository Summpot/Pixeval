use crate::accounts::{edit_profile, epoch};
use crate::layout_file;
mod sources;
use nsh_core::prelude::*;
use pixeval_config::{HomePageCardLayout as Layout, HomePageCardSourceKind as Kind};
use std::path::Path;

const FILE: &str = "home_page_cards.yaml";

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Card {
    pub kind: String,
    pub work: u32,
    pub simple: u32,
    pub privacy: u32,
    pub rank: u32,
    pub user: String,
    pub entry: String,
    pub series: String,
    pub search: String,
    pub tag: String,
    pub specified: bool,
    pub date: String,
    pub color: u32,
    pub row: i32,
    pub column: i32,
    pub rows: i32,
    pub columns: i32,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Cards {
    pub cards: Vec<Card>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Definition {
    pub kind: String,
    pub flags: u32,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SavedCards {
    pub profile: String,
    pub revision: String,
    pub layout: Cards,
    pub sources: Vec<Definition>,
}

fn name(kind: Kind) -> String {
    format!("{kind:?}")
}
fn kind(value: &str) -> Result<Kind, String> {
    serde_json::from_value(serde_json::Value::String(value.into()))
        .map_err(|_| format!("未知卡片来源 · {value}"))
}
fn id(value: &str) -> Result<i64, String> {
    if value.is_empty() {
        return Ok(0);
    }
    value
        .parse::<i64>()
        .ok()
        .filter(|i| *i >= 0)
        .ok_or_else(|| "ID 必须是有效的十进制整数".into())
}
impl From<Layout> for Card {
    fn from(c: Layout) -> Self {
        let text = |id: i64| {
            if id == 0 {
                String::new()
            } else {
                id.to_string()
            }
        };
        Self {
            kind: name(c.source_kind),
            work: c.raw_work_type,
            simple: c.raw_simple_work_type,
            privacy: c.raw_privacy_policy,
            rank: c.raw_rank_option,
            user: text(c.user_id),
            entry: text(c.entry_id),
            series: text(c.series_id),
            search: c.search_text.unwrap_or_default(),
            tag: c.tag.unwrap_or_default(),
            specified: c.use_specified_ranking_date,
            date: c.raw_ranking_date.unwrap_or_default(),
            color: c.background_color,
            row: c.row,
            column: c.column,
            rows: c.row_span,
            columns: c.column_span,
        }
    }
}
impl TryFrom<Card> for Layout {
    type Error = String;
    fn try_from(c: Card) -> Result<Self, String> {
        if c.work > 2 || c.simple > 1 || c.privacy > 1 || c.rank > 18 {
            return Err("卡片的作品类型、隐私或榜单无效".into());
        }
        if c.specified
            && chrono::DateTime::parse_from_rfc3339(&c.date).is_err()
            && chrono::NaiveDate::parse_from_str(&c.date, "%Y-%m-%d").is_err()
        {
            return Err("榜单日期无效".into());
        }
        let optional = |s: String| (!s.is_empty()).then_some(s);
        Ok(Layout {
            source_kind: kind(&c.kind)?,
            raw_work_type: c.work,
            raw_simple_work_type: c.simple,
            raw_privacy_policy: c.privacy,
            raw_rank_option: c.rank,
            user_id: id(&c.user)?,
            entry_id: id(&c.entry)?,
            series_id: id(&c.series)?,
            search_text: optional(c.search),
            tag: optional(c.tag),
            use_specified_ranking_date: c.specified,
            raw_ranking_date: optional(c.date),
            background_color: c.color,
            column: c.column,
            row: c.row,
            column_span: c.columns.max(1),
            row_span: c.rows.max(1),
        })
    }
}
fn defaults() -> Result<String, String> {
    pixeval_config::format_home_page_cards_yaml(pixeval_config::create_default_cards())
        .map_err(|e| e.to_string())
}
fn read(yaml: &str) -> Result<Cards, String> {
    let json = pixeval_config::yaml_to_json(yaml.into()).map_err(|e| e.to_string())?;
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(&json).map_err(|_| "首页 YAML 应为卡片列表")?;
    let mut cards = Vec::new();
    let mut warnings = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        let source = row
            .get("SourceKind")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("第 {} 张卡片缺少来源", i + 1))?;
        if kind(source).is_err() {
            warnings.push(format!("第 {} 张卡片已跳过未知来源 · {source}", i + 1));
            continue;
        }
        let layout: Layout =
            serde_json::from_value(row).map_err(|e| format!("第 {} 张卡片 · {e}", i + 1))?;
        let card = Card::from(layout);
        Layout::try_from(card.clone()).map_err(|e| format!("第 {} 张卡片 · {e}", i + 1))?;
        cards.push(card);
    }
    cards.sort_by_key(|c| (c.row, c.column));
    Ok(Cards { cards, warnings })
}
fn state(owner: u64, yaml: &str) -> Result<SavedCards, String> {
    Ok(SavedCards {
        profile: owner.to_string(),
        revision: layout_file::digest(yaml),
        layout: read(yaml)?,
        sources: pixeval_config::get_all_card_metadata()
            .into_iter()
            .map(|m| Definition {
                kind: name(m.source_kind),
                flags: m.parameter_flags,
            })
            .collect(),
    })
}

/// Reads, edits and exports the active profile's portable home card layout.
#[module]
pub struct HomeCards;
#[module]
impl HomeCards {
    /// Opens a configured source as a paginated, profile-bound discovery cursor.
    pub async fn open(uid: String, card: Card) -> Result<u32, String> {
        sources::open(uid, Layout::try_from(card)?).await
    }
    /// Reads the configured cards, defaulting to the desktop's three sources.
    pub async fn list() -> Result<SavedCards, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| {
            state(
                owner,
                &layout_file::read(&Path::new(&rt.directories().data).join(FILE), defaults)?,
            )
        })
        .await
    }
    /// Parses a desktop file without replacing the saved layout.
    pub async fn import_file() -> Result<Option<Cards>, String> {
        layout_file::pick().await?.as_deref().map(read).transpose()
    }
    /// Returns the default layout for preview before saving.
    pub async fn defaults() -> Result<Cards, String> {
        read(&defaults()?)
    }
    /// Exports the last saved layout.
    pub async fn export_file() -> Result<String, String> {
        layout_file::export(FILE, defaults).await
    }
    /// Saves in mobile reading order, preserving desktop geometry where possible.
    pub async fn save(
        profile: String,
        revision: String,
        cards: Vec<Card>,
    ) -> Result<SavedCards, String> {
        let owner = profile.parse::<u64>().map_err(|_| "资料无效")?;
        let mut layouts = cards
            .into_iter()
            .map(Layout::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        if !layouts
            .windows(2)
            .all(|p| (p[0].row, p[0].column) <= (p[1].row, p[1].column))
        {
            let mut row = 0i32;
            for layout in &mut layouts {
                layout.row = row;
                layout.column = 0;
                row = row.checked_add(layout.row_span).ok_or("卡片行数过多")?;
            }
        }
        let yaml =
            pixeval_config::format_home_page_cards_yaml(layouts).map_err(|e| e.to_string())?;
        let next = state(owner, &yaml)?;
        edit_profile(owner, move |rt| {
            let path = Path::new(&rt.directories().data).join(FILE);
            if revision != layout_file::digest(&layout_file::read(&path, defaults)?) {
                return Err("布局已更改，请重新打开编辑页".into());
            }
            layout_file::write(&path, &yaml)?;
            Ok(next)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_sources_order_geometry_and_large_ids_survive_the_bridge() {
        let layout=read("- SourceKind: SingleImage\n  Row: 2\n  EntryId: 9007199254740993\n- SourceKind: Spotlight\n- SourceKind: FutureDesktopPage\n").unwrap();
        assert_eq!(layout.cards[0].kind, "Spotlight");
        assert_eq!(layout.warnings.len(), 1);
        let art = Layout::try_from(layout.cards[1].clone()).unwrap();
        assert_eq!(art.entry_id, 9_007_199_254_740_993);
        assert_eq!(art.row, 2);
        assert!(read("- SourceKind: SingleImage\n  EntryId: x").is_err());
        assert_eq!(state(0, &defaults().unwrap()).unwrap().sources.len(), 19);
    }
}
