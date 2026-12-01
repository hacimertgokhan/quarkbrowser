//! Proxy / VPN exit definition and its expected geography.

use serde::{Deserialize, Serialize};

use crate::geo::Geo;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProxyScheme {
    Http,
    Https,
    Socks5,
}

impl ProxyScheme {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProxyScheme::Http => "http",
            ProxyScheme::Https => "https",
            ProxyScheme::Socks5 => "socks5",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proxy {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// The geography this proxy exits from. When set, [`crate::consistency`]
    /// *requires* the profile's timezone/locale to match it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_geo: Option<Geo>,
}

impl Proxy {
    /// The Chromium `--proxy-server=` value, e.g. `socks5://1.2.3.4:1080` or
    /// `http://[2001:db8::1]:8080`. Credentials are never placed on the flag;
    /// they are supplied over CDP via `Fetch.authRequired`.
    pub fn server_arg(&self) -> String {
        format!(
            "{}://{}:{}",
            self.scheme.as_str(),
            bracket_host(&self.host),
            self.port
        )
    }

    pub fn requires_auth(&self) -> bool {
        self.username.is_some() || self.password.is_some()
    }

    /// Whether the proxy host is an IPv6 literal.
    pub fn is_ipv6(&self) -> bool {
        self.host.parse::<std::net::Ipv6Addr>().is_ok()
            || (self.host.contains(':') && !self.host.contains('.'))
    }
}

/// Wrap an IPv6 literal in `[...]` for URL use; leave hostnames/IPv4 untouched.
fn bracket_host(host: &str) -> String {
    if host.starts_with('[') {
        host.to_string()
    } else if host.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}
