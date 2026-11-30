use super::{Kind, Layout};
use crate::{
    accounts::profile::AccountRequest,
    discovery::{Results, SingleItem, register},
};
use pixeval_mako::{
    PrivacyRestrict, QueryDate, RankMode, SimpleWorkKind, SpotlightCategory, WorkEntry, WorkKind,
};
use std::sync::Mutex;

fn required(id: i64) -> Result<i64, String> {
    if id > 0 {
        Ok(id)
    } else {
        Err("请先在卡片设置中填写 ID".into())
    }
}

pub(super) async fn open(uid: String, card: Layout) -> Result<u32, String> {
    let auth = AccountRequest::start(&uid).await?;
    let client = &auth.client;
    let user = if card.user_id == 0 {
        auth.uid
    } else {
        card.user_id
    };
    let work =
        [WorkKind::Illustration, WorkKind::Manga, WorkKind::Novel][card.raw_work_type as usize];
    let simple = if card.raw_simple_work_type == 1 {
        SimpleWorkKind::Novel
    } else {
        SimpleWorkKind::Illustration
    };
    let privacy = if card.raw_privacy_policy == 1 {
        PrivacyRestrict::Private
    } else {
        PrivacyRestrict::Public
    };
    let word = || {
        card.search_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or("请先填写卡片的搜索词")
    };
    let restrict = || {
        if user != auth.uid && privacy == PrivacyRestrict::Private {
            Err("只有本人可以浏览私密列表")
        } else {
            Ok(())
        }
    };
    let single = |item| Results::Single(Mutex::new(Some(item)));
    let result = match card.source_kind {
        Kind::WorkRecommended => Results::Works(client.work_recommended_unified(work)),
        Kind::WorkNew => Results::Works(client.work_new_unified(work)),
        Kind::WorkBookmarks => {
            restrict()?;
            Results::Works(client.work_bookmarks_unified(simple, user, privacy, card.tag))
        }
        Kind::WorkFollowing => Results::Works(client.work_following_unified(simple, privacy)),
        Kind::WorkMyPixiv => Results::Works(client.work_mypixiv_unified(simple)),
        Kind::WorkRelated => {
            Results::Works(client.work_related_unified(simple, required(card.entry_id)?))
        }
        Kind::SingleSeries => {
            Results::Works(client.work_series_unified(simple, required(card.series_id)?))
        }
        Kind::WorkPosts => Results::Works(client.work_posted_unified(work, user)),
        Kind::WorkSearch => Results::Works(client.work_search(simple, word()?)),
        Kind::UserSearch => Results::Users(client.user_search(word()?)),
        Kind::UserRecommended => Results::Users(client.user_recommended()),
        Kind::UserFollowing => {
            restrict()?;
            Results::Users(client.user_following_unified(user, privacy))
        }
        Kind::UserFollower => Results::Users(client.user_follower(auth.uid)),
        Kind::UserMyPixiv => Results::Users(client.user_mypixiv(user)),
        Kind::Spotlight => Results::Spotlight(client.spotlight(SpotlightCategory::All)),
        Kind::WorkRanking => {
            let mode = RankMode::supported_for(simple)
                .into_iter()
                .find(|m| *m as u32 == card.raw_rank_option)
                .ok_or("此类型不支持所选榜单")?;
            let date = if card.use_specified_ranking_date {
                let iso = card
                    .raw_ranking_date
                    .as_deref()
                    .and_then(|s| s.get(..10))
                    .ok_or("榜单日期无效")?;
                if iso > client.ranking_max_date().as_str() {
                    return Err("榜单日期晚于最新可用日期".into());
                }
                Some(QueryDate::parse_iso(iso).ok_or("榜单日期无效")?)
            } else {
                Some(client.ranking_max_query_date())
            };
            Results::Works(
                client
                    .work_ranking_unified(simple, mode, date)
                    .map_err(|e| e.to_string())?,
            )
        }
        Kind::SingleImage => {
            let id = required(card.entry_id)?;
            let illustration = auth.complete(client.get_illustration(id)).await?;
            if illustration.id != id {
                return Err("返回的插画 ID 不匹配".into());
            }
            single(SingleItem::Work(WorkEntry::Illust { illustration }))
        }
        Kind::SingleNovel => {
            let id = required(card.entry_id)?;
            let novel = auth.complete(client.get_novel(id)).await?;
            if novel.id != id {
                return Err("返回的小说 ID 不匹配".into());
            }
            single(SingleItem::Work(WorkEntry::NovelWork { novel }))
        }
        Kind::SingleUser => {
            let id = required(card.user_id)?;
            let user = auth.complete(client.get_user_detail(id)).await?.user;
            if user.id != id {
                return Err("返回的作者 ID 不匹配".into());
            }
            single(SingleItem::User(user))
        }
    };
    register(result)
}
