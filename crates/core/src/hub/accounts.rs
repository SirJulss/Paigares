//! The account, pairing and devices of a home server ([`paigares_model::hub`]): the part of
//! the server that is strongly consistent (plan, "Konsistenz").
//!
//! - The account and the devices live in the server's database next to the documents
//!   (`device_kv`, keys `hub.account` and `hub.devices`), so a backup holds them and a restore
//!   brings them back. A device row keeps the BLAKE3 hash of its token, never the token.
//! - Pairing codes live in memory only, as hashes: a restart voids them, like in 0.3.
//! - Failed exchanges share one budget, whoever sends them: the server cannot tell a guesser
//!   from its owner on loopback, and a wrong code names no code it could count against. While
//!   the budget is spent, short codes wait and new codes are long (80 bits), so a flood never
//!   locks the owner out. A wrong code never voids the codes that wait, which 0.3 did after 20
//!   failures (a denial of service).
//!
//! Ported from 0.3 (`crates/paigares-server/src/sync_api.rs`, `Devices`): the code alphabet,
//! the code format `XXXX-XXXX` and its normalisation, single use within 10 minutes, tokens
//! stored as hashes, the device name cut to 80 characters. Changed on purpose: codes come
//! from 40 bits of OS randomness, 5 bits per character (0.3 took bytes of UUIDv4s modulo 32,
//! where the fixed version bits bias some characters); tokens are 256 bits in base64url with
//! the prefix `pgd_` (architecture §6.2); the account is one owner whose library and private
//! document every device adopts.

use std::collections::{BTreeMap, VecDeque};

use paigares_model::hub::{
    AccountCreate, AccountInfo, Authorized, DEVICES_MAX, DeviceAuth, DeviceInfo, DeviceRevoke,
    HubCall, PAIR_CODE_ALPHABET, PAIR_CODE_LEN, PAIR_CODE_LONG_LEN, PAIR_CODE_TTL_MS,
    PAIR_CODES_MAX, PAIR_FAILURE_WINDOW_MS, PAIR_FAILURES_MAX, PAIR_TRIES_SHOWN, PairCode,
    PairCodeCreate, PairExchange, Paired, PairedBy, TOKEN_PREFIX, check_name, check_platform,
    parse_code,
};
use paigares_model::{ApiError, DeviceId, DocId, ErrorCode, Hash, Id, UserId};
use serde::{Deserialize, Serialize};

use super::HubCore;
use crate::backing::{Backing, BackingError, Write};
use crate::engine::internal;

/// Key of the account in the server's settings table.
const ACCOUNT_KEY: &str = "hub.account";
/// Key of the device list.
const DEVICES_KEY: &str = "hub.devices";
/// Key of the peer table: which person each Loro peer is bound to.
pub(super) const PEERS_KEY: &str = "hub.peers";

/// Longest token accepted for a lookup; a real one has 47 characters.
const TOKEN_MAX: usize = 128;

/// Codes remembered after they stopped working.
const SPENT_MAX: usize = 64;

/// How long a spent code is remembered, so a late try hears why it failed.
const SPENT_MS: u64 = 60 * 60 * 1000;

/// Why a code stopped working.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spent {
    Expired,
    Used,
}

/// A device as stored: its row and the hash of its token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StoredDevice {
    #[serde(flatten)]
    info: DeviceInfo,
    token_hash: Hash,
}

/// What the hub knows about its account and devices.
#[derive(Debug, Default)]
pub(super) struct Accounts {
    account: Option<AccountInfo>,
    devices: Vec<StoredDevice>,
    /// Hashes of waiting codes with their expiry and who made them, oldest first.
    codes: Vec<(Hash, u64, PairedBy)>,
    /// Hashes of codes that expired or were used, so a late try hears which; kept for an hour.
    spent: VecDeque<(Hash, Spent, u64)>,
    /// Times of the failed exchanges in the window, oldest first.
    failures: VecDeque<u64>,
}

