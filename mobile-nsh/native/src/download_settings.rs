use nsh_core::prelude::*;
use pixeval_download::plan::{DownloadPolicy, plan_pixiv};
use pixeval_mako::{
    IllustContentType, Illustration, ImageUrls, MetaPage, MetaSinglePage, Novel, User,
};
use std::path::{Component, Path};

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct DownloadOptions {
    pub profile: String,
    pub pattern: String,
    pub concurrency: u32,
    pub overwrite: bool,
    pub manga: String,
    pub animation: String,
    pub novel: String,
    pub mp4_available: bool,
}

pub(super) fn validate(value: &DownloadOptions, mp4: bool) -> Result<(), String> {
    if !(1..=64).contains(&value.concurrency) {
        return Err("并发数须在 1 至 64 之间".into());
    }
    if !matches!(value.manga.as_str(), "Original" | "Zip" | "Cbz")
        || !matches!(
            value.animation.as_str(),
            "Original" | "OriginalZip" | "Gif" | "Apng" | "Webp" | "Mp4"
        )
        || !matches!(value.novel.as_str(), "OriginalTxt" | "Md" | "Html" | "Epub")
    {
        return Err("未知下载格式".into());
    }
    if value.animation == "Mp4" && !mp4 {
        return Err("此设备没有可用的 MP4 编码器".into());
    }
    if value.pattern.trim().is_empty() {
        return Err("请输入下载路径宏".into());
    }
    let diagnostics = pixeval_download::analyze(&value.pattern).diagnostics;
    if let Some(issue) = diagnostics.first() {
        use pixeval_download::MacroDiagnosticKind::*;
        let message = match issue.kind {
            UnexpectedToken => "意外的标记",
            ExpectedLeftBraceAfterAt => "@ 后缺少左花括号",
            ExpectedMacroName => "缺少宏名称",
            MissingRightBrace => "缺少右花括号",
            MissingConditionalSeparator => "缺少条件分隔符",
            UnknownMacroName => "未知宏名称",
            NonParameterizedMacroBearingParameter => "此宏不接受参数",
            ConditionalBranchesMissing => "缺少条件分支",
            InvalidFormatter => "格式说明无效",
            MacroContextRestrictionNotSatisfied => "当前类型不支持此宏",
            MacroShouldBeInLastSegment => "此宏应位于路径的最后一段",
        };
        return Err(format!(
            "命名规则位置 {}（长度 {}）：{} {}",
            issue.span.start + 1,
            issue.span.length,
            message,
            issue.arguments.join(" ")
        ));
    }
    Ok(())
}

pub(super) fn previews(value: &DownloadOptions, base: &Path) -> Result<Vec<String>, String> {
    let policy = DownloadPolicy {
        overwrite: value.overwrite,
        illustration_format: value.manga.clone(),
        ugoira_format: value.animation.clone(),
        novel_format: value.novel.clone(),
    };
    let user = User {
        id: 314,
        name: "示例画师".into(),
        account: "art".into(),
        ..Default::default()
    };
    let image = ImageUrls {
        original: Some("https://i.pximg.net/preview.jpg".into()),
        ..Default::default()
    };
    let art = Illustration {
        id: 123,
        title: "海边".into(),
        user: user.clone(),
        page_count: 1,
        create_date: "2024-01-02T08:00:00Z".into(),
        meta_single_page: MetaSinglePage {
            original_image_url: image.original.clone(),
        },
        ..Default::default()
    };
    let manga = Illustration {
        id: 234,
        title: "雨天".into(),
        page_count: 2,
        illust_type: IllustContentType::Manga,
        meta_pages: vec![
            MetaPage {
                image_urls: image.clone(),
            },
            MetaPage { image_urls: image },
        ],
        ..art.clone()
    };
    let animation = Illustration {
        id: 345,
        title: "风车".into(),
        illust_type: IllustContentType::Ugoira,
        ..art.clone()
    };
    let novel = Novel {
        id: 456,
        title: "山路".into(),
        user,
        create_date: art.create_date.clone(),
        ..Default::default()
    };
    let samples = [
        ("插画", false, serde_json::to_string(&art)),
        ("漫画", false, serde_json::to_string(&manga)),
        ("Ugoira", false, serde_json::to_string(&animation)),
        ("小说", true, serde_json::to_string(&novel)),
    ];
    let relative = |raw: &str| -> Result<String, String> {
        let child = Path::new(raw)
            .strip_prefix(base)
            .map_err(|_| "命名规则必须位于当前资料的下载目录内")?;
        if child.as_os_str().is_empty()
            || child
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("命名规则必须生成下载目录下的相对文件名".into());
        }
        Ok(child.to_string_lossy().replace('\\', "/"))
    };
    samples
        .into_iter()
        .map(|(name, novel, json)| {
            let plan = plan_pixiv(
                &json.map_err(|e| e.to_string())?,
                novel,
                -1,
                &value.pattern,
                &base.to_string_lossy(),
                0,
                "",
                &policy,
            )?;
            relative(&plan.destination)?;
            let outputs = if name == "漫画" && value.manga == "Original" {
                let paths = plan
                    .files
                    .iter()
                    .map(|f| relative(&f.destination))
                    .collect::<Result<Vec<_>, _>>()?;
                if paths.windows(2).any(|pair| pair[0] == pair[1]) {
                    return Err("漫画逐页下载需要在命名规则中加入 @{pic_set_index}".into());
                }
                paths.join("、")
            } else {
                relative(&plan.open_destination)?
            };
            Ok(format!("{name} · {outputs}"))
        })
        .collect()
}

/// Profile-specific output formats, paths and queue policy.
#[module]
pub struct DownloadSettings;

#[module]
impl DownloadSettings {
    /// Reads the current preferences and native MP4 capability.
    pub async fn read() -> Result<DownloadOptions, String> {
        let session = crate::runtime().await?;
        let prefs = session.preferences();
        Ok(DownloadOptions {
            profile: crate::accounts::epoch().to_string(),
            pattern: prefs.download_path_macro,
            concurrency: prefs.download_concurrency,
            overwrite: prefs.overwrite,
            manga: prefs.illustration_format,
            animation: prefs.ugoira_format,
            novel: prefs.novel_format,
            mp4_available: session.downloads().supports_mp4_export(),
        })
    }
    /// Uses the same planner as the live queue without enqueuing tasks.
    pub async fn preview(value: DownloadOptions) -> Result<Vec<String>, String> {
        let session = crate::runtime().await?;
        validate(&value, session.downloads().supports_mp4_export())?;
        previews(&value, Path::new(&session.directories().downloads))
    }
    /// Validates all four previews and commits settings to the original profile.
    pub async fn save(value: DownloadOptions) -> Result<(), String> {
        let version = value.profile.parse::<u64>().map_err(|_| "资料无效")?;
        crate::accounts::edit_profile(version, move |session| {
            validate(&value, session.downloads().supports_mp4_export())?;
            previews(&value, Path::new(&session.directories().downloads))?;
            session.edit_preferences(|p| {
                p.download_path_macro = value.pattern;
                p.download_concurrency = value.concurrency;
                p.overwrite = value.overwrite;
                p.illustration_format = value.manga;
                p.ugoira_format = value.animation;
                p.novel_format = value.novel;
            })
        })
        .await
    }
}
