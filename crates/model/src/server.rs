//! A device and its home server (plan "Sync, Server und Zusammenarbeit", "Koppeln in Test 2";
//! `docs/screens/pair.md`): checking an address, pairing with a code, the sync status, showing
//! a code for another device, and the list of paired devices with "Trennen".
//!
//! These are operations of the UI contract; the core runs them on the device and talks to the
//! home server itself, so the UI never opens a connection. The hub's side of the same
//! exchange is in [`crate::hub`].
//!
//! - **Address:** `http://` only for a loopback address, checked on the resolved IP; every
//!   other address needs TLS with the certificate's fingerprint from the pairing link (plan,
//!   "Loopback ohne TLS"). The core resolves a name once and keeps the address.
//! - **Pairing link:** `paigares://pair?s=<address>&c=<code>&fp=<fingerprint>`; `fp` only with
//!   TLS. A link only fills the form: nothing connects before the person presses the button.
//! - **Token:** the device token the server answers stays in the core (a file of its own in
//!   the data directory, for its owner alone); no operation answers it.

use serde::{Deserialize, Serialize};

use crate::id::DeviceId;

/// The scheme and path of a pairing link.
pub const PAIR_LINK_PREFIX: &str = "paigares://pair?";

/// Longest address or pairing link the core reads, in bytes.
pub const SERVER_ADDRESS_MAX: usize = 600;

/// Where the device stands with its home server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ServerState {
    /// Not paired: the notes are on this device only.
    None,
    /// Paired; the first connection of this run is being opened.
    Connecting,
    /// Paired and connected.
    Connected,
    /// Paired, no connection right now; the core tries again by itself.
    Offline,
    /// The home server removed this device. Its notes stay; pairing again connects it.
    Revoked,
    /// The home server needs a newer app; nothing syncs until the app is updated.
    Outdated,
}

/// The device's home server and the state of the connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerStatus {
    /// Where the device stands.
    pub state: ServerState,
    /// The home server's name; absent when not paired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its address with the scheme, as checked: `http://127.0.0.1:8795`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// This device, as the home server knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// When everything was last in sync, in ms since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced: Option<u64>,
}

impl ServerStatus {
    /// The status of a device that is not paired.
    pub fn none() -> ServerStatus {
        ServerStatus {
            state: ServerState::None,
            name: None,
            address: None,
            device: None,
            last_synced: None,
        }
    }
}

/// Query: the device's home server and the state of the connection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerStatusGet {}

/// Query: asks the home server at an address who it is (`GET /api/v1/hello`), before pairing.
/// Changes nothing. Errors: `error.pair_address` (not an address), `error.pair_https` (plain
/// HTTP to an address that is not loopback; no request was made), `error.pair_link` (plain
/// HTTP beside a fingerprint; no request was made), `error.pair_certificate` (TLS without a
/// fingerprint), `error.pair_fingerprint` (another certificate), `error.pair_unreachable`, `error.pair_version_app` and `error.pair_version_server`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerCheck {
    /// The address as typed, or a whole pairing link.
    pub address: String,
    /// The certificate's fingerprint (64 hex digits) from an earlier answer; a pairing link
    /// in `address` brings its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

/// Who answers at an address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerIdentity {
    /// The name the owner gave the home server.
    pub name: String,
    /// The address with its scheme, as the core will connect to it.
    pub address: String,
    /// Host and port, for "Verbinden mit Name (Host)".
    pub host: String,
    /// The code of a pairing link, written `XXXX-XXXX`; absent when `address` was no link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The pinned certificate's fingerprint in upper-case hex; only with TLS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Courses on this device, which pairing uploads.
    pub courses: u32,
}

/// Command: pairs this device with the home server at `address` using a code from a device
/// that is already connected (or from `paigares pair`), adopts the account and starts to sync.
/// Nothing changes on the device unless the home server accepted the code. Errors: those of
/// [`ServerCheck`], and the server's `error.pair_code_invalid` (with `tries_left` when few are
/// left), `error.pair_code_expired`, `error.pair_code_used`, `error.pair_code_malformed`,
/// `error.pair_rate_limited`; anything else is `error.pair_failed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerConnect {
    /// The address, as [`ServerIdentity::address`] answered it.
    pub address: String,
    /// The code as typed.
    pub code: String,
    /// The fingerprint [`ServerIdentity::fingerprint`] answered; only with TLS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

/// Command: connects now instead of waiting for the next try (the person asked).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerRetry {}

/// Command: asks the home server for a pairing code to show on this device ("Gerät koppeln").
/// Needs a connection; without one: `error.pair_show_offline`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerPairCode {}

/// A pairing code to show, with what the other device needs next to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PairCodeShown {
    /// The code in groups of four, as the home server wrote it.
    pub code: String,
    /// When it stops working, in ms since the Unix epoch.
    pub expires: u64,
    /// The home server's address, to type on the other device.
    pub address: String,
    /// The pairing link with address, code and, with TLS, the fingerprint.
    pub link: String,
}

/// Query: the devices paired with the home server, oldest first, without revoked ones.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerDevices {}

/// A paired device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PairedDevice {
    /// The device.
    pub id: DeviceId,
    /// Its name, as it gave it when it paired.
    pub name: String,
    /// `linux`, `windows`, `macos`, `android` or `web`.
    pub platform: String,
    /// When it paired, in ms since the Unix epoch.
    pub paired: u64,
    /// This is the device that asks.
    pub this: bool,
}

