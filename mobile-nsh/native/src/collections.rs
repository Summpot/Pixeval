use crate::accounts::profile::AccountRequest;
use crate::discovery::{Results, register};
use nsh_core::prelude::*;
use pixeval_mako::{MakoClient, PrivacyRestrict, SimpleWorkKind, WorkKind};

fn feed(client: &MakoClient, viewer: i64, id: i64, source: &str) -> Result<Results, String> {
    use PrivacyRestrict::{Private, Public};
    use Results::{Users, Works};
    use SimpleWorkKind::{Illustration, Novel};
    if source == "recommended" {
        return Ok(Users(client.user_recommended()));
    }
    if id <= 0 {
        return Err("无效的条目 ID".into());
    }
    Ok(match source {
        "illustrations" => Works(client.work_posted_unified(WorkKind::Illustration, id)),
        "manga" => Works(client.work_posted_unified(WorkKind::Manga, id)),
        "novels" => Works(client.work_posted_unified(WorkKind::Novel, id)),
        "bookmarked-art" => Works(client.work_bookmarks_unified(Illustration, id, Public, None)),
        "bookmarked-novels" => Works(client.work_bookmarks_unified(Novel, id, Public, None)),
        "following" => Users(client.user_following_unified(id, Public)),
        "private-following" if id == viewer => Users(client.user_following_unified(id, Private)),
        "private-following" => return Err("仅本人可浏览私密关注".into()),
        "followers" => Users(client.user_follower(id)),
        "friends" => Users(client.user_mypixiv(id)),
        "related-users" => Users(client.user_related(id)),
        "related-art" => Works(client.work_related_unified(Illustration, id)),
        "related-novels" => Works(client.work_related_unified(Novel, id)),
        "manga-series" => Works(client.work_series_unified(Illustration, id)),
        "novel-series" => Works(client.work_series_unified(Novel, id)),
        _ => return Err("未知列表".into()),
    })
}

/// Opens account-scoped artist, work and series lists.
#[module]
pub struct PixivCollections;

#[cfg(test)]
#[test]
fn only_owners_can_open_private_following_and_sources_preserve_their_item_type() {
    let client = MakoClient::new(Default::default()).unwrap();
    assert!(feed(&client, 1, 2, "private-following").is_err());
    assert!(feed(&client, 1, 0, "followers").is_err());
    assert!(feed(&client, 1, 2, "missing").is_err());
    for source in [
        "recommended",
        "private-following",
        "following",
        "friends",
        "followers",
        "related-users",
    ] {
        assert!(
            matches!(feed(&client, 2, 2, source), Ok(Results::Users(_))),
            "{source}"
        );
    }
    for source in [
        "illustrations",
        "manga",
        "novels",
        "bookmarked-art",
        "bookmarked-novels",
        "related-art",
        "related-novels",
        "manga-series",
        "novel-series",
    ] {
        assert!(
            matches!(feed(&client, 2, 2, source), Ok(Results::Works(_))),
            "{source}"
        );
    }
}

#[module]
impl PixivCollections {
    /// Returns a cursor consumed by the same paged results view as discovery.
    pub async fn open(uid: String, source: String, id: String) -> Result<u32, String> {
        let request = AccountRequest::start(&uid).await?;
        let id = id.parse::<i64>().map_err(|_| "无效的条目 ID")?;
        register(feed(&request.client, request.uid, id, &source)?)
    }
}
