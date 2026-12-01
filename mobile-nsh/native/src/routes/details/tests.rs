use super::*;
use serde_json::json;

// Translation-aware projections run inside the same NSH Core environment used by the app.
fn in_app(test: fn()) {
    use nsh_core::{ApproxTextEngine, Core, Size};
    let mut core = Core::new(ApproxTextEngine, Size::new(px(390.0), px(844.0)));
    let mut fixture = Registry::new();
    fixture.setup(test);
    core.set_components(fixture);
}

const LONG_ID: i64 = 9_007_199_254_740_993;

#[test]
fn legacy_detail_shape_skips_new_optional_fields() {
    let legacy = json!({ "title": "Legacy", "summary": "Summary", "tags": ["yuki"], "links": [] });
    let detail = nsh_core::element::from_json::<LinkDetail>(&legacy).unwrap();
    assert_eq!(detail.title, "Legacy");
    assert!(!detail.is_ai && !detail.is_ugoira);
    assert!(detail.stats.is_empty() && detail.tag_translations.is_empty());
    assert!(detail.cover.is_none() && detail.author_id.is_none() && detail.followed.is_none());
}

#[test]
fn illustration_metadata_preserves_identifiers_translations_and_high_resolution_art() {
    in_app(|| {
        let data: Illustration = serde_json::from_value(json!({
        "id": 17, "type": "manga", "title": "Daybreak", "width": 1200, "height": 800,
        "image_urls": {"large": "https://i.pximg.net/large.jpg", "medium": "https://i.pximg.net/small.jpg"},
        "user": {"id": LONG_ID, "name": "Aya", "account": "aya", "is_followed": true,
            "profile_image_urls": {"medium": "https://i.pximg.net/aya.jpg"}},
        "series": {"id": LONG_ID + 2, "title": "Valley"},
        "tags": [{"name": "山", "translated_name": "Mountain"}, {"name": "朝"}],
        "caption": "<p>Sun &amp; rain<br>山</p><script>hidden()</script><p>Next</p>",
        "create_date": "2025-10-06T08:00:00+09:00", "illust_ai_type": 2,
        "meta_pages": [{"image_urls": {}}, {"image_urls": {}}], "page_count": 1,
        "is_bookmarked": true, "total_bookmarks": 8, "total_view": LONG_ID
    })).unwrap();
        let detail = LinkDetail::artwork(&data);
        assert_eq!(detail.author_id.as_deref(), Some("9007199254740993"));
        assert_eq!(detail.author_name.as_deref(), Some("Aya"));
        assert_eq!(
            detail.author_avatar.as_deref(),
            Some("https://i.pximg.net/aya.jpg")
        );
        assert_eq!(
            detail.cover.as_deref(),
            Some("https://i.pximg.net/large.jpg")
        );
        assert_eq!(
            (detail.aspect_ratio, detail.width, detail.height),
            (Some(1.5), Some(1200), Some(800))
        );
        assert_eq!(
            (detail.page_count, detail.download_pages),
            (Some(2), Some(2))
        );
        assert!(detail.is_ai && !detail.is_ugoira);
        assert_eq!(
            (detail.followed, detail.bookmarked),
            (Some(true), Some(true))
        );
        assert_eq!(detail.total_bookmarks.as_deref(), Some("8"));
        assert_eq!(detail.total_view.as_deref(), Some("9007199254740993"));
        assert_eq!(detail.create_date, Some(data.create_date.clone()));
        assert_eq!(detail.tags, ["山", "朝"]);
        assert_eq!(
            detail.tag_translations,
            [TagTranslation {
                name: "山".into(),
                translation: "Mountain".into()
            }]
        );
        assert_eq!(detail.caption.as_deref(), Some("Sun & rain\n山\n\nNext"));
        assert_eq!(detail.links[1].target.id, "9007199254740995");
        assert_eq!(detail.links[1].target.kind, "manga-series");

        let mut animation = data;
        animation.illust_type = pixeval_mako::IllustContentType::Ugoira;
        let detail = LinkDetail::artwork(&animation);
        assert!(detail.is_ugoira);
        assert_eq!(detail.download_pages, None);
    });
}