/// The paired devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PairedDevices {
    /// Oldest first.
    pub devices: Vec<PairedDevice>,
}

/// Command: removes a device from the home server ("Trennen"). Its token stops working and
/// its connections end; its notes stay on it. Devices that were paired with a code this device
/// showed go with it. Removing this device itself ends its own pairing. Answers the devices
/// that remain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ServerDeviceRevoke {
    /// The device.
    pub device: DeviceId,
}

/// The parts of a pairing link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairLink {
    /// The home server's address.
    pub address: String,
    /// The code, as written in the link.
    pub code: String,
    /// The certificate's fingerprint; only with TLS.
    pub fingerprint: Option<String>,
}

fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if unreserved(b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // Two hex digits and nothing else (`from_str_radix` alone would take a sign).
            let hex = text.get(i + 1..i + 3)?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

impl PairLink {
    /// Writes the link: `paigares://pair?s=…&c=…` and `&fp=…` with a fingerprint.
    pub fn encode(&self) -> String {
        let mut link = format!(
            "{PAIR_LINK_PREFIX}s={}&c={}",
            percent_encode(&self.address),
            percent_encode(&self.code)
        );
        if let Some(fp) = &self.fingerprint {
            link.push_str("&fp=");
            link.push_str(&percent_encode(fp));
        }
        link
    }

    /// Reads a link. `None` for anything else, for a link without address or code, for a
    /// code that cannot be one ([`crate::hub::parse_code`]) and for a link that names a part
    /// twice. Unknown parts are ignored, so later versions may add some.
    pub fn parse(text: &str) -> Option<PairLink> {
        let text = text.trim();
        if text.len() > SERVER_ADDRESS_MAX {
            return None;
        }
        let query = text
            .get(..PAIR_LINK_PREFIX.len())
            .filter(|p| p.eq_ignore_ascii_case(PAIR_LINK_PREFIX))
            .map(|_| &text[PAIR_LINK_PREFIX.len()..])?;
        let (mut address, mut code, mut fingerprint) = (None, None, None);
        for part in query.split('&') {
            let (key, value) = part.split_once('=')?;
            let slot = match key {
                "s" => &mut address,
                "c" => &mut code,
                "fp" => &mut fingerprint,
                _ => continue,
            };
            if slot.is_some() {
                return None;
            }
            *slot = Some(percent_decode(value)?);
        }
        let (address, code) = (address?, code?);
        if address.is_empty() || address.chars().any(char::is_control) {
            return None;
        }
        crate::hub::parse_code(&code)?;
        let fingerprint = fingerprint.filter(|f| !f.is_empty());
        if fingerprint
            .as_ref()
            .is_some_and(|f| !f.bytes().all(|b| b.is_ascii_hexdigit() || b == b':'))
        {
            return None;
        }
        Some(PairLink {
            address,
            code,
            fingerprint,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pairing_link_round_trips() {
        let plain = PairLink {
            address: "http://127.0.0.1:8795".into(),
            code: "K7QM-4XPA".into(),
            fingerprint: None,
        };
        let text = plain.encode();
        assert_eq!(
            text,
            "paigares://pair?s=http%3A%2F%2F127.0.0.1%3A8795&c=K7QM-4XPA"
        );
        assert_eq!(PairLink::parse(&text), Some(plain));
        let pinned = PairLink {
            address: "https://[fd00::1]:8443".into(),
            code: "K7QM-4XPA-K7QM-4XPA".into(),
            fingerprint: Some("AB".repeat(32)),
        };
        assert_eq!(PairLink::parse(&pinned.encode()), Some(pinned.clone()));
        // Pasted with spaces around it, and with a part a later version added.
        let later = format!("  {}&v=2 \n", pinned.encode());
        assert_eq!(PairLink::parse(&later), Some(pinned));
    }

    #[test]
    fn what_is_not_a_pairing_link_is_not_read() {
        for junk in [
            "",
            "http://127.0.0.1:8795",
            "paigares://pair",
            "paigares://pair?",
            "paigares://pair?s=a",
            "paigares://pair?c=K7QM4XPA",
            "paigares://pair?s=&c=K7QM4XPA",
            "paigares://pair?s=a&c=",
            "paigares://pair?s=a&s=b&c=K7QM4XPA",
            "paigares://pair?s=a&c=K7QM4XPA&fp=AB&fp=CD",
            "paigares://pair?s=a&c=K7QM4XPA&c=K7QM4XPB",
            "paigares://pair?s=%zz&c=K7QM4XPA",
            "paigares://pair?s=%0Aa&c=K7QM4XPA",
            "paigares://pair?s=a&c",
            "paigares://pair?s=a&c=%+AK7QM4XPA",
            "paigares://pair?s=a&c=K7QM-4XP0",
            "paigares://pair?s=a&c=K7QM",
            "paigares://pair?s=a&c=K7QM4XPA&fp=<script>",
            "paigares://open?s=a&c=K7QM4XPA",
        ] {
            assert_eq!(PairLink::parse(junk), None, "{junk:?}");
        }
        let long = format!("paigares://pair?s={}&c=K7QM4XPA", "a".repeat(700));
        assert_eq!(PairLink::parse(&long), None);
    }

    #[test]
    fn the_status_of_an_unpaired_device_is_small() {
        let json = serde_json::to_value(ServerStatus::none()).unwrap();
        assert_eq!(json, serde_json::json!({"state": "none"}));
    }
}
