#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
#[boltffi::data]
pub enum ParsedPixivLink {
    Artwork { id: i64 },
    Novel { id: i64 },
    User { id: i64 },
    Unknown { raw_url: String },
}

/// Typed destinations accepted by the mobile navigation stack. Keep these
/// independent of the desktop FFI enum so older frontends retain their ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobileDestination {
    Artwork(i64),
    Novel(i64),
    User(i64),
    MangaSeries(i64),
    NovelSeries(i64),
}

pub fn mobile_destination(input: &str) -> Option<MobileDestination> {
    use MobileDestination::*;
    let uri = url::Url::parse(input.trim()).ok()?;
    if !uri.username().is_empty() || uri.password().is_some() || uri.port().is_some() {
        return None;
    }
    let host = uri.host_str()?;
    let segments: Vec<_> = uri.path_segments()?.collect();
    let mut path = segments.as_slice();
    if path.last() == Some(&"") {
        path = &path[..path.len() - 1];
    }
    let id = |raw: &str| -> Option<i64> {
        if !raw.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        raw.parse().ok().filter(|id| *id > 0)
    };
    match (uri.scheme(), host) {
        ("pixeval", "series") => match path {
            ["novel", n] => Some(NovelSeries(id(n)?)),
            ["illust", n] => Some(MangaSeries(id(n)?)),
            _ => None,
        },
        ("pixeval", "illust") | ("pixiv", "illusts") => match path {
            [n] => Some(Artwork(id(n)?)),
            _ => None,
        },
        ("pixeval", "user") | ("pixiv", "users") => match path {
            [n] => Some(User(id(n)?)),
            _ => None,
        },
        ("pixeval", "novel") | ("pixiv", "novels") => match path {
            [n] => Some(Novel(id(n)?)),
            _ => None,
        },
        ("https" | "http", "www.pixiv.net" | "pixiv.net") => {
            if matches!(path.first(), Some(&"en" | &"ja" | &"zh" | &"zh-tw" | &"ko")) {
                path = &path[1..];
            }
            match path {
                ["novel", "series", n] => Some(NovelSeries(id(n)?)),
                ["user", author, "series", n] => {
                    id(author)?;
                    Some(MangaSeries(id(n)?))
                }
                ["artworks", n] => Some(Artwork(id(n)?)),
                ["users", n] => Some(User(id(n)?)),
                ["novel", "show.php"] => {
                    let mut values = uri.query_pairs().filter(|(k, _)| k == "id");
                    let work = id(&values.next()?.1)?;
                    values.next().is_none().then_some(Novel(work))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// A system share can include the Pixiv title and tags around the link.
pub fn shared_text_destination(input: &str) -> Option<MobileDestination> {
    if input.len() > 32 * 1024 {
        return None;
    }
    input.split_whitespace().find_map(|part| {
        let candidate = part.trim_matches(|ch| {
            matches!(
                ch,
                '<' | '>' | '(' | ')' | '[' | ']' | '"' | '「' | '」' | '。' | ',' | '，'
            )
        });
        mobile_destination(candidate)
    })
}

#[cfg(test)]
mod mobile_destinations {
    use super::{MobileDestination::*, mobile_destination as parse};

    #[test]
    fn links_from_desktop_and_pixiv_select_the_same_typed_destination() {
        for (link, expected) in [
            ("https://www.pixiv.net/en/artworks/91", Artwork(91)),
            ("pixiv://novels/91", Novel(91)),
            ("pixeval://novel/91", Novel(91)),
            ("https://pixiv.net/novel/show.php?mode=1&id=91", Novel(91)),
            ("pixeval://user/91", User(91)),
            ("https://pixiv.net/users/91/", User(91)),
            ("https://www.pixiv.net/user/35/series/81", MangaSeries(81)),
            ("pixeval://series/illust/81", MangaSeries(81)),
            ("https://www.pixiv.net/novel/series/81", NovelSeries(81)),
            ("pixeval://series/novel/81", NovelSeries(81)),
        ] {
            assert_eq!(parse(link), Some(expected), "{link}");
        }
        for link in [
            "https://example.org/artworks/91",
            "pixiv://users/0",
            "pixiv://account/login?code=a",
            "pixeval://novel/1/2",
            "https://www.pixiv.net/novel/show.php?id=1&id=2",
            "https://example.org@www.pixiv.net/artworks/5",
            "pixiv://users/9999999999999999999999",
        ] {
            assert_eq!(parse(link), None, "{link}");
        }
    }
}

pub fn parse_pixiv_url(url: String) -> ParsedPixivLink {
    fn positive_id(text: &str) -> Option<i64> {
        text.parse::<i64>().ok().filter(|id| *id > 0)
    }
    if let Ok(uri) = url::Url::parse(url.trim()) {
        let parts: Vec<_> = uri
            .path_segments()
            .into_iter()
            .flatten()
            .filter(|p| !p.is_empty())
            .collect();
        if uri.scheme() == "pixiv" {
            if let Some(id) = parts.first().and_then(|v| positive_id(v)) {
                match uri.host_str() {
                    Some("illusts") => return ParsedPixivLink::Artwork { id },
                    Some("novels") => return ParsedPixivLink::Novel { id },
                    Some("users") => return ParsedPixivLink::User { id },
                    _ => {}
                }
            }
        } else if matches!(uri.scheme(), "https" | "http")
            && matches!(uri.host_str(), Some("pixiv.net" | "www.pixiv.net"))
        {
            for pair in parts.windows(2) {
                if let Some(id) = positive_id(pair[1]) {
                    match pair[0] {
                        "artworks" => return ParsedPixivLink::Artwork { id },
                        "users" => return ParsedPixivLink::User { id },
                        _ => {}
                    }
                }
            }
            if parts.windows(2).any(|p| p == ["novel", "show.php"]) {
                if let Some(id) = uri
                    .query_pairs()
                    .find(|(key, _)| key == "id")
                    .and_then(|(_, v)| positive_id(&v))
                {
                    return ParsedPixivLink::Novel { id };
                }
            }
        }
    }
    ParsedPixivLink::Unknown { raw_url: url }
}

pub mod ffi {

    #[uniffi::export(async_runtime = "tokio")]
    #[boltffi::export]
    pub async fn parse_pixiv_url(url: String) -> crate::app::api::deeplink::ParsedPixivLink {
        async_compat::Compat::new(async move {
            tokio::task::spawn_blocking(move || super::parse_pixiv_url(url))
                .await
                .expect("native application worker panicked")
        })
        .await
    }
}
