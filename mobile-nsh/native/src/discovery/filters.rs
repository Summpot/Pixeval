use nsh_core::prelude::*;
use pixeval_filters::{
    engine::FilterSession,
    eval::{ArtworkMetadata, ArtworkTag, matches_artwork},
};
use pixeval_mako::{IllustContentType, WorkEntry};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Analysis {
    pub error: String,
    pub suggestions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct Applied {
    pub expression: String,
    pub blocked_tags: Vec<String>,
    pub hidden: Vec<String>,
}

pub(super) struct Index {
    engine: Arc<FilterSession>,
    items: BTreeMap<String, (i64, ArtworkMetadata)>,
    pub(super) owners: BTreeMap<String, i64>,
    candidates_dirty: bool,
}

impl Default for Index {
    fn default() -> Self {
        Self {
            engine: FilterSession::new(),
            items: BTreeMap::new(),
            owners: BTreeMap::new(),
            candidates_dirty: false,
        }
    }
}

fn metadata(entry: &WorkEntry) -> (&'static str, i64, ArtworkMetadata) {
    let (kind, id, title, user, tags, date, bookmarks, restrict, ai, width, height, ty) =
        match entry {
            WorkEntry::Illust { illustration: i } => {
                let ty = match i.illust_type {
                    IllustContentType::Illustration => 0,
                    IllustContentType::Manga => 1,
                    IllustContentType::Ugoira => 2,
                };
                (
                    "artwork",
                    i.id,
                    &i.title,
                    &i.user,
                    &i.tags,
                    &i.create_date,
                    i.total_bookmarks,
                    i.x_restrict,
                    i.illust_ai_type,
                    i.width,
                    i.height,
                    ty,
                )
            }
            WorkEntry::NovelWork { novel: n } => (
                "novel",
                n.id,
                &n.title,
                &n.user,
                &n.tags,
                &n.create_date,
                n.total_bookmarks,
                n.x_restrict,
                n.novel_ai_type,
                0,
                0,
                0,
            ),
        };
    (
        kind,
        user.id,
        ArtworkMetadata {
            id: id.to_string(),
            title: title.clone(),
            author_name: user.name.clone(),
            author_account: user.account.clone(),
            tags: tags
                .iter()
                .map(|tag| ArtworkTag::new(&tag.name, tag.translated_name.clone()))
                .collect(),
            total_bookmarks: bookmarks,
            create_date_timestamp: chrono::DateTime::parse_from_rfc3339(date)
                .map_or(0, |d| d.timestamp()),
            width,
            height,
            x_restrict: restrict.as_i32(),
            ai_type: i32::from(ai == 2),
            illustration_type: ty,
        },
    )
}

impl Index {
    pub(super) fn extend(&mut self, page: &[WorkEntry]) {
        for entry in page {
            let (kind, author, item) = metadata(entry);
            self.items
                .insert(format!("{kind}:{}", item.id), (author, item));
        }
        self.candidates_dirty |= !page.is_empty();
    }

    pub(super) fn inspect(&mut self, text: &str) -> Analysis {
        if self.candidates_dirty {
            self.engine
                .set_session_artworks(self.items.values().map(|(_, item)| item.clone()).collect());
            self.candidates_dirty = false;
        }
        let found = self.engine.analyze(text.into(), -1);
        let error = found.diagnostics.first().map_or_else(String::new, |d| {
            format!(
                "表达式第 {} 个字符有误：{:?} {}",
                d.span.start + 1,
                d.kind,
                d.arguments.join(" ")
            )
        });
        Analysis {
            error,
            suggestions: found
                .completions
                .into_iter()
                .take(12)
                .map(|c| c.completed_text)
                .collect(),
        }
    }

    pub(super) fn validate(&self, text: &str) -> Result<(), String> {
        if text.trim().is_empty() || self.engine.analyze(text.into(), -1).is_success {
            Ok(())
        } else {
            Err("筛选表达式有误，已保留原设置".into())
        }
    }

    pub(super) fn for_profile(
        &self,
        session: &pixeval_native::app::mobile::MobileRuntime,
    ) -> Result<Applied, String> {
        let prefs = session.preferences();
        let authors = session
            .storage()
            .get_all_blocked_users()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|u| u.id)
            .collect();
        self.apply(prefs.work_filter_expression, prefs.blocked_tags, &authors)
    }

    pub(super) fn apply(
        &self,
        expression: String,
        blocked_tags: Vec<String>,
        blocked: &HashSet<i64>,
    ) -> Result<Applied, String> {
        let query = if expression.trim().is_empty() {
            None
        } else {
            let parsed = self.engine.analyze(expression.clone(), -1);
            if !parsed.is_success {
                return Err("已保存的筛选表达式无效".into());
            }
            Some(parsed.query_handle.ok_or("缺少筛选表达式")?)
        };
        let tags: HashSet<_> = blocked_tags.iter().map(String::as_str).collect();
        let hidden = self
            .items
            .iter()
            .filter(|(_, (author, item))| {
                blocked.contains(author)
                    || item.tags.iter().any(|t| {
                        tags.contains(t.name.as_str())
                            || t.translated_name
                                .as_deref()
                                .is_some_and(|name| tags.contains(name))
                    })
                    || query.as_ref().is_some_and(|q| !matches_artwork(q, item))
            })
            .map(|(key, _)| key.clone())
            .chain(
                self.owners
                    .iter()
                    .filter(|(_, uid)| blocked.contains(uid))
                    .map(|(key, _)| key.clone()),
            )
            .collect();
        Ok(Applied {
            expression,
            blocked_tags,
            hidden,
        })
    }
}

