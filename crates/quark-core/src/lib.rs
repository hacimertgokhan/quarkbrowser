//! # quark-core
//!
//! The engine-agnostic core of Quark Browser. There is no networking and no
//! browser here — only the *model* and the *logic*:
//!
//! - [`fingerprint`] — the observable surface of a browser instance (navigator,
//!   screen, WebGL, hardware, canvas/audio noise policy).
//! - [`device`] — realistic device presets (desktop / mobile / tablet).
//! - [`geo`] — timezone, locale, coordinates and country; the geographic identity
//!   that must match the proxy exit IP.
//! - [`proxy`] — http/https/socks5 proxy definition and its expected geography.
//! - [`behavior`] — humanized timing / input model (consumed by the automation
//!   layer).
//! - [`network`] — bandwidth throttling, request rate limiting, WebRTC leak
//!   policy, resource blocking.
//! - [`profile`] — everything above plus launch hardening, as one unit that can
//!   be written to and read from disk.
//! - [`generate`] — seeded, reproducible and *internally consistent* profile
//!   generation.
//! - [`consistency`] — checks whether a profile contradicts itself (the essence
//!   of anti-detect: inconsistency == detection).
//! - [`session`] — a durable cookie jar that keeps logins (e.g. Google) alive
//!   across restarts, preserving every cookie attribute a site relies on.
//! - [`spoof`] — turns a fingerprint into the stealth JavaScript used for
//!   runtime injection (Tier 1).
//!
//! This whole layer is `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod behavior;
pub mod builder;
pub mod consistency;
pub mod device;
pub mod error;
pub mod fingerprint;
pub mod generate;
pub mod geo;
pub mod leak;
pub mod media;
pub mod motion;
pub mod network;
pub mod profile;
pub mod proxy;
pub mod session;
pub mod spoof;
pub mod touch;
pub mod trace;
pub mod typing;

pub use builder::ProfileBuilder;
pub use device::{DeviceKind, Os};
pub use error::{Error, Result};
pub use fingerprint::Fingerprint;
pub use geo::Geo;
pub use media::MediaPolicy;
pub use network::{IpVersion, WebRtcPolicy};
pub use profile::Profile;
pub use proxy::{Proxy, ProxyScheme};
pub use session::{Cookie, CookieJar, SameSite};
pub use trace::{PlaybackProbe, TrafficTrace};

/// Version stamped into generated fingerprints and stealth scripts.
pub const QUARK_CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
