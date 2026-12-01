use crate::accounts::profile::{OwnProfile, profile};
use crate::comments::{Comment, comment};
use crate::discovery::{DiscoveryCard, card};
use crate::routes::LinkDetail;
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use pixeval_mako::{CommentRecord, Illustration, SingleUserResponse, WorkEntry};
use serde_json::{Value, json};
use std::path::Path;

const ID: i64 = 9_007_199_254_740_993;
const AVATAR: &str = "https://i.pximg.net/avatars/bridge.png";
const COVER: &str = "https://i.pximg.net/covers/bridge.png";

#[derive(Clone, Debug, PartialEq, JsObject)]
struct Responses {
    artwork: LinkDetail,
    artist: LinkDetail,
    card: DiscoveryCard,
    comment: Comment,
    own_profile: OwnProfile,
}

#[module]
struct BridgeFixture;

#[module]
impl BridgeFixture {
    pub async fn responses() -> Responses {
        let user = json!({
            "id": ID, "name": "Artist", "account": "artist",
            "profile_image_urls": {"medium": AVATAR}, "is_followed": true
        });
        let artwork: Illustration = serde_json::from_value(json!({
            "id": ID, "title": "Sea", "type": "ugoira", "user": user,
            "image_urls": {"medium": COVER}, "width": 300, "height": 200,
            "create_date": "2025-01-02", "page_count": 4, "x_restrict": 1,
            "is_bookmarked": true, "illust_ai_type": 2, "total_bookmarks": 17,
            "total_view": ID, "tags": [{"name": "海", "translated_name": "sea"}]
        }))
        .unwrap();
        let artist: SingleUserResponse = serde_json::from_value(json!({
            "user": user, "profile": {"total_illusts": ID}
        }))
        .unwrap();
        let response: CommentRecord = serde_json::from_value(json!({
            "id": ID, "comment": "Sea", "date": "2025-01-02", "user": user
        }))
        .unwrap();
        Responses {
            artwork: LinkDetail::artwork(&artwork),
            artist: LinkDetail::user(ID, artist.clone()).unwrap(),
            card: card(WorkEntry::Illust {
                illustration: artwork,
            }),
            comment: comment(response, ID),
            own_profile: profile(ID, artist).unwrap(),
        }
    }
}

fn assert_fields(actual: &Value, expected: Value) {
    for (field, value) in expected.as_object().unwrap() {
        assert_eq!(actual.get(field), Some(value), "JavaScript field {field}");
    }
}

#[test]
fn native_responses_keep_their_fields_types_and_exact_ids_in_javascript() {
    let profile = tempfile::tempdir().unwrap();
    std::fs::write(
        profile.path().join("mobile-accounts.json"),
        json!({"active": ID, "saved": [
            {"uid": ID, "name": "Artist", "avatar": AVATAR},
            {"uid": 7, "name": "Earlier account"}
        ]})
        .to_string(),
    )
    .unwrap();
    let mut fixture = Registry::ui_set("pixeval/bridge-test");
    fixture.module::<BridgeFixture>();
    let sets = vec![crate::registry(), fixture];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/BridgeContracts.tsx");
    let bundle = nsh_testing::compile_tsx(entry, &sets).unwrap();
    let mut config = EngineConfig::new(bundle);
    config.ui_sets = sets;
    config.data_dir = Some(profile.path().to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("id:bridge-result").unwrap();
    let texts = app.screen().texts();
    let [rendered] = texts.as_slice() else {
        panic!("Expected one JS result: {texts:?}");
    };
    let result: Value = serde_json::from_str(rendered)
        .unwrap_or_else(|error| panic!("Unexpected JavaScript result {rendered}: {error}"));
    let id = "9007199254740993";
    assert_fields(
        &result["artwork"],
        json!({
            "aspectRatio": 1.5, "authorId": id, "authorName": "Artist", "authorAvatar": AVATAR,
            "cover": COVER, "pageCount": 4, "isUgoira": true, "isAi": true, "bookmarked": true,
            "createDate": "2025-01-02", "totalBookmarks": "17", "totalView": id,
            "tagTranslations": [{"name": "海", "translation": "sea"}]
        }),
    );
    assert_eq!(
        result["artwork"]["links"][0]["target"],
        json!({"kind": "user", "id": id})
    );
    assert_fields(
        &result["card"],
        json!({
            "id": id, "authorAvatar": AVATAR, "pageCount": 4, "bookmarked": true,
            "isR18": true, "isAi": true
        }),
    );
    assert_fields(
        &result["comment"],
        json!({"id": id, "userId": id, "avatar": AVATAR}),
    );
    assert_fields(
        &result["artist"],
        json!({
            "avatar": AVATAR, "followed": true, "region": null, "totalCount": null, "tagTranslations": []
        }),
    );
    let stats = result["artist"]["stats"].as_array().unwrap();
    assert_eq!(stats.len(), 1);
    assert!(
        stats[0]["label"]
            .as_str()
            .is_some_and(|label| !label.is_empty())
    );
    assert_eq!(stats[0]["value"], id);
    assert_fields(
        &result["ownProfile"],
        json!({
            "avatar": AVATAR, "stats": [{"label": "search.Illustration", "value": id}]
        }),
    );
    assert_eq!(
        result["saved"],
        json!({"activeUid": id, "accounts": [
            {"uid": id, "name": "Artist", "avatar": AVATAR},
            {"uid": "7", "name": "Earlier account", "avatar": null}
        ]})
    );
}