fn storage(e: BackingError) -> ApiError {
    match e {
        BackingError::Full(_) => ApiError::new(ErrorCode::StorageFull),
        BackingError::Unsupported => {
            ApiError::new(ErrorCode::NotImplemented).with_key("error.not_implemented")
        }
        BackingError::Other(m) => internal(m),
    }
}

fn read<T: for<'de> Deserialize<'de>>(
    backing: &mut dyn Backing,
    key: &str,
) -> Result<Option<T>, ApiError> {
    match backing.kv_get(key).map_err(storage)? {
        None => Ok(None),
        Some(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| internal(format!("{key}: {e}"))),
    }
}

/// Reads the device list, migrating rows from before `paired_by`: they read as
/// [`PairedBy::Unknown`] and the list is written back once with the field, so every row on
/// disk names who paired it from then on.
fn load_devices(backing: &mut dyn Backing) -> Result<Vec<StoredDevice>, ApiError> {
    let Some(rows) = read::<Vec<serde_json::Value>>(backing, DEVICES_KEY)? else {
        return Ok(Vec::new());
    };
    let old = rows.iter().any(|r| r.get("paired_by").is_none());
    let devices: Vec<StoredDevice> = rows
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|e| internal(format!("{DEVICES_KEY}: {e}")))?;
    if old {
        let value = serde_json::to_vec(&devices).map_err(internal)?;
        backing
            .apply(vec![Write::KvPut {
                key: DEVICES_KEY.to_owned(),
                value,
            }])
            .map_err(storage)?;
    }
    Ok(devices)
}

impl Accounts {
    /// Reads the account and the devices from the server's database.
    pub(super) fn load(backing: &mut dyn Backing) -> Result<Accounts, ApiError> {
        Ok(Accounts {
            account: read(backing, ACCOUNT_KEY)?,
            devices: load_devices(backing)?,
            codes: Vec::new(),
            spent: VecDeque::new(),
            failures: VecDeque::new(),
        })
    }

    /// The owner, if there is an account.
    pub(super) fn owner(&self) -> Option<UserId> {
        self.account.as_ref().map(|a| a.user)
    }
}

/// Reads the peer table: 8 bytes of peer and 16 of person per entry.
pub(super) fn decode_peers(bytes: &[u8]) -> Result<BTreeMap<u64, UserId>, String> {
    if !bytes.len().is_multiple_of(24) {
        return Err(format!("{PEERS_KEY} has {} bytes", bytes.len()));
    }
    Ok(bytes
        .chunks_exact(24)
        .map(|c| {
            let mut peer = [0u8; 8];
            peer.copy_from_slice(&c[..8]);
            let mut user = [0u8; 16];
            user.copy_from_slice(&c[8..]);
            (u64::from_le_bytes(peer), UserId(Id::from_bytes(user)))
        })
        .collect())
}

/// Writes the peer table, sorted by peer.
pub(super) fn encode_peers<'a>(peers: impl Iterator<Item = (&'a u64, &'a UserId)>) -> Vec<u8> {
    let mut sorted: Vec<(u64, UserId)> = peers.map(|(p, u)| (*p, *u)).collect();
    sorted.sort_unstable_by_key(|(p, _)| *p);
    let mut out = Vec::with_capacity(sorted.len() * 24);
    for (peer, user) in sorted {
        out.extend_from_slice(&peer.to_le_bytes());
        out.extend_from_slice(user.0.as_bytes());
    }
    out
}

/// base64url without padding (RFC 4648 §5).
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

/// The hash a device row keeps of its token.
fn token_hash(token: &str) -> Hash {
    Hash::of(token.as_bytes())
}

fn bad_request(key: &str) -> ApiError {
    ApiError::new(ErrorCode::BadRequest).with_key(key)
}

impl HubCore {
    fn persist(&mut self, key: &str, value: &impl Serialize) -> Result<(), ApiError> {
        let value = serde_json::to_vec(value).map_err(internal)?;
        self.backing
            .apply(vec![Write::KvPut {
                key: key.to_owned(),
                value,
            }])
            .map_err(storage)
    }

    fn new_id(&self) -> Id {
        let mut random = [0u8; 10];
        self.env.random(&mut random);
        Id::v7(self.env.now_ms(), random)
    }

