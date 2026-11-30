use nsh_core::prelude::*;
use pixeval_mako::catalog::*;

#[derive(Clone, Debug, Default, PartialEq, JsObject)]
pub struct SearchFilters {
    pub target: String,
    pub sort: String,
    pub ai: bool,
    pub merge: bool,
    pub translated: bool,
    pub include_violations: bool,
    pub start: String,
    pub end: String,
    pub content: String,
    pub ratio: String,
    pub tool: String,
    pub width_min: String,
    pub width_max: String,
    pub height_min: String,
    pub height_max: String,
    pub language: String,
    pub length: String,
    pub length_min: String,
    pub length_max: String,
    pub original: bool,
    pub genre: String,
    pub replaceable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: &str = "2024-03-02";
    fn defaults() -> SearchFilters {
        SearchFilters {
            target: "partial".into(),
            sort: "date_desc".into(),
            merge: true,
            translated: true,
            ..Default::default()
        }
    }

    #[test]
    fn desktop_illustration_parameters_match_mobile_input() {
        let f = SearchFilters {
            target: "text".into(),
            sort: "date_asc".into(),
            ai: true,
            start: "2024-02-29".into(),
            end: TODAY.into(),
            content: "ugoira".into(),
            ratio: "horizontal".into(),
            width_min: "800".into(),
            height_max: "960".into(),
            tool: "Clip Studio".into(),
            ..defaults()
        };
        let WorkSearch::Art(p) = build("illust", "red fox".into(), &f, false, TODAY).unwrap()
        else {
            panic!()
        };
        let expected = IllustrationSearchParams {
            word: "red fox".into(),
            search_target: IllustSearchTarget::TitleAndCaption,
            sort: SortOrder::DateAsc,
            search_ai_type: Some(1),
            merge_plain_keyword_results: Some(true),
            include_translated_tag_results: Some(true),
            include_potential_violation_works: Some(false),
            start_date: QueryDate::parse_iso("2024-02-29"),
            end_date: QueryDate::parse_iso(TODAY),
            content_type: Some(IllustContentType::Ugoira),
            ratio_pattern: Some(RatioPattern::Landscape),
            width_min: Some(800),
            height_max: Some(960),
            tool: Some("Clip Studio".into()),
            ..Default::default()
        };
        assert_eq!(
            illustration_search_url("for_android", &p),
            illustration_search_url("for_android", &expected)
        );
    }

    #[test]
    fn novel_genre_requires_original_and_custom_lengths_require_premium() {
        let mut f = SearchFilters {
            target: "exact".into(),
            language: "ja".into(),
            length: "reading_time".into(),
            length_min: "10".into(),
            length_max: "59".into(),
            genre: "7".into(),
            replaceable: true,
            ..defaults()
        };
        let WorkSearch::Novel(p) = build("novel", "fox".into(), &f, false, TODAY).unwrap() else {
            panic!()
        };
        let expected = NovelSearchParams {
            word: "fox".into(),
            search_target: NovelSearchTarget::ExactMatchForTags,
            search_ai_type: Some(0),
            lang: Some("ja".into()),
            content_length_option: Some(NovelContentLengthOption::ReadingTime),
            content_length_min: Some(10),
            content_length_max: Some(59),
            is_replaceable_only: Some(true),
            merge_plain_keyword_results: Some(true),
            include_translated_tag_results: Some(true),
            include_potential_violation_works: Some(false),
            ..Default::default()
        };
        assert_eq!(
            novel_search_url("for_ios", &p),
            novel_search_url("for_ios", &expected)
        );
        f.length_max = "60".into();
        assert!(build("novel", "fox".into(), &f, false, TODAY).is_err());
        f.sort = "popular_desc".into();
        f.original = true;
        let WorkSearch::Novel(p) = build("novel", "fox".into(), &f, true, TODAY).unwrap() else {
            panic!()
        };
        assert_eq!(p.genre, Some(7));
        assert_eq!(p.content_length_max, Some(60));
        assert_eq!(p.sort, SortOrder::PopularDesc);
    }

    #[test]
    fn rejects_reversed_ranges_future_dates_and_noncanonical_values() {
        for (min, max) in [("24", "12"), ("-1", ""), ("1.5", "")] {
            assert!(range(min, max).is_err());
        }
        for value in ["2023-02-29", "2024-03-03", "2024-3-01"] {
            assert!(date(value, TODAY).is_err());
        }
        let mut f = defaults();
        f.start = TODAY.into();
        f.end = "2024-02-29".into();
        assert!(build("illust", "tag".into(), &f, true, TODAY).is_err());
        f.end.clear();
        f.sort = "popular_desc".into();
        assert!(build("illust", "tag".into(), &f, false, TODAY).is_err());
    }
}

fn optional(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn number(value: &str) -> Result<Option<i32>, String> {
    optional(value)
        .map(|s| {
            s.parse::<i32>()
                .ok()
                .filter(|n| *n >= 0)
                .ok_or_else(|| "search.NumericError".to_owned())
        })
        .transpose()
}

fn range(min: &str, max: &str) -> Result<(Option<i32>, Option<i32>), String> {
    let (min, max) = (number(min)?, number(max)?);
    if matches!((min, max), (Some(a), Some(b)) if a > b) {
        return Err("search.RangeError".into());
    }
    Ok((min, max))
}

fn date(input: &str, today: &str) -> Result<Option<QueryDate>, String> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(None);
    }
    let value = QueryDate::parse_iso(input).ok_or("search.DateError")?;
    if input > today {
        return Err("search.FutureDate".into());
    }
    Ok(Some(value))
}

