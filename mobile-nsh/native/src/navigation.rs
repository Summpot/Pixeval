use crate::accounts::{edit_profile, epoch};
use crate::layout_file::{self, digest};
use nsh_core::prelude::*;
use pixeval_config::{NavigationYamlItem, NavigationYamlSettings};
use pixeval_native::app::mobile::MobileRuntime;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

const FILE: &str = "navigation_menu.yaml";
const DEFAULT: &str = "newTab: Home\nheader:\n  - page: Home\n  - page: WorkRecommended\n  - page: Search\n  - page: Download\nfooter:\n  - page: WorkRanking\n  - page: BrowsingHistory\n  - page: WatchLater\n  - page: Settings\n";
const PAGES: &[&str] = &[
    "Home",
    "Search",
    "WorkRecommended",
    "WorkRanking",
    "WorkBookmarks",
    "WorkFollowing",
    "WorkMyPixiv",
    "WorkNew",
    "Series",
    "UserRecommended",
    "Spotlight",
    "UserFollowing",
    "UserFollower",
    "UserMyPixiv",
    "BrowsingHistory",
    "WatchLater",
    "Download",
    "Settings",
];

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Entry {
    pub page: String,
    pub title: String,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Menu {
    pub bar: Vec<Entry>,
    pub more: Vec<Entry>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct SavedMenu {
    pub profile: String,
    pub revision: String,
    pub menu: Menu,
    pub pages: Vec<String>,
}

fn decode(yaml: &str) -> Result<Menu, String> {
    if yaml.len() as u64 > layout_file::LIMIT {
        return Err("导航文件超过 128 KiB".into());
    }
    let json = pixeval_config::yaml_to_json(yaml.to_owned()).map_err(|e| e.to_string())?;
    let input: NavigationYamlSettings =
        serde_json::from_str(&json).map_err(|_| "导航文件结构无效")?;
    let mut pages = PAGES.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if let Some(tab) = &input.new_tab {
        pages.push(tab.clone())
    }
    let mut icons = Vec::new();
    fn collect(nodes: &[NavigationYamlItem], pages: &mut Vec<String>, icons: &mut Vec<String>) {
        for node in nodes {
            if let Some(page) = &node.page {
                pages.push(page.clone())
            }
            if let Some(icon) = &node.icon {
                icons.push(icon.clone())
            }
            if let Some(children) = &node.children {
                collect(children, pages, icons)
            }
        }
    }
    for section in [&input.header, &input.footer].into_iter().flatten() {
        collect(section, &mut pages, &mut icons);
    }
    let validation = pixeval_config::parse_navigation_yaml(yaml.to_owned(), pages, icons, None);
    if !validation.is_valid {
        return Err(validation
            .diagnostics
            .iter()
            .map(|d| format!("第 {} 行 · {}", d.line, d.message))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let mut menu = Menu {
        bar: Vec::new(),
        more: Vec::new(),
        warnings: Vec::new(),
    };
    let mut seen = HashSet::new();
    fn flatten(
        items: Vec<NavigationYamlItem>,
        header: bool,
        menu: &mut Menu,
        seen: &mut HashSet<String>,
    ) {
        for node in items {
            if let Some(name) = node.page {
                let Some(page) = PAGES.iter().find(|p| p.eq_ignore_ascii_case(&name)) else {
                    menu.warnings
                        .push(format!("已跳过此移动端未提供的页面 · {name}"));
                    continue;
                };
                if !seen.insert(page.to_string()) {
                    menu.warnings.push(format!("已合并重复入口 · {page}"));
                    continue;
                }
                let title = node.title.unwrap_or_default();
                let entry = Entry {
                    page: page.to_string(),
                    title,
                };
                if header && menu.bar.len() < 4 {
                    menu.bar.push(entry)
                } else {
                    menu.more.push(entry)
                }
            } else if let Some(children) = node.children {
                flatten(children, header, menu, seen)
            }
        }
    }
    flatten(input.header.unwrap_or_default(), true, &mut menu, &mut seen);
    flatten(
        input.footer.unwrap_or_default(),
        false,
        &mut menu,
        &mut seen,
    );
    Ok(menu)
}
fn encode(menu: &Menu) -> Result<String, String> {
    let items = |entries: &[Entry]| {
        entries
            .iter()
            .map(|e| NavigationYamlItem {
                page: Some(e.page.clone()),
                title: (!e.title.trim().is_empty()).then(|| e.title.clone()),
                folder: None,
                children: None,
                icon: None,
            })
            .collect()
    };
    pixeval_config::format_navigation_yaml(NavigationYamlSettings {
        new_tab: Some("Home".into()),
        header: Some(items(&menu.bar)),
        footer: Some(items(&menu.more)),
    })
    .map_err(|e| e.to_string())
}
fn path(rt: &MobileRuntime) -> PathBuf {
    Path::new(&rt.directories().data).join(FILE)
}
fn load(rt: &MobileRuntime) -> Result<String, String> {
    layout_file::read(&path(rt), || Ok(DEFAULT.into()))
}
fn state(owner: u64, yaml: &str) -> Result<SavedMenu, String> {
    Ok(SavedMenu {
        profile: owner.to_string(),
        revision: digest(yaml),
        menu: decode(yaml)?,
        pages: PAGES.iter().map(|s| s.to_string()).collect(),
    })
}

/// Edits the active profile's desktop-compatible navigation menu.
#[module]
pub struct MobileNavigation;
#[module]
impl MobileNavigation {
    /// Reads the user's bottom bar and overflow entries.
    pub async fn list() -> Result<SavedMenu, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| state(owner, &load(rt)?)).await
    }
    /// Displays import diagnostics before any local changes.
    pub async fn import_file() -> Result<Option<Menu>, String> {
        layout_file::pick()
            .await?
            .as_deref()
            .map(decode)
            .transpose()
    }
    /// Returns the default draft. Saving applies it.
    pub async fn defaults() -> Result<Menu, String> {
        decode(DEFAULT)
    }
    /// Replaces a validated layout if the profile and its previous settings are still current.
    pub async fn save(profile: String, revision: String, menu: Menu) -> Result<SavedMenu, String> {
        let owner = profile.parse::<u64>().map_err(|_| "资料无效")?;
        if menu.bar.len() > 4 {
            return Err("底栏最多放置四个入口".into());
        }
        let yaml = encode(&menu)?;
        let result = state(owner, &yaml)?;
        if !result.menu.warnings.is_empty() {
            return Err(result.menu.warnings.join("\n"));
        }
        edit_profile(owner, move |rt| {
            if digest(&load(rt)?) != revision {
                return Err("导航已更改，请重新打开编辑页".into());
            }
            layout_file::write(&path(rt), &yaml)?;
            Ok(result)
        })
        .await
    }
    /// Prepares the saved YAML for export via the system share sheet.
    pub async fn export_file() -> Result<String, String> {
        layout_file::export(FILE, || Ok(DEFAULT.into())).await
    }
}