    /// The owner account, if there is one.
    pub fn account(&self) -> Option<AccountInfo> {
        self.accounts.account.clone()
    }

    /// Creates the owner account: a new person with a new library and private document,
    /// which every device adopts when it pairs.
    pub fn account_create(&mut self, req: &AccountCreate) -> Result<AccountInfo, ApiError> {
        let name = check_name(&req.name).map_err(bad_request)?;
        if self.accounts.account.is_some() {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.account_exists"));
        }
        let account = AccountInfo {
            user: UserId(self.new_id()),
            library: DocId(self.new_id()),
            private: DocId(self.new_id()),
            name: name.to_owned(),
            created: self.env.now_ms(),
        };
        self.persist(ACCOUNT_KEY, &account)?;
        self.accounts.account = Some(account.clone());
        Ok(account)
    }

    /// A new pairing code, valid for 10 minutes and one device: 8 characters, or 16 while the
    /// failure budget is spent.
    pub fn pair_code(&mut self, _req: &PairCodeCreate, by: PairedBy) -> Result<PairCode, ApiError> {
        if self.accounts.account.is_none() {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.no_account"));
        }
        let now = self.env.now_ms();
        let len = if self.pair_wait(now).is_some() {
            PAIR_CODE_LONG_LEN
        } else {
            PAIR_CODE_LEN
        };
        // 5 bits per character: 5 bytes for a short code, 10 for a long one.
        let mut bits = [0u8; PAIR_CODE_LONG_LEN * 5 / 8];
        let bits = &mut bits[..len * 5 / 8];
        if !self.env.secret(bits) {
            return Err(ApiError::new(ErrorCode::Unavailable).with_key("error.no_randomness"));
        }
        let mut n = bits.iter().fold(0u128, |n, b| (n << 8) | u128::from(*b));
        let mut code = vec![0u8; len];
        for c in code.iter_mut().rev() {
            *c = PAIR_CODE_ALPHABET[(n & 31) as usize];
            n >>= 5;
        }
        let code = String::from_utf8_lossy(&code).into_owned();
        let expires = now + PAIR_CODE_TTL_MS;
        self.expire_codes(now);
        let codes = &mut self.accounts.codes;
        if codes.len() >= PAIR_CODES_MAX {
            codes.remove(0);
        }
        codes.push((Hash::of(code.as_bytes()), expires, by));
        let groups: Vec<&str> = (0..len).step_by(4).map(|i| &code[i..i + 4]).collect();
        Ok(PairCode {
            code: groups.join("-"),
            expires,
        })
    }

    fn spend(&mut self, code: Hash, why: Spent, now: u64) {
        let spent = &mut self.accounts.spent;
        while spent.len() >= SPENT_MAX
            || spent
                .front()
                .is_some_and(|(_, _, at)| now.saturating_sub(*at) >= SPENT_MS)
        {
            spent.pop_front();
        }
        spent.push_back((code, why, now));
    }

    /// Moves codes whose time is up to the spent ones.
    fn expire_codes(&mut self, now: u64) {
        let (live, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.accounts.codes)
            .into_iter()
            .partition(|(_, until, _)| *until > now);
        self.accounts.codes = live;
        for (code, until, _) in gone {
            self.spend(code, Spent::Expired, until);
        }
    }

    /// Forgets failures that left the window; returns how many are in it.
    fn failures_now(&mut self, now: u64) -> usize {
        let failures = &mut self.accounts.failures;
        while failures
            .front()
            .is_some_and(|t| now.saturating_sub(*t) >= PAIR_FAILURE_WINDOW_MS)
        {
            failures.pop_front();
        }
        failures.len()
    }

    /// How long short codes must wait because the failure budget is spent; `None` when they
    /// may be tried now.
    fn pair_wait(&mut self, now: u64) -> Option<u64> {
        if self.failures_now(now) < PAIR_FAILURES_MAX {
            return None;
        }
        // Until the oldest failure that keeps the budget spent leaves the window.
        let failures = &self.accounts.failures;
        let oldest = failures[failures.len() - PAIR_FAILURES_MAX];
        Some((oldest + PAIR_FAILURE_WINDOW_MS).saturating_sub(now).max(1))
    }