#[test]
fn novel_metadata_handles_missing_fields_and_rejects_untrusted_image_sources() {
    in_app(|| {
        let novel: Novel = serde_json::from_value(json!({
        "id": LONG_ID, "title": "April", "image_urls": {"large": "https://untrusted.example/no.jpg",
            "medium": "https://i.pximg.net/novel.jpg"},
        "user": {"id": LONG_ID, "name": "L", "account": "l"},
        "series": {"id": LONG_ID + 2, "title": "Series"},
        "caption": "  First\nsecond  ", "novel_ai_type": 2, "text_length": 1234, "page_count": 3,
        "create_date": "2025-11-01", "total_view": 8, "total_bookmarks": 0
    }))
    .unwrap();
        let detail = LinkDetail::novel(&novel);
        assert_eq!(detail.author_id.as_deref(), Some("9007199254740993"));
        assert_eq!((detail.is_ai, detail.bookmarked), (true, Some(false)));
        assert_eq!(detail.links[1].target.kind, "novel-series");
        assert_eq!(
            detail.cover.as_deref(),
            Some("https://i.pximg.net/novel.jpg")
        );
        assert_eq!(detail.caption.as_deref(), Some("First\nsecond"));
        assert_eq!(
            (detail.page_count, detail.text_length),
            (Some(3), Some(1234))
        );
        assert_eq!(
            (
                detail.author_avatar,
                detail.aspect_ratio,
                detail.download_pages
            ),
            (None, None, None)
        );
        assert_eq!(detail.total_bookmarks.as_deref(), Some("0"));

        let missing = LinkDetail::artwork(&Illustration::default());
        assert_eq!(
            (
                missing.cover,
                missing.author_id,
                missing.caption,
                missing.page_count
            ),
            (None, None, None, None)
        );
        assert!(missing.tag_translations.is_empty());
    });
}

#[test]
fn profile_only_exposes_supplied_fields_and_checks_the_requested_identity() {
    in_app(|| {
        let mut item: SingleUserResponse = serde_json::from_value(json!({
        "user": {"id": LONG_ID, "name": "Kana", "account": "kana", "comment": "<b>Blue</b> &amp; grey",
            "profile_image_urls": {"medium": "https://s.pximg.net/avatar.jpg"}, "is_followed": true},
        "profile": {"background_image_url": "https://i.pximg.net/banner.jpg", "region":"Kyoto",
            "total_illusts": 3, "total_manga": 0, "total_novels": 7}
    })).unwrap();
        assert!(LinkDetail::user(42, item.clone()).is_err());
        let user = LinkDetail::user(LONG_ID, item.clone()).unwrap();
        assert_eq!(
            user.avatar.as_deref(),
            Some("https://s.pximg.net/avatar.jpg")
        );
        assert_eq!(
            user.background.as_deref(),
            Some("https://i.pximg.net/banner.jpg")
        );
        assert_eq!(
            (user.handle.as_deref(), user.region.as_deref()),
            (Some("kana"), Some("Kyoto"))
        );
        assert_eq!(
            user.stats
                .iter()
                .map(|s| s.value.as_str())
                .collect::<Vec<_>>(),
            ["3", "0", "7"]
        );
        assert_eq!(user.caption.as_deref(), Some("Blue & grey"));
        assert_eq!((user.total_count, user.followed), (Some(10), Some(true)));
        item.profile.total_manga = None;
        assert_eq!(LinkDetail::user(LONG_ID, item).unwrap().total_count, None);
    });
}

#[test]
fn manga_and_novel_series_give_the_exact_first_and_latest_work_ids() {
    in_app(|| {
        let mut item: WorkSeriesDetailResult = serde_json::from_value(json!({
        "detail": {"id": 31, "title": "A series", "url": "https://i.pximg.net/series.jpg",
            "caption": "<p>Part &#50;</p>", "latest_content_id": LONG_ID+2, "watchlist_added": true,
            "user": {"id": LONG_ID+4, "name": "R", "account": "r"}, "content_count": 0},
        "first_work_id": LONG_ID, "first_work_title": "Start", "total_works_count": 0
    }))
    .unwrap();
        for (novel, kind) in [(false, "artwork"), (true, "novel")] {
            let detail = LinkDetail::series(&item, novel);
            assert_eq!(
                detail.cover.as_deref(),
                Some("https://i.pximg.net/series.jpg")
            );
            assert_eq!(detail.caption.as_deref(), Some("Part 2"));
            assert_eq!(detail.watched, Some(true));
            assert_eq!(detail.followed, detail.watched);
            assert_eq!(detail.total_count, Some(0));
            assert_eq!(detail.stats[0].value, "0");
            assert_eq!(detail.handle.as_deref(), Some("r"));
            assert_eq!(detail.author_id.as_deref(), Some("9007199254740997"));
            assert_eq!(
                (
                    detail.links[1].target.kind.as_str(),
                    detail.links[1].target.id.as_str()
                ),
                (kind, "9007199254740995")
            );
            assert_eq!(
                (
                    detail.links[2].target.kind.as_str(),
                    detail.links[2].target.id.as_str()
                ),
                (kind, "9007199254740993")
            );
        }
        item.detail.published_content_count = None;
        assert_eq!(LinkDetail::series(&item, true).total_count, None);
    });
}
