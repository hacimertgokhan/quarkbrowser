//! Geographic identity: timezone, locale, coordinates, country.
//!
//! The most overlooked yet most decisive piece of anti-detect: **the timezone
//! and language must match the geography of the exit IP.** A browser that leaves
//! through a proxy in Germany but announces the `Europe/Istanbul` timezone is a
//! bot signal no canvas trick can rescue.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Geo {
    /// IANA timezone, e.g. "Europe/Istanbul".
    pub timezone: String,
    /// BCP-47 locale, e.g. "tr-TR".
    pub locale: String,
    /// `Accept-Language` / `navigator.languages` ordering.
    pub languages: Vec<String>,
    pub latitude: f64,
    pub longitude: f64,
    /// Geolocation accuracy (metres).
    pub accuracy: f64,
    /// ISO-3166 alpha-2 country code, e.g. "TR".
    pub country: String,
}

impl Geo {
    /// Türkiye (Istanbul) — a reasonable default.
    pub fn istanbul() -> Self {
        Self {
            timezone: "Europe/Istanbul".into(),
            locale: "tr-TR".into(),
            languages: vec!["tr-TR".into(), "tr".into(), "en-US".into(), "en".into()],
            latitude: 41.0082,
            longitude: 28.9784,
            accuracy: 50.0,
            country: "TR".into(),
        }
    }

    /// United States (New York).
    pub fn new_york() -> Self {
        Self {
            timezone: "America/New_York".into(),
            locale: "en-US".into(),
            languages: vec!["en-US".into(), "en".into()],
            latitude: 40.7128,
            longitude: -74.0060,
            accuracy: 50.0,
            country: "US".into(),
        }
    }

    /// Germany (Frankfurt) — a common server/proxy exit.
    pub fn frankfurt() -> Self {
        Self {
            timezone: "Europe/Berlin".into(),
            locale: "de-DE".into(),
            languages: vec!["de-DE".into(), "de".into(), "en-US".into(), "en".into()],
            latitude: 50.1109,
            longitude: 8.6821,
            accuracy: 50.0,
            country: "DE".into(),
        }
    }

    /// United Kingdom (London).
    pub fn london() -> Self {
        Self {
            timezone: "Europe/London".into(),
            locale: "en-GB".into(),
            languages: vec!["en-GB".into(), "en".into()],
            latitude: 51.5074,
            longitude: -0.1278,
            accuracy: 50.0,
            country: "GB".into(),
        }
    }

    /// Look up a known geography by country code (`None` if unknown).
    pub fn by_country(code: &str) -> Option<Self> {
        match code.to_ascii_uppercase().as_str() {
            "TR" => Some(Self::istanbul()),
            "US" => Some(Self::new_york()),
            "DE" => Some(Self::frankfurt()),
            "GB" | "UK" => Some(Self::london()),
            _ => None,
        }
    }

    /// Checks (shallowly) whether this timezone belongs to this country.
    /// Works offline; covers the known mappings.
    pub fn timezone_matches_country(&self) -> bool {
        let tz = self.timezone.as_str();
        match self.country.to_ascii_uppercase().as_str() {
            "TR" => tz == "Europe/Istanbul",
            "US" => tz.starts_with("America/") || tz == "Pacific/Honolulu",
            "DE" => tz == "Europe/Berlin" || tz == "Europe/Busingen",
            "GB" => tz == "Europe/London",
            // For unknown countries we do not enforce the rule (avoid false positives).
            _ => true,
        }
    }

    /// Whether the primary language shares the locale's root.
    pub fn locale_matches_languages(&self) -> bool {
        match self.languages.first() {
            Some(first) => first.eq_ignore_ascii_case(&self.locale),
            None => false,
        }
    }
}
