use crate::accounts::{edit_profile, epoch};
use nsh_core::{
    file_dialog::FileFilter,
    picker::{FilePickRequest, PickedStatus},
    prelude::*,
};
use pixeval_config::{NavigationYamlItem, NavigationYamlSettings};
use pixeval_native::app::mobile::MobileRuntime;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::Write,
    path::{Path, PathBuf},
};

const MAX_YAML: u64 = 128 * 1024;
const FILE: &str = "navigation_menu.yaml";
const DEFAULT: &str = "newTab: Home\nheader:\n  - page: WorkRecommended\n  - page: Search\n  - page: Download\nfooter:\n  - page: WorkRanking\n  - page: BrowsingHistory\n  - page: WatchLater\n  - page: Settings\n";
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
    if yaml.len() as u64 > MAX_YAML {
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
    match std::fs::read_to_string(path(rt)) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DEFAULT.into()),
        Err(_) => Err("无法读取本资料的导航设置".into()),
    }
}
fn digest(yaml: &str) -> String {
    hex::encode(Sha256::digest(yaml.as_bytes()))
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
        let owner = epoch();
        let request = FilePickRequest::default()
            .max_size(MAX_YAML)
            .filter(FileFilter::new("导航 YAML", ["yaml", "yml"]));
        let Some(file) = pick_files(request).await.into_iter().next() else {
            return Ok(None);
        };
        if file.status != PickedStatus::Read {
            return Err("无法读取导航文件或文件超过 128 KiB".into());
        }
        if owner != epoch() {
            return Err("资料已切换".into());
        }
        let yaml = std::str::from_utf8(file.data.bytes()).map_err(|_| "导航文件须为 UTF-8")?;
        decode(yaml).map(Some)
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
            let dest = path(rt);
            let mut temp = tempfile::NamedTempFile::new_in(dest.parent().ok_or("无效的设置目录")?)
                .map_err(|_| "无法写入导航设置")?;
            temp.write_all(yaml.as_bytes())
                .and_then(|_| temp.as_file().sync_all())
                .map_err(|_| "无法写入导航设置")?;
            temp.persist(dest).map_err(|_| "无法保存导航设置")?;
            Ok(result)
        })
        .await
    }
    /// Prepares the saved YAML for export via the system share sheet.
    pub async fn export_file() -> Result<String, String> {
        let owner = epoch();
        let root = crate::accounts::share_root()?;
        edit_profile(owner, move |rt| {
            let yaml = load(rt)?;
            crate::shared_page::publish(&root, &digest(&yaml), FILE, yaml.as_bytes())
        })
        .await
    }
}
