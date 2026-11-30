// These are the same Markdown assets shown by the desktop help page.
macro_rules! asset {
    ($locale:literal, $name:literal) => {
        include_str!(concat!(
            "../../../../../src/Pixeval/Assets/Help/",
            $locale,
            "/",
            $name,
            ".md"
        ))
    };
}

pub(super) fn document(language: &str, topic: Option<&str>) -> &'static str {
    let primary = language
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    macro_rules! localized {
        ($name:literal) => {
            match primary.as_str() {
                "en" => asset!("en-US", $name),
                "ru" => asset!("ru-RU", $name),
                _ => asset!("zh-Hans", $name),
            }
        };
    }
    match topic {
        Some("simple-filters") if primary == "fr" => asset!("fr-FR", "QueryFilterSimpleHelp"),
        Some("filters") | None if primary == "fr" => asset!("fr-FR", "QueryFilterHelp"),
        Some("download" | "macros") if primary == "fr" => asset!("fr-FR", "DownloadMacroHelp"),
        Some("simple-filters") => localized!("QueryFilterSimpleHelp"),
        Some("download" | "macros") => localized!("DownloadMacroHelp"),
        Some("subscriptions") => localized!("WorkSubscriptionsHelp"),
        Some("mcp") => localized!("McpHelp"),
        _ => localized!("QueryFilterHelp"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_help_by_language_and_falls_back_per_topic() {
        assert_eq!(
            document("fr-FR", Some("simple-filters")),
            asset!("fr-FR", "QueryFilterSimpleHelp")
        );
        assert_eq!(
            document("fr-CA", Some("filters")),
            asset!("fr-FR", "QueryFilterHelp")
        );
        assert_eq!(document("fr", Some("macros")), asset!("fr-FR", "DownloadMacroHelp"));
        assert_eq!(
            document("RU_ru", Some("macros")),
            asset!("ru-RU", "DownloadMacroHelp")
        );
        assert_eq!(
            document("ru", Some("subscriptions")),
            asset!("ru-RU", "WorkSubscriptionsHelp")
        );
        assert_eq!(document("en-GB", Some("mcp")), asset!("en-US", "McpHelp"));
        assert_eq!(
            document("zh-Hans", None),
            asset!("zh-Hans", "QueryFilterHelp")
        );
        assert_eq!(document("es", Some("mcp")), asset!("zh-Hans", "McpHelp"));
        assert_eq!(document("", Some("unknown")), document("zh", None));
    }
}
