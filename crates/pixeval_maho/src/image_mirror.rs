use http::{Uri, uri::Authority};

/// Replacement HTTPS authority for Pixiv image requests.
#[derive(Clone, Debug)]
pub struct ImageMirror(Authority);

impl ImageMirror {
    pub fn parse(setting: Option<&str>) -> Result<Option<Self>, String> {
        let Some(host) = setting.map(str::trim).filter(|host| !host.is_empty()) else {
            return Ok(None);
        };
        if host.contains(['/', '\\', '@', '#', '?']) || host.chars().any(char::is_whitespace) {
            return Err("图片镜像须为主机名，可带端口".into());
        }
        let url =
            url::Url::parse(&format!("https://{host}/")).map_err(|_| "图片镜像主机或端口无效")?;
        let authority = &url[url::Position::BeforeHost..url::Position::AfterPort];
        let authority = authority
            .parse::<Authority>()
            .map_err(|_| "图片镜像主机无效")?;
        Ok(Some(Self(authority)))
    }

    pub(crate) fn image_url(&self, original: &str) -> Option<String> {
        let uri = original.parse::<Uri>().ok()?;
        if uri.scheme_str() != Some("https")
            || !uri.host()?.eq_ignore_ascii_case("i.pximg.net")
            || uri.authority()?.as_str().contains('@')
            || !matches!(uri.port_u16(), None | Some(443))
        {
            return None;
        }
        let mut parts = uri.into_parts();
        parts.authority = Some(self.0.clone());
        Uri::from_parts(parts).ok().map(|url| url.to_string())
    }
}

#[test]
fn routes_only_pixiv_images_and_preserves_the_path_and_query() {
    let mirror = ImageMirror::parse(Some(" images.example:8443 "))
        .unwrap()
        .unwrap();
    assert_eq!(
        mirror
            .image_url("https://i.pximg.net/a%2Fb.jpg?v=3")
            .as_deref(),
        Some("https://images.example:8443/a%2Fb.jpg?v=3")
    );
    for source in [
        "https://app-api.pixiv.net/v1/works",
        "https://other.example/i.pximg.net/a",
        "https://i.pximg.net.example/a",
        "https://i.pximg.net:8080/a",
        "http://i.pximg.net/a",
    ] {
        assert!(mirror.image_url(source).is_none());
    }
    for host in [
        "https://images.example",
        "name@images.example",
        "images.example/path",
        "images.example:65536",
    ] {
        assert!(ImageMirror::parse(Some(host)).is_err());
    }
    assert!(ImageMirror::parse(Some(" ")).unwrap().is_none());
}