pub enum WorkSearch {
    Art(IllustrationSearchParams),
    Novel(NovelSearchParams),
}

pub fn build(
    kind: &str,
    word: String,
    f: &SearchFilters,
    premium: bool,
    today: &str,
) -> Result<WorkSearch, String> {
    let sort = match f.sort.as_str() {
        "date_desc" => SortOrder::DateDesc,
        "date_asc" => SortOrder::DateAsc,
        "popular_desc" if premium => SortOrder::PopularDesc,
        "popular_desc" => return Err("search.PremiumSort".into()),
        _ => return Err("search.InvalidSort".into()),
    };
    let (start_date, end_date) = (date(&f.start, today)?, date(&f.end, today)?);
    if start_date.is_some() && end_date.is_some() && f.start.trim() > f.end.trim() {
        return Err("search.DateRange".into());
    }
    let search_ai_type = Some(i32::from(f.ai));
    match kind {
        "illust" => {
            let (width_min, width_max) = range(&f.width_min, &f.width_max)?;
            let (height_min, height_max) = range(&f.height_min, &f.height_max)?;
            let search_target = match f.target.as_str() {
                "partial" => IllustSearchTarget::PartialMatchForTags,
                "exact" => IllustSearchTarget::ExactMatchForTags,
                "text" => IllustSearchTarget::TitleAndCaption,
                "keyword" => IllustSearchTarget::Keyword,
                _ => return Err("search.InvalidMatch".into()),
            };
            let content_type = match f.content.as_str() {
                "" => None,
                "illust" => Some(IllustContentType::Illustration),
                "manga" => Some(IllustContentType::Manga),
                "ugoira" => Some(IllustContentType::Ugoira),
                _ => return Err("search.InvalidType".into()),
            };
            let ratio_pattern = match f.ratio.as_str() {
                "" => None,
                "horizontal" => Some(RatioPattern::Landscape),
                "vertical" => Some(RatioPattern::Portrait),
                "square" => Some(RatioPattern::Square),
                _ => return Err("search.InvalidRatio".into()),
            };
            Ok(WorkSearch::Art(IllustrationSearchParams {
                word,
                search_target,
                sort,
                search_ai_type,
                start_date,
                end_date,
                content_type,
                ratio_pattern,
                width_min,
                width_max,
                height_min,
                height_max,
                tool: optional(&f.tool),
                merge_plain_keyword_results: Some(f.merge),
                include_translated_tag_results: Some(f.translated),
                include_potential_violation_works: Some(f.include_violations),
            }))
        }
        "novel" => {
            let search_target = match f.target.as_str() {
                "partial" => NovelSearchTarget::PartialMatchForTags,
                "exact" => NovelSearchTarget::ExactMatchForTags,
                "text" => NovelSearchTarget::Text,
                "keyword" => NovelSearchTarget::Keyword,
                _ => return Err("search.InvalidMatch".into()),
            };
            let content_length_option = match f.length.as_str() {
                "" => None,
                "text_length" => Some(NovelContentLengthOption::TextLength),
                "word_count" => Some(NovelContentLengthOption::WordCount),
                "reading_time" => Some(NovelContentLengthOption::ReadingTime),
                _ => return Err("search.InvalidLength".into()),
            };
            let (min, max) = if content_length_option.is_some() {
                range(&f.length_min, &f.length_max)?
            } else {
                (None, None)
            };
            let free = match content_length_option {
                Some(NovelContentLengthOption::ReadingTime) => matches!(
                    (min, max),
                    (None, None)
                        | (None, Some(9))
                        | (Some(10), Some(59))
                        | (Some(60), Some(179))
                        | (Some(180), None)
                ),
                _ => matches!(
                    (min, max),
                    (None, None)
                        | (None, Some(4999))
                        | (Some(5000), Some(19999))
                        | (Some(20000), Some(79999))
                        | (Some(80000), None)
                ),
            };
            if !premium && !free {
                return Err(if f.length == "reading_time" {
                "search.PremiumTime"
            } else { "search.PremiumLength" }.into());
            }
            Ok(WorkSearch::Novel(NovelSearchParams {
                word,
                search_target,
                sort,
                search_ai_type,
                start_date,
                end_date,
                lang: optional(&f.language),
                content_length_option,
                content_length_min: min,
                content_length_max: max,
                is_original_only: f.original.then_some(true),
                genre: if f.original {
                    number(&f.genre)?.filter(|g| *g > 0)
                } else {
                    None
                },
                is_replaceable_only: f.replaceable.then_some(true),
                merge_plain_keyword_results: Some(f.merge),
                include_translated_tag_results: Some(f.translated),
                include_potential_violation_works: Some(f.include_violations),
            }))
        }
        _ => Err("search.ChooseWork".into()),
    }
}