#[test]
fn filters_distinguish_work_types_translation_ai_and_author_across_pages() {
    use pixeval_mako::{Illustration, Novel, Tag, User};
    let tags = vec![Tag {
        name: "海边".into(),
        translated_name: Some("sea".into()),
    }];
    let mut index = Index::default();
    index.extend(&[WorkEntry::Illust {
        illustration: Illustration {
            id: 42,
            tags: tags.clone(),
            user: User {
                id: 9,
                ..Default::default()
            },
            illust_ai_type: 2,
            ..Default::default()
        },
    }]);
    index.extend(&[WorkEntry::NovelWork {
        novel: Novel {
            id: 42,
            tags,
            user: User {
                id: 8,
                ..Default::default()
            },
            ..Default::default()
        },
    }]);
    assert_eq!(
        index
            .apply("#sea -ai".into(), vec![], &HashSet::new())
            .unwrap()
            .hidden,
        ["artwork:42"]
    );
    assert_eq!(
        index
            .apply("".into(), vec![], &[8].into_iter().collect())
            .unwrap()
            .hidden,
        ["novel:42"]
    );
    assert_eq!(
        index
            .apply("".into(), vec!["sea".into()], &HashSet::new())
            .unwrap()
            .hidden
            .len(),
        2
    );
    assert!(index.validate("(").is_err());
    assert!(index.inspect("#海").suggestions.contains(&"#海边".into()));

    use crate::blocked_users::block_from_detail;
    use pixeval_native::app::mobile::{MobileDirectories, MobileRuntime};
    let _single_runtime = crate::RUNTIME_TEST.lock().unwrap();
    let root = tempfile::tempdir().unwrap();
    let open = |name: &str| {
        let profile = root.path().join(name);
        MobileRuntime::open(MobileDirectories {
            data: profile.join("data").display().to_string(),
            cache: profile.join("cache").display().to_string(),
            downloads: profile.join("downloads").display().to_string(),
        })
        .unwrap()
    };
    let session = open("first");
    session
        .edit_preferences(|prefs| {
            prefs.work_filter_expression = "#sea".into();
            prefs.blocked_tags.push("existing".into());
        })
        .unwrap();
    for _ in 0..2 {
        block_from_detail(&session, true, "9").unwrap();
    }
    assert_eq!(index.for_profile(&session).unwrap().hidden, ["artwork:42"]);
    for _ in 0..2 {
        block_from_detail(&session, false, "海边").unwrap();
    }
    assert!(block_from_detail(&session, false, " ").is_err());
    assert!(block_from_detail(&session, true, "-1").is_err());
    drop(session);
    let applied = index.for_profile(&open("first")).unwrap();
    assert_eq!(applied.expression, "#sea");
    assert_eq!(applied.blocked_tags, ["existing", "海边"]);
    assert_eq!(applied.hidden.len(), 2);
    assert!(
        index
            .for_profile(&open("second"))
            .unwrap()
            .hidden
            .is_empty()
    );
}
