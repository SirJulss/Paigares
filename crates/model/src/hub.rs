//! The home server's own commands and queries: the account, pairing and devices (plan "Sync,
//! Server und Zusammenarbeit" and "Sicherheit", architecture §6.10, ADR-0018).
//!
//! They run only in the hub role, so they are not part of the UI contract in [`crate::ops`]:
//! the server's command line reaches them through [`HubCall`], its REST routes through the
//! typed requests, and `paigares-core` handles them (`HubCore` in `paigares_core::hub`).
//!
//! - **Account:** one owner account per server (v1.0 syncs only the owner's devices).
//! - **Pairing:** a code of 8 characters (40 bits from the OS randomness, no 0, O, 1 or I),
//!   valid for 10 minutes and once. A new device exchanges it for a 256-bit device token; the
//!   server keeps only the token's hash. Failed exchanges share one budget of
//!   [`PAIR_FAILURES_MAX`] in 10 minutes, whoever sends them; a code that is not a code at all
//!   is a bad request and costs nothing. While the budget is spent, short codes wait, and every
//!   new code has [`PAIR_CODE_LONG_LEN`] characters (80 bits), which no limit needs to guard:
//!   whoever floods the server cannot lock its owner out of pairing. A wrong code never voids
//!   the codes that are waiting (0.3 did, which let anyone stop pairing).
//! - **Devices:** listed and revoked one by one; a revoked token is refused from then on.

use serde::{Deserialize, Serialize};

use crate::id::{DeviceId, DocId, UserId};

/// Characters of a pairing code.
pub const PAIR_CODE_LEN: usize = 8;

/// The alphabet of pairing codes: 32 characters without 0, O, 1 and I, so each character
/// carries 5 bits and none is mistaken for another.
pub const PAIR_CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// How long a pairing code is valid, in ms.
pub const PAIR_CODE_TTL_MS: u64 = 10 * 60 * 1000;

/// Characters of a pairing code made while the failure budget is spent: 80 bits.
pub const PAIR_CODE_LONG_LEN: usize = 16;

/// Failed exchanges of all sources together in [`PAIR_FAILURE_WINDOW_MS`] before short codes
/// wait. With at most [`PAIR_CODES_MAX`] codes of 40 bits waiting, one guess hits with a
/// chance of 16 in 2^40; 100 guesses per 10 minutes, all year round, add up to less than 1 in
/// 10,000 per year, while nobody mistypes a code 100 times.
pub const PAIR_FAILURES_MAX: usize = 100;

/// The window of the failure budget: the life of a code.
pub const PAIR_FAILURE_WINDOW_MS: u64 = PAIR_CODE_TTL_MS;

/// Below this many tries left, a failed exchange says how many (`tries_left`).
pub const PAIR_TRIES_SHOWN: usize = 5;

/// Codes waiting at once; the oldest goes when another is made.
pub const PAIR_CODES_MAX: usize = 16;

/// The prefix of a device token: `pgd_` and 43 characters of base64url (256 bits).
pub const TOKEN_PREFIX: &str = "pgd_";

/// Longest account or device name, in characters.
pub const NAME_MAX: usize = 80;

/// Longest platform name, in characters.
pub const PLATFORM_MAX: usize = 16;

/// Most devices an account may have paired at once; revoked ones do not count, and their rows
/// stay for the record.
pub const DEVICES_MAX: usize = 256;

/// The owner account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    /// The person.
    pub user: UserId,
    /// Their library; every device adopts it at pairing.
    pub library: DocId,
    /// Their private document.
    pub private: DocId,
    /// The name the owner gave.
    pub name: String,
    /// When it was created, in ms since the Unix epoch.
    pub created: u64,
}

/// A paired device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// The device.
    pub id: DeviceId,
    /// Its name, as it gave it when it paired.
    pub name: String,
    /// `linux`, `windows`, `macos`, `android` or `web`.
    pub platform: String,
    /// When it paired, in ms since the Unix epoch.
    pub created: u64,
    /// When it was revoked; its token is refused from then on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked: Option<u64>,
    /// Who made the code it paired with. Revoking a device revokes every device paired
    /// through it, so a stolen token cannot outlive its revocation by pairing another device.
    #[serde(default)]
    pub paired_by: PairedBy,
}

/// Who made the pairing code a device paired with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairedBy {
    /// The server's command line (`paigares pair`).
    Cli,
    /// A paired device (`POST /api/v1/pair/code`).
    Device(DeviceId),
    /// A device stored before the server recorded this.
    #[default]
    Unknown,
}

impl std::fmt::Display for PairedBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PairedBy::Cli => f.write_str("cli"),
            PairedBy::Device(id) => write!(f, "{id}"),
            PairedBy::Unknown => f.write_str("unknown"),
        }
    }
}

/// Command: creates the owner account. Refused when the server has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountCreate {
    /// The owner's name, 1 to [`NAME_MAX`] characters.
    pub name: String,
}

/// Query: the owner account, if there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountGet {}

/// Command: a new pairing code. Needs the account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairCodeCreate {}

/// A pairing code for a person to type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairCode {
    /// Written `XXXX-XXXX`, or `XXXX-XXXX-XXXX-XXXX` while the failure budget is spent; case,
    /// spaces and the dashes do not matter when typed.
    pub code: String,
    /// When it stops working, in ms since the Unix epoch.
    pub expires: u64,
}

/// Command: a new device exchanges a pairing code for its token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairExchange {
    /// The code as typed.
    pub code: String,
    /// The device's name, 1 to [`NAME_MAX`] characters.
    pub name: String,
    /// The device's platform, lower-case letters and digits, 1 to [`PLATFORM_MAX`].
    pub platform: String,
}