    /// Counts a failed exchange; returns the tries left before short codes wait.
    fn pair_failed(&mut self, now: u64) -> usize {
        self.failures_now(now);
        let failures = &mut self.accounts.failures;
        failures.push_back(now);
        while failures.len() > PAIR_FAILURES_MAX {
            failures.pop_front();
        }
        PAIR_FAILURES_MAX - failures.len()
    }

    /// A new device exchanges a pairing code for its token. A code works once.
    ///
    /// - Text that cannot be a code is a bad request (`error.pair_code_malformed`) and costs
    ///   nothing.
    /// - A failed exchange answers `unauthorized` with `error.pair_code_invalid`,
    ///   `error.pair_code_expired` or `error.pair_code_used`, and `tries_left` once fewer than
    ///   [`PAIR_TRIES_SHOWN`] are left.
    /// - Once the budget is spent, short codes wait (`rate_limited`, `error.pair_rate_limited`
    ///   with `retry_after_s`); long codes are tried at any time. The codes stay valid.
    pub fn pair_exchange(&mut self, req: &PairExchange) -> Result<Paired, ApiError> {
        let name = check_name(&req.name).map_err(bad_request)?.to_owned();
        if !check_platform(&req.platform) {
            return Err(bad_request("error.platform_invalid"));
        }
        let typed =
            parse_code(&req.code).ok_or_else(|| bad_request("error.pair_code_malformed"))?;
        let now = self.env.now_ms();
        if typed.len() == PAIR_CODE_LEN
            && let Some(wait) = self.pair_wait(now)
        {
            return Err(ApiError::new(ErrorCode::RateLimited)
                .with_key("error.pair_rate_limited")
                .with_param("retry_after_s", wait.div_ceil(1000)));
        }
        self.expire_codes(now);
        let hash = Hash::of(typed.as_bytes());
        let found = self.accounts.codes.iter().position(|(c, _, _)| *c == hash);
        let (Some(slot), Some(account)) = (found, self.accounts.account.clone()) else {
            let left = self.pair_failed(now);
            let spent = self
                .accounts
                .spent
                .iter()
                .rev()
                .find(|(c, _, _)| *c == hash)
                .map(|(_, why, _)| *why);
            let key = match spent {
                Some(Spent::Expired) => "error.pair_code_expired",
                Some(Spent::Used) => "error.pair_code_used",
                None => "error.pair_code_invalid",
            };
            let mut error = ApiError::new(ErrorCode::Unauthorized).with_key(key);
            if left < PAIR_TRIES_SHOWN {
                error = error.with_param("tries_left", left);
            }
            return Err(error);
        };
        let paired = self
            .accounts
            .devices
            .iter()
            .filter(|d| d.info.revoked.is_none())
            .count();
        if paired >= DEVICES_MAX {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.devices_full"));
        }
        let mut secret = [0u8; 32];
        if !self.env.secret(&mut secret) {
            return Err(ApiError::new(ErrorCode::Unavailable).with_key("error.no_randomness"));
        }
        let token = format!("{TOKEN_PREFIX}{}", base64url(&secret));
        let device = StoredDevice {
            info: DeviceInfo {
                id: DeviceId(self.new_id()),
                name,
                platform: req.platform.clone(),
                created: now,
                revoked: None,
                paired_by: self.accounts.codes[slot].2,
            },
            token_hash: token_hash(&token),
        };
        let mut devices = self.accounts.devices.clone();
        devices.push(device.clone());
        // The code is used up only once the device is stored.
        self.persist(DEVICES_KEY, &devices)?;
        self.accounts.devices = devices;
        let (used, _, _) = self.accounts.codes.remove(slot);
        self.spend(used, Spent::Used, now);
        Ok(Paired {
            device: device.info.id,
            token,
            account,
        })
    }

