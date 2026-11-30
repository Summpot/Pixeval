use crate::accounts::profile::AccountRequest;
use crate::discovery::{DiscoveryCard, card};
use crate::routes::LinkTarget;
use nsh_core::prelude::*;
use pixeval_native::app::mobile_activity as activity;

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ActivityPage {
    pub items: Vec<DiscoveryCard>,
    pub next: Option<String>,
}

fn identity(target: LinkTarget) -> Result<(bool, i64), String> {
    let novel = match target.kind.as_str() {
        "artwork" => false,
        "novel" => true,
        _ => return Err("此条目不是作品".into()),
    };
    let id = target
        .id
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or("无效的作品 ID")?;
    Ok((novel, id))
}

/// Reads the active profile's browse history and watch-later list from storage.
#[module]
pub struct WorkActivity;

#[module]
impl WorkActivity {
    /// Reads a stable cursor page even when a newer work is added.
    pub async fn page(later: bool, after: Option<String>) -> Result<ActivityPage, String> {
        let generation = crate::accounts::epoch();
        let session = crate::runtime().await?;
        let after = after
            .map(|id| {
                id.parse::<i64>()
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or("分页位置无效")
            })
            .transpose()?;
        let result = blocking(move || activity::page(&session, later, after))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|_| "无法读取本地作品列表")?;
        if generation != crate::accounts::epoch() {
            return Err("资料已切换，请重新打开此页".into());
        }
        Ok(ActivityPage {
            items: result.0.into_iter().map(card).collect(),
            next: result.1.map(|id| id.to_string()),
        })
    }

    /// Checks the local watch-later state for a verified account and work.
    pub async fn is_saved(uid: String, target: LinkTarget) -> Result<bool, String> {
        let request = AccountRequest::start(&uid).await?;
        let (novel, id) = identity(target)?;
        blocking(move || activity::saved(&request.session, novel, id))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|_| "无法读取稍后再看".into())
    }

    /// Adds or removes this work from the account's watch-later list.
    pub async fn set_saved(uid: String, target: LinkTarget, keep: bool) -> Result<(), String> {
        let request = AccountRequest::start(&uid).await?;
        let (novel, id) = identity(target)?;
        blocking(move || activity::set_saved(&request.session, novel, id, keep))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|_| "无法更新稍后再看，请重新打开作品后重试".into())
    }
}