/// The answer of [`PairExchange`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paired {
    /// The new device.
    pub device: DeviceId,
    /// Its token, shown this once; the server keeps only its hash. The device keeps it in the
    /// system keychain.
    pub token: String,
    /// The account the device adopts.
    pub account: AccountInfo,
}

/// Query: who a device token belongs to. Refused for an unknown or revoked token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceAuth {
    /// The token, without `Bearer `.
    pub token: String,
}

/// The answer of [`DeviceAuth`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Authorized {
    /// The signed-in person.
    pub user: UserId,
    /// The device.
    pub device: DeviceId,
}

/// Query: the paired devices, revoked ones included, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceList {}

/// Command: revokes a device and every device paired through it, recursively. Their tokens
/// are refused from then on, their open connections end and the codes they made stop
/// working; their notes stay on the devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRevoke {
    /// The device.
    pub device: DeviceId,
}

/// The answer of `GET /api/v1/devices`: the account's devices, and which of them asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Devices {
    /// The device whose token the request carried.
    pub this: DeviceId,
    /// Every device, revoked ones included, oldest first.
    pub devices: Vec<DeviceInfo>,
}

/// The operations of the server's command line, as one tagged value:
/// `{"op": "pair.code", "args": {}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", content = "args")]
pub enum HubCall {
    /// [`AccountCreate`], answers [`AccountInfo`].
    #[serde(rename = "account.create")]
    AccountCreate(AccountCreate),
    /// [`AccountGet`], answers an [`AccountInfo`] or `null`.
    #[serde(rename = "account.get")]
    AccountGet(AccountGet),
    /// [`PairCodeCreate`], answers [`PairCode`].
    #[serde(rename = "pair.code")]
    PairCodeCreate(PairCodeCreate),
    /// [`DeviceList`], answers a list of [`DeviceInfo`].
    #[serde(rename = "device.list")]
    DeviceList(DeviceList),
    /// [`DeviceRevoke`], answers the [`DeviceInfo`] of every device it revoked.
    #[serde(rename = "device.revoke")]
    DeviceRevoke(DeviceRevoke),
}

/// A typed code as the server compares it: letters and digits only, upper case
/// (`k7qm-4xpa` is `K7QM4XPA`).
pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A typed code as the server compares it ([`normalize_code`]), or `None` when it cannot be a
/// code: neither [`PAIR_CODE_LEN`] nor [`PAIR_CODE_LONG_LEN`] characters, or a character
/// outside [`PAIR_CODE_ALPHABET`].
pub fn parse_code(code: &str) -> Option<String> {
    let code = normalize_code(code);
    let length = code.len() == PAIR_CODE_LEN || code.len() == PAIR_CODE_LONG_LEN;
    (length && code.bytes().all(|c| PAIR_CODE_ALPHABET.contains(&c))).then_some(code)
}

/// Checks a name: trimmed, 1 to [`NAME_MAX`] characters, no control characters. Returns the
/// trimmed name or the message key of the error.
pub fn check_name(name: &str) -> Result<&str, &'static str> {
    let n = name.trim();
    if n.is_empty() {
        Err("error.name_empty")
    } else if n.chars().count() > NAME_MAX {
        Err("error.name_too_long")
    } else if n.chars().any(char::is_control) {
        Err("error.name_invalid")
    } else {
        Ok(n)
    }
}

/// Checks a platform name: 1 to [`PLATFORM_MAX`] lower-case ASCII letters and digits.
pub fn check_platform(platform: &str) -> bool {
    (1..=PLATFORM_MAX).contains(&platform.len())
        && platform
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;

    #[test]
    fn calls_are_tagged_by_name() {
        let call = HubCall::DeviceRevoke(DeviceRevoke {
            device: DeviceId(Id::from_u128(5)),
        });
        let json = serde_json::to_value(&call).unwrap();
        assert_eq!(json["op"], "device.revoke");
        assert_eq!(serde_json::from_value::<HubCall>(json).unwrap(), call);
        let empty: HubCall =
            serde_json::from_value(serde_json::json!({"op": "pair.code", "args": {}})).unwrap();
        assert_eq!(empty, HubCall::PairCodeCreate(PairCodeCreate {}));
    }

    #[test]
    fn codes_and_names() {
        assert_eq!(normalize_code(" k7qm-4xpa "), "K7QM4XPA");
        assert_eq!(parse_code(" k7qm-4xpa ").as_deref(), Some("K7QM4XPA"));
        assert_eq!(
            parse_code("k7qm-4xpa-k7qm-4xpa").as_deref(),
            Some("K7QM4XPAK7QM4XPA")
        );
        for junk in ["", "x", "K7QM-4XP0", "K7QM-4XPAB", "K7QM-4XPA-K7QM"] {
            assert_eq!(parse_code(junk), None, "{junk:?}");
        }
        assert_eq!(check_name("  Laptop "), Ok("Laptop"));
        assert_eq!(check_name(" "), Err("error.name_empty"));
        assert_eq!(check_name("a\nb"), Err("error.name_invalid"));
        assert_eq!(check_name(&"x".repeat(81)), Err("error.name_too_long"));
        assert!(check_platform("linux"));
        assert!(!check_platform("Linux") && !check_platform("") && !check_platform("a b"));
        assert_eq!(PAIR_CODE_ALPHABET.len(), 32);
        assert!(!PAIR_CODE_ALPHABET.iter().any(|c| b"01OI".contains(c)));
    }
}
