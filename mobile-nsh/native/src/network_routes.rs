use crate::accounts::{edit_profile, epoch};
use nsh_core::prelude::*;
use pixeval_native::app::mobile::MobilePreferences;
use std::{collections::HashMap, net::IpAddr};

pub(crate) struct Resolver {
    pub host: &'static str,
    pub field: &'static str,
    github: bool,
}

pub(crate) const RESOLVERS: &[Resolver] = &[
    Resolver {
        host: "app-api.pixiv.net",
        field: "NetworkSettings.PixivDomainFronting.PixivAppApiNameResolver",
        github: false,
    },
    Resolver {
        host: "oauth.secure.pixiv.net",
        field: "NetworkSettings.PixivDomainFronting.PixivOAuthNameResolver",
        github: false,
    },
    Resolver {
        host: "www.pixiv.net",
        field: "NetworkSettings.PixivDomainFronting.PixivWebApiNameResolver",
        github: false,
    },
    Resolver {
        host: "accounts.pixiv.net",
        field: "NetworkSettings.PixivDomainFronting.PixivAccountNameResolver",
        github: false,
    },
    Resolver {
        host: "i.pximg.net",
        field: "NetworkSettings.PixivDomainFronting.PixivImageNameResolver",
        github: false,
    },
    Resolver {
        host: "s.pximg.net",
        field: "NetworkSettings.PixivDomainFronting.PixivImageNameResolver2",
        github: false,
    },
    Resolver {
        host: "github.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubNameResolver",
        github: true,
    },
    Resolver {
        host: "api.github.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubApiNameResolver",
        github: true,
    },
    Resolver {
        host: "avatars.githubusercontent.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubAvatarNameResolver",
        github: true,
    },
    Resolver {
        host: "*.githubusercontent.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubUserContentNameResolver",
        github: true,
    },
    Resolver {
        host: "github.githubassets.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubAssetsNameResolver",
        github: true,
    },
    Resolver {
        host: "codeload.github.com",
        field: "NetworkSettings.GitHubDomainFronting.GitHubCodeloadNameResolver",
        github: true,
    },
];

impl Resolver {
    pub fn addresses<'a>(&self, prefs: &'a MobilePreferences) -> &'a [String] {
        let map = if self.github {
            &prefs.github_host_ips
        } else {
            &prefs.host_ips
        };
        map.get(self.host).map(Vec::as_slice).unwrap_or_default()
    }

    pub fn set(&self, prefs: &mut MobilePreferences, addresses: Vec<String>) {
        let map = if self.github {
            &mut prefs.github_host_ips
        } else {
            &mut prefs.host_ips
        };
        if addresses.is_empty() {
            map.remove(self.host);
        } else {
            map.insert(self.host.to_owned(), addresses);
        }
    }
}

pub(crate) fn parse_addresses<'a>(
    values: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<String>, String> {
    let mut addresses = Vec::new();
    for value in values {
        let ip: IpAddr = value
            .parse()
            .map_err(|_| "请输入有效的 IPv4 或 IPv6 地址")?;
        let address = ip.to_string();
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    Ok(addresses)
}

#[derive(Clone, Debug, JsObject)]
pub struct ResolverInput {
    pub host: String,
    pub addresses: String,
}

#[derive(Clone, Debug, JsObject)]
pub struct Routes {
    pub profile: String,
    pub pixiv: bool,
    pub github: bool,
    pub hosts: Vec<ResolverInput>,
}

/// Per-profile host resolution choices for Pixiv requests and GitHub project releases.
#[module]
pub struct NetworkRoutes;

#[module]
impl NetworkRoutes {
    /// Reads both provider settings and the editable host overrides for this profile.
    pub async fn read() -> Result<Routes, String> {
        let owner = epoch();
        crate::runtime().await?;
        edit_profile(owner, move |session| {
            let p = session.preferences();
            Ok(Routes {
                profile: owner.to_string(),
                pixiv: p.domain_fronting_enabled,
                github: p.github_domain_fronting_enabled,
                hosts: RESOLVERS
                    .iter()
                    .map(|r| ResolverInput {
                        host: r.host.into(),
                        addresses: r.addresses(&p).join(", "),
                    })
                    .collect(),
            })
        })
        .await
    }

    /// Validates all address lists before applying them to the original profile.
    pub async fn save(value: Routes) -> Result<(), String> {
        let owner = value.profile.parse().map_err(|_| "资料无效")?;
        let mut updates = HashMap::new();
        for input in value.hosts {
            let resolver = RESOLVERS
                .iter()
                .find(|r| r.host == input.host)
                .ok_or("未知的网络主机")?;
            let addresses = parse_addresses(
                input
                    .addresses
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty()),
            )?;
            if updates.insert(resolver.host, addresses).is_some() {
                return Err("重复的主机设置".into());
            }
        }
        edit_profile(owner, move |session| {
            session.edit_preferences(move |p| {
                p.domain_fronting_enabled = value.pixiv;
                p.github_domain_fronting_enabled = value.github;
                for resolver in RESOLVERS {
                    if let Some(addresses) = updates.remove(resolver.host) {
                        resolver.set(p, addresses);
                    }
                }
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_ip_lists_and_keeps_providers_independent() {
        let mut prefs = MobilePreferences::default();
        let value = parse_addresses(["127.0.0.1", "::1", "0:0:0:0:0:0:0:1"]).unwrap();
        assert_eq!(value, ["127.0.0.1", "::1"]);
        assert!(parse_addresses(["https://example.invalid"]).is_err());
        let github = RESOLVERS
            .iter()
            .find(|r| r.host == "api.github.com")
            .unwrap();
        github.set(&mut prefs, value.clone());
        assert!(prefs.host_ips.is_empty());
        prefs.domain_fronting_enabled = false;
        let network = prefs.github_network();
        assert!(network.enable_domain_fronting);
        assert_eq!(network.custom_dns_mappings[github.host], value);
        prefs.proxy_url = Some("http://127.0.0.1:3128".into());
        assert!(!prefs.github_network().enable_domain_fronting);
        github.set(&mut prefs, vec![]);
        assert!(prefs.github_host_ips.is_empty());
    }
}
