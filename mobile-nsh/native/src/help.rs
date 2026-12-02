use crate::accounts::{edit_profile, epoch};
use nsh_core::prelude::*;

#[derive(Debug, Clone, PartialEq, Props)]
pub struct HelpDocumentProps {
    /// The localized Markdown displayed on the selected help topic.
    pub markdown: Prop<Option<SharedString>>,
}

/// Selectable Markdown for the bundled help pages. Keeps the native TextView's
/// formatting, link actions, syntax highlighting and text selection.
#[component]
pub fn HelpDocument(props: HelpDocumentProps) -> impl IntoElement {
    nsh_base::text_view()
        .markdown(move || props.markdown.get())
        .selectable(true)
}

fn language(tag: &str) -> &'static str {
    match tag
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "en" => "en-US",
        "ru" => "ru-RU",
        "fr" => "fr-FR",
        _ => "zh-Hans",
    }
}
#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct HelpText {
    pub profile: String,
    pub choice: String,
    pub language: String,
    pub markdown: String,
}
/// Looks up built-in filter and download documentation without a connection.
#[module]
pub struct MobileHelp;
#[module]
impl MobileHelp {
    /// Selects the device language when no profile override exists.
    pub async fn read(system: String, topic: String) -> Result<HelpText, String> {
        if !matches!(
            topic.as_str(),
            "simple-filters" | "filters" | "macros" | "subscriptions"
        ) {
            return Err("未知帮助主题".into());
        }
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |rt| {
            let choice = rt.preferences().language;
            let lang = language(if choice.is_empty() { &system } else { &choice });
            let uses_mobile_text = topic == "subscriptions";
            let markdown = if uses_mobile_text {
                String::new()
            } else {
                rt.localized_help(lang, &topic).into()
            };
            Ok(HelpText {
                profile: owner.to_string(),
                choice,
                language: lang.into(),
                markdown,
            })
        })
        .await
    }
    /// Returns this profile's interface language, or an empty string to follow the device.
    pub async fn language_choice() -> Result<String, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, |rt| Ok(rt.preferences().language)).await
    }
    /// Saves the preferred language for this profile.
    pub async fn set_language(profile: String, lang: String) -> Result<(), String> {
        if !matches!(lang.as_str(), "" | "zh-Hans" | "en-US" | "fr-FR" | "ru-RU") {
            return Err("未知语言".into());
        }
        let owner = profile.parse::<u64>().map_err(|_| "资料无效")?;
        edit_profile(owner, move |rt| {
            rt.edit_preferences(|p| p.language = lang)?;
            Ok(())
        })
        .await
    }
}
