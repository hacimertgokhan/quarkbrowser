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

    fn parse(s: &str) -> Option<ProxyScheme> {
        match s.to_ascii_lowercase().as_str() {
            "http" => Some(ProxyScheme::Http),
            "https" => Some(ProxyScheme::Https),
            // socks5 and socks5h both route DNS through the proxy in Chromium.
            "socks5" | "socks5h" | "socks" => Some(ProxyScheme::Socks5),
            _ => None,
        }
    }

    fn default_port(&self) -> u16 {
        match self {
            ProxyScheme::Http => 8080,
            ProxyScheme::Https => 8443,
            ProxyScheme::Socks5 => 1080,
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
    /// Parse a proxy URL into a [`Proxy`]. Accepts the forms people actually
    /// paste from a provider:
    ///
    /// - `http://host:port`, `https://host:8443`, `socks5://host:1080`
    /// - `user:pass@host:port` (scheme defaults to `http`)
    /// - `host:port` (scheme `http`), `host` (scheme's default port)
    /// - IPv6 literals bracketed (`socks5://[2001:db8::1]:1080`) or bare
    ///   (`2001:db8::1` with no port → default port)
    ///
    /// Credentials are stored on the profile, never placed on the Chromium flag.
    pub fn parse(input: &str) -> Result<Proxy, ProxyParseError> {
        let raw = input.trim();
        if raw.is_empty() {
            return Err(ProxyParseError::Empty);
        }
        // Split optional scheme.
        let (scheme, rest) = match raw.split_once("://") {
            Some((s, r)) => (
                ProxyScheme::parse(s).ok_or_else(|| ProxyParseError::Scheme(s.to_string()))?,
                r,
            ),
            None => (ProxyScheme::Http, raw),
        };
        // Split optional credentials (last '@' so a password may contain '@'? no —
        // split on the first '@' from the right that precedes the host).
        let (creds, hostport) = match rest.rsplit_once('@') {
            Some((c, hp)) => (Some(c), hp),
            None => (None, rest),
        };
        let (username, password) = match creds {
            Some(c) => match c.split_once(':') {
                Some((u, p)) => (
                    Some(decode(u)),
                    if p.is_empty() { None } else { Some(decode(p)) },
                ),
                None if !c.is_empty() => (Some(decode(c)), None),
                None => (None, None),
            },
            None => (None, None),
        };

        let (host, port) = split_host_port(hostport, scheme.default_port())?;
        if host.is_empty() {
            return Err(ProxyParseError::Host);
        }
        Ok(Proxy {
            scheme,
            host,
            port,
            username,
            password,
            expected_geo: None,
        })
    }

    /// Set the geography this proxy exits from (enables the timezone/IP rule).
    pub fn with_expected_geo(mut self, geo: Geo) -> Self {
        self.expected_geo = Some(geo);
        self
    }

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

/// Why a proxy URL could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProxyParseError {
    #[error("empty proxy string")]
    Empty,
    #[error("unknown proxy scheme: {0} (use http/https/socks5)")]
    Scheme(String),
    #[error("missing proxy host")]
    Host,
    #[error("invalid proxy port: {0}")]
    Port(String),
}

/// Split a `host:port` (or bracketed `[v6]:port`, or bare host/IPv6) into its
/// parts, falling back to `default_port` when no port is given.
fn split_host_port(s: &str, default_port: u16) -> Result<(String, u16), ProxyParseError> {
    let s = s.trim();
    // Bracketed IPv6: [::1]:1080 or [::1]
    if let Some(close) = s.strip_prefix('[').and_then(|r| r.split_once(']')) {
        let (host, tail) = close;
        let port = match tail.strip_prefix(':') {
            Some(p) if !p.is_empty() => parse_port(p)?,
            _ => default_port,
        };
        return Ok((host.to_string(), port));
    }
    // A bare IPv6 literal (multiple colons, no brackets) → no port.
    if s.matches(':').count() >= 2 && s.parse::<std::net::Ipv6Addr>().is_ok() {
        return Ok((s.to_string(), default_port));
    }
    // host:port or bare host.
    match s.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() => Ok((host.to_string(), parse_port(port)?)),
        _ => Ok((s.to_string(), default_port)),
    }
}

fn parse_port(p: &str) -> Result<u16, ProxyParseError> {
    p.trim()
        .parse::<u16>()
        .map_err(|_| ProxyParseError::Port(p.to_string()))
}

/// Minimal percent-decoding for credentials (e.g. `%40` → `@`, `%3A` → `:`).
fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b as char);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_url() {
        let p = Proxy::parse("socks5://user:pass@1.2.3.4:1080").unwrap();
        assert_eq!(p.scheme, ProxyScheme::Socks5);
        assert_eq!(p.host, "1.2.3.4");
        assert_eq!(p.port, 1080);
        assert_eq!(p.username.as_deref(), Some("user"));
        assert_eq!(p.password.as_deref(), Some("pass"));
        assert!(p.requires_auth());
    }

    #[test]
    fn defaults_scheme_and_port() {
        let p = Proxy::parse("proxy.example.com").unwrap();
        assert_eq!(p.scheme, ProxyScheme::Http);
        assert_eq!(p.host, "proxy.example.com");
        assert_eq!(p.port, 8080);
        assert!(!p.requires_auth());
    }

    #[test]
    fn host_port_without_scheme() {
        let p = Proxy::parse("10.0.0.1:3128").unwrap();
        assert_eq!(p.scheme, ProxyScheme::Http);
        assert_eq!(p.host, "10.0.0.1");
        assert_eq!(p.port, 3128);
    }

    #[test]
    fn creds_without_scheme() {
        let p = Proxy::parse("bob:s3cr3t@gw:8888").unwrap();
        assert_eq!(p.username.as_deref(), Some("bob"));
        assert_eq!(p.password.as_deref(), Some("s3cr3t"));
        assert_eq!((p.host.as_str(), p.port), ("gw", 8888));
    }

    #[test]
    fn bracketed_ipv6_with_port() {
        let p = Proxy::parse("socks5://[2001:db8::1]:1080").unwrap();
        assert_eq!(p.host, "2001:db8::1");
        assert_eq!(p.port, 1080);
        assert!(p.is_ipv6());
        // Round-trips to a bracketed server arg.
        assert_eq!(p.server_arg(), "socks5://[2001:db8::1]:1080");
    }

    #[test]
    fn bare_ipv6_defaults_port() {
        let p = Proxy::parse("socks5://2001:db8::1").unwrap();
        assert_eq!(p.host, "2001:db8::1");
        assert_eq!(p.port, 1080);
    }

    #[test]
    fn percent_decoded_credentials() {
        // A password containing '@' and ':' provided percent-encoded.
        let p = Proxy::parse("http://u%40d:p%3As@host:80").unwrap();
        assert_eq!(p.username.as_deref(), Some("u@d"));
        assert_eq!(p.password.as_deref(), Some("p:s"));
    }

    #[test]
    fn rejects_bad_scheme_and_port() {
        assert!(matches!(
            Proxy::parse("ftp://h:1").unwrap_err(),
            ProxyParseError::Scheme(_)
        ));
        assert!(matches!(
            Proxy::parse("http://h:notaport").unwrap_err(),
            ProxyParseError::Port(_)
        ));
        assert!(matches!(Proxy::parse("   ").unwrap_err(), ProxyParseError::Empty));
    }
}