    /// Who a device token belongs to; an unknown or revoked token is refused.
    pub fn device_auth(&self, req: &DeviceAuth) -> Result<Authorized, ApiError> {
        let unknown = || ApiError::new(ErrorCode::Unauthorized).with_key("error.token_invalid");
        if req.token.len() > TOKEN_MAX || !req.token.starts_with(TOKEN_PREFIX) {
            return Err(unknown());
        }
        let hash = token_hash(&req.token);
        let device = self
            .accounts
            .devices
            .iter()
            .find(|d| d.token_hash == hash)
            .ok_or_else(unknown)?;
        if device.info.revoked.is_some() {
            return Err(ApiError::new(ErrorCode::Unauthorized).with_key("error.device_revoked"));
        }
        let user = self.accounts.owner().ok_or_else(unknown)?;
        Ok(Authorized {
            user,
            device: device.info.id,
        })
    }

    /// The paired devices, revoked ones included, oldest first.
    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.accounts
            .devices
            .iter()
            .map(|d| d.info.clone())
            .collect()
    }

    /// Revokes a device and every device paired through it, recursively: their tokens are
    /// refused from now on and the codes they made stop working. Answers the devices this
    /// revoked, the named one first; revoking it again revokes nothing more.
    pub fn device_revoke(&mut self, req: &DeviceRevoke) -> Result<Vec<DeviceInfo>, ApiError> {
        if !self
            .accounts
            .devices
            .iter()
            .any(|d| d.info.id == req.device)
        {
            return Err(ApiError::new(ErrorCode::NotFound).with_key("error.device_unknown"));
        }
        // The device and everything paired through it, revoked or not, in pairing order.
        let mut tree = vec![req.device];
        let mut i = 0;
        while i < tree.len() {
            let parent = tree[i];
            for d in &self.accounts.devices {
                if d.info.paired_by == PairedBy::Device(parent) && !tree.contains(&d.info.id) {
                    tree.push(d.info.id);
                }
            }
            i += 1;
        }
        let now = self.env.now_ms();
        let mut devices = self.accounts.devices.clone();
        let mut revoked = Vec::new();
        for id in &tree {
            if let Some(d) = devices.iter_mut().find(|d| d.info.id == *id)
                && (d.info.revoked.is_none() || *id == req.device)
            {
                d.info.revoked.get_or_insert(now);
                revoked.push(d.info.clone());
            }
        }
        if devices != self.accounts.devices {
            self.persist(DEVICES_KEY, &devices)?;
            self.accounts.devices = devices;
        }
        self.accounts
            .codes
            .retain(|(_, _, by)| !matches!(by, PairedBy::Device(id) if tree.contains(id)));
        Ok(revoked)
    }

    /// Runs an operation of the server's command line and answers its JSON.
    pub fn call(&mut self, call: &HubCall) -> Result<serde_json::Value, ApiError> {
        let value = match call {
            HubCall::AccountCreate(req) => serde_json::to_value(self.account_create(req)?),
            HubCall::AccountGet(_) => serde_json::to_value(self.account()),
            HubCall::PairCodeCreate(req) => {
                serde_json::to_value(self.pair_code(req, PairedBy::Cli)?)
            }
            HubCall::DeviceList(_) => serde_json::to_value(self.devices()),
            HubCall::DeviceRevoke(req) => serde_json::to_value(self.device_revoke(req)?),
        };
        value.map_err(internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_matches_rfc_4648() {
        // RFC 4648 §10, without padding.
        let cases = [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ];
        for (raw, enc) in cases {
            assert_eq!(base64url(raw.as_bytes()), enc);
        }
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(base64url(&[0u8; 32]).len(), 43);
    }

    #[test]
    fn the_peer_table_round_trips() {
        let mut peers = BTreeMap::new();
        peers.insert(7u64, UserId(Id::from_u128(1)));
        peers.insert(u64::MAX, UserId(Id::from_u128(2)));
        let bytes = encode_peers(peers.iter());
        assert_eq!(bytes.len(), 48);
        assert_eq!(decode_peers(&bytes).unwrap(), peers);
        assert!(decode_peers(&bytes[..47]).is_err());
    }
}
