//! The home server's account, pairing and devices (`paigares_model::hub`), and what of the
//! hub survives a restart: account, devices, revocations and the peer table.

mod support;

use std::sync::Arc;

use paigares_core::{Backing, Env, HubCore, HubOptions, ManualEnv, MemoryBacking, Write};
use paigares_doc::loro::{LoroDoc, VersionVector};
use paigares_model::hub::*;
use paigares_model::{DeviceId, ErrorCode, Id, Role};
use paigares_sync::{Author, HubStore, Imported, Source};
use support::{START_MS, World, key};

struct Server {
    hub: HubCore,
    backing: MemoryBacking,
    env: Arc<ManualEnv>,
}

impl Server {
    fn new() -> Server {
        let env = Arc::new(ManualEnv::new(3, START_MS));
        let backing = MemoryBacking::new();
        let hub = HubCore::open(
            Box::new(backing.clone()),
            env.clone(),
            HubOptions::default(),
        )
        .unwrap();
        Server { hub, backing, env }
    }

    /// The process ends and starts again on the same storage.
    fn restart(&mut self) {
        self.hub = HubCore::open(
            Box::new(self.backing.clone()),
            self.env.clone(),
            HubOptions::default(),
        )
        .unwrap();
    }

    fn with_account() -> Server {
        let mut s = Server::new();
        s.hub
            .account_create(&AccountCreate {
                name: "Owner".into(),
            })
            .unwrap();
        s
    }

    fn code(&mut self) -> String {
        self.hub
            .pair_code(&PairCodeCreate {}, PairedBy::Cli)
            .unwrap()
            .code
    }

    /// A code that a paired device asks for (`POST /api/v1/pair/code`).
    fn code_from(&mut self, device: paigares_model::DeviceId) -> String {
        self.hub
            .pair_code(&PairCodeCreate {}, PairedBy::Device(device))
            .unwrap()
            .code
    }

    fn exchange(&mut self, code: &str) -> Result<Paired, paigares_model::ApiError> {
        self.hub.pair_exchange(&PairExchange {
            code: code.into(),
            name: "Laptop".into(),
            platform: "linux".into(),
        })
    }
}

/// A code that is well formed but was never made: the last character changed.
fn other(code: &str) -> String {
    let mut c: Vec<char> = code.chars().collect();
    let last = c.len() - 1;
    c[last] = if c[last] == 'A' { 'B' } else { 'A' };
    c.into_iter().collect()
}

#[test]
fn one_account_survives_a_restart() {
    let mut s = Server::new();
    assert_eq!(s.hub.account(), None);
    let err = s
        .hub
        .pair_code(&PairCodeCreate {}, PairedBy::Cli)
        .unwrap_err();
    assert_eq!(key(&err), "error.no_account");
    let err = s
        .hub
        .account_create(&AccountCreate { name: " ".into() })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::BadRequest);
    let account = s
        .hub
        .account_create(&AccountCreate {
            name: " Owner ".into(),
        })
        .unwrap();
    assert_eq!(account.name, "Owner");
    assert_ne!(account.library, account.private);
    let again = s
        .hub
        .account_create(&AccountCreate {
            name: "Second".into(),
        })
        .unwrap_err();
    assert_eq!(key(&again), "error.account_exists");
    s.restart();
    assert_eq!(s.hub.account(), Some(account.clone()));
    // Only the owner gets a role.
    assert_eq!(s.hub.role(account.user, account.library), Some(Role::Owner));
    let stranger = paigares_model::UserId(Id::from_u128(9));
    assert_eq!(s.hub.role(stranger, account.library), None);
}

#[test]
fn a_code_pairs_one_device_once() {
    let mut s = Server::with_account();
    let code = s.code();
    assert_eq!(code.len(), 9);
    assert_eq!(&code[4..5], "-");
    assert!(
        normalize_code(&code)
            .bytes()
            .all(|b| PAIR_CODE_ALPHABET.contains(&b))
    );

    let wrong = s.exchange(&other(&code)).unwrap_err();
    assert_eq!(wrong.code, ErrorCode::Unauthorized);
    assert_eq!(key(&wrong), "error.pair_code_invalid");
    // Plenty of tries are left, so the answer does not count them.
    assert_eq!(wrong.params.get("tries_left"), None);

    // Case, spaces and the dash do not matter.
    let typed = format!(" {} ", code.to_lowercase().replace('-', " "));
    let paired = s.exchange(&typed).unwrap();
    assert!(paired.token.starts_with(TOKEN_PREFIX));
    assert_eq!(paired.token.len(), TOKEN_PREFIX.len() + 43);
    assert_eq!(Some(paired.account.clone()), s.hub.account());

    let reused = s.exchange(&code).unwrap_err();
    assert_eq!(key(&reused), "error.pair_code_used");

    let who = s
        .hub
        .device_auth(&DeviceAuth {
            token: paired.token.clone(),
        })
        .unwrap();
    assert_eq!(who.device, paired.device);
    assert_eq!(who.user, paired.account.user);
    let devices = s.hub.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "Laptop");
    assert_eq!(devices[0].platform, "linux");
}

#[test]
fn bad_names_do_not_use_up_the_code() {
    let mut s = Server::with_account();
    let code = s.code();
    let err = s
        .hub
        .pair_exchange(&PairExchange {
            code: code.clone(),
            name: "\n".into(),
            platform: "linux".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::BadRequest);
    let err = s
        .hub
        .pair_exchange(&PairExchange {
            code: code.clone(),
            name: "Phone".into(),
            platform: "Android OS".into(),
        })
        .unwrap_err();
    assert_eq!(key(&err), "error.platform_invalid");
    assert!(s.exchange(&code).is_ok());
}

#[test]
fn a_code_expires_after_ten_minutes() {
    let mut s = Server::with_account();
    let code = s.code();
    s.env.advance(PAIR_CODE_TTL_MS);
    let err = s.exchange(&code).unwrap_err();
    assert_eq!(key(&err), "error.pair_code_expired");
}

#[test]
fn a_restart_voids_waiting_codes() {
    let mut s = Server::with_account();
    let code = s.code();
    s.restart();
    assert_eq!(
        key(&s.exchange(&code).unwrap_err()),
        "error.pair_code_invalid"
    );
}

#[test]
fn wrong_codes_never_void_waiting_codes() {
    // 0.3 voided every code after 20 failures, so anyone could stop pairing.
    let mut s = Server::with_account();
    let code = s.code();
    for _ in 0..30 {
        let _ = s.exchange(&other(&code));
    }
    assert!(s.exchange(&code).is_ok());
}

#[test]
fn junk_is_a_bad_request_and_costs_no_try() {
    let mut s = Server::with_account();
    let code = s.code();
    for _ in 0..2 * PAIR_FAILURES_MAX {
        for junk in ["x", "", "ABCD-EFG0", "ABCD-EFGHJ"] {
            let err = s.exchange(junk).unwrap_err();
            assert_eq!(err.code, ErrorCode::BadRequest);
            assert_eq!(key(&err), "error.pair_code_malformed");
        }
    }
    assert!(s.exchange(&code).is_ok());
}

#[test]
fn a_spent_budget_holds_short_codes_but_never_the_owner() {
    let mut s = Server::with_account();
    let code = s.code();
    for i in 1..=PAIR_FAILURES_MAX {
        s.env.advance(1000);
        let err = s.exchange(&other(&code)).unwrap_err();
        assert_eq!(err.code, ErrorCode::Unauthorized);
        let left = PAIR_FAILURES_MAX - i;
        let shown = (left < PAIR_TRIES_SHOWN).then(|| paigares_model::ErrorParam::from(left));
        assert_eq!(err.params.get("tries_left"), shown.as_ref(), "try {i}");
    }
    // Even the right short code waits now, or the budget would not limit guessing.
    let limited = s.exchange(&code).unwrap_err();
    assert_eq!(limited.code, ErrorCode::RateLimited);
    assert_eq!(key(&limited), "error.pair_rate_limited");
    // Until the first failure leaves the window.
    let wait = (PAIR_FAILURE_WINDOW_MS - (PAIR_FAILURES_MAX as u64 - 1) * 1000) / 1000;
    assert_eq!(
        limited.params.get("retry_after_s"),
        Some(&paigares_model::ErrorParam::from(wait))
    );

    // A code made now has 80 bits and is tried at once, whatever the budget says.
    let long = s.code();
    assert_eq!(long.len(), PAIR_CODE_LONG_LEN + 3);
    assert_eq!(parse_code(&long).map(|c| c.len()), Some(PAIR_CODE_LONG_LEN));
    let err = s.exchange(&other(&long)).unwrap_err();
    assert_eq!(key(&err), "error.pair_code_invalid");
    assert!(s.exchange(&long).is_ok());
    assert_eq!(key(&s.exchange(&long).unwrap_err()), "error.pair_code_used");

    // Once the failures leave the window, codes are short again.
    s.env.advance(PAIR_FAILURE_WINDOW_MS);
    let short = s.code();
    assert_eq!(short.len(), PAIR_CODE_LEN + 1);
    assert!(s.exchange(&short).is_ok());
}

#[test]
fn revoked_devices_do_not_count_against_the_limit() {
    let mut s = Server::with_account();
    for _ in 0..DEVICES_MAX + 4 {
        let code = s.code();
        let paired = s.exchange(&code).unwrap();
        s.hub
            .device_revoke(&DeviceRevoke {
                device: paired.device,
            })
            .unwrap();
    }
    assert_eq!(s.hub.devices().len(), DEVICES_MAX + 4, "the rows stay");
    let mut last = None;
    for _ in 0..DEVICES_MAX {
        let code = s.code();
        last = Some(s.exchange(&code).unwrap());
    }
    let code = s.code();
    let full = s.exchange(&code).unwrap_err();
    assert_eq!(key(&full), "error.devices_full");
    s.hub
        .device_revoke(&DeviceRevoke {
            device: last.unwrap().device,
        })
        .unwrap();
    assert!(s.exchange(&code).is_ok());
}

#[test]
fn a_revoked_token_is_refused_also_after_a_restart() {
    let mut s = Server::with_account();
    let code = s.code();
    let laptop = s.exchange(&code).unwrap();
    let code = s.code();
    let phone = s.exchange(&code).unwrap();
    assert_ne!(laptop.token, phone.token);
    assert_ne!(laptop.device, phone.device);

    let unknown = s
        .hub
        .device_auth(&DeviceAuth {
            token: format!("{TOKEN_PREFIX}{}", "A".repeat(43)),
        })
        .unwrap_err();
    assert_eq!(key(&unknown), "error.token_invalid");

    let revoked = s
        .hub
        .device_revoke(&DeviceRevoke {
            device: laptop.device,
        })
        .unwrap();
    assert_eq!(
        revoked.len(),
        1,
        "the phone came from the command line, not the laptop"
    );
    assert!(revoked[0].revoked.is_some());
    let err = s
        .hub
        .device_auth(&DeviceAuth {
            token: laptop.token.clone(),
        })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Unauthorized);
    assert_eq!(key(&err), "error.device_revoked");

    s.restart();
    assert_eq!(
        key(&s
            .hub
            .device_auth(&DeviceAuth {
                token: laptop.token.clone()
            })
            .unwrap_err()),
        "error.device_revoked"
    );
    assert_eq!(
        s.hub
            .device_auth(&DeviceAuth {
                token: phone.token.clone()
            })
            .unwrap()
            .device,
        phone.device
    );
    let missing = s
        .hub
        .device_revoke(&DeviceRevoke {
            device: DeviceId(Id::from_u128(1)),
        })
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
}

#[test]
fn the_command_line_reaches_every_operation() {
    let mut s = Server::new();
    let none = s.hub.call(&HubCall::AccountGet(AccountGet {})).unwrap();
    assert!(none.is_null());
    let made = s
        .hub
        .call(&HubCall::AccountCreate(AccountCreate {
            name: "Owner".into(),
        }))
        .unwrap();
    let account: AccountInfo = serde_json::from_value(made).unwrap();
    let code: PairCode = serde_json::from_value(
        s.hub
            .call(&HubCall::PairCodeCreate(PairCodeCreate {}))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(code.expires, s.env.now_ms() + PAIR_CODE_TTL_MS);
    let paired = s.exchange(&code.code).unwrap();
    assert_eq!(paired.account, account);
    let list: Vec<DeviceInfo> =
        serde_json::from_value(s.hub.call(&HubCall::DeviceList(DeviceList {})).unwrap()).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        list[0].paired_by,
        PairedBy::Cli,
        "a code from the command line"
    );
    let gone: Vec<DeviceInfo> = serde_json::from_value(
        s.hub
            .call(&HubCall::DeviceRevoke(DeviceRevoke {
                device: paired.device,
            }))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(gone.len(), 1);
    assert!(gone[0].revoked.is_some());
}

#[test]
fn the_peer_table_survives_a_restart() {
    let world = World::new();
    let session = world.session();
    world.course(session, "Analysis");
    let account = world.core.account();
    let bytes = world
        .core
        .replicas()
        .export(account.library, &VersionVector::default())
        .unwrap();
    let doc = LoroDoc::new();
    doc.import(&bytes).unwrap();
    let peers: Vec<u64> = doc.oplog_vv().keys().copied().collect();
    assert!(!peers.is_empty());

    let mut s = Server::new();
    let author = Author {
        user: account.user,
        device: DeviceId(Id::from_u128(1)),
    };
    assert_eq!(
        s.hub.import(account.library, &bytes, &author),
        Imported::Applied { changed: true }
    );
    for p in &peers {
        assert_eq!(s.hub.bound(*p), Some(account.user));
    }
    s.restart();
    for p in &peers {
        assert_eq!(
            s.hub.bound(*p),
            Some(account.user),
            "peer {p} after a restart"
        );
    }
}

#[test]
fn revoking_a_device_revokes_every_device_paired_through_it() {
    // A stolen token must not survive its revocation by pairing a second device.
    let mut s = Server::with_account();
    let code = s.code();
    let laptop = s.exchange(&code).unwrap();
    let code = s.code_from(laptop.device);
    let tablet = s.exchange(&code).unwrap();
    let code = s.code_from(tablet.device);
    let phone = s.exchange(&code).unwrap();
    let code = s.code();
    let desktop = s.exchange(&code).unwrap();
    // A code the tablet made and nobody used yet.
    let waiting = s.code_from(tablet.device);

    let by = |s: &Server, id| {
        s.hub
            .devices()
            .into_iter()
            .find(|d| d.id == id)
            .unwrap()
            .paired_by
    };
    assert_eq!(by(&s, laptop.device), PairedBy::Cli);
    assert_eq!(by(&s, tablet.device), PairedBy::Device(laptop.device));
    assert_eq!(by(&s, phone.device), PairedBy::Device(tablet.device));

    let revoked = s
        .hub
        .device_revoke(&DeviceRevoke {
            device: laptop.device,
        })
        .unwrap();
    let ids: Vec<_> = revoked.iter().map(|d| d.id).collect();
    assert_eq!(ids, vec![laptop.device, tablet.device, phone.device]);
    for token in [&laptop.token, &tablet.token, &phone.token] {
        let err = s
            .hub
            .device_auth(&DeviceAuth {
                token: token.clone(),
            })
            .unwrap_err();
        assert_eq!(key(&err), "error.device_revoked");
    }
    assert!(
        s.hub
            .device_auth(&DeviceAuth {
                token: desktop.token.clone()
            })
            .is_ok()
    );
    // The code the tablet made is void with it.
    assert_eq!(
        key(&s.exchange(&waiting).unwrap_err()),
        "error.pair_code_invalid"
    );
    // Revoking again revokes nothing more.
    let again = s
        .hub
        .device_revoke(&DeviceRevoke {
            device: laptop.device,
        })
        .unwrap();
    assert_eq!(again.len(), 1);
    // It all survives a restart.
    s.restart();
    assert_eq!(by(&s, phone.device), PairedBy::Device(tablet.device));
    assert!(
        s.hub
            .devices()
            .iter()
            .filter(|d| d.revoked.is_some())
            .count()
            == 3
    );
}

#[test]
fn devices_stored_before_paired_by_are_migrated() {
    // A device row as the server wrote it before it recorded who paired a device.
    let mut s = Server::with_account();
    let token_hash = paigares_model::Hash::of(b"pgd_old");
    let old = serde_json::json!([{
        "id": paigares_model::DeviceId(Id::from_u128(5)),
        "name": "Old laptop",
        "platform": "linux",
        "created": 1,
        "token_hash": token_hash,
    }]);
    s.backing
        .apply(vec![Write::KvPut {
            key: "hub.devices".into(),
            value: serde_json::to_vec(&old).unwrap(),
        }])
        .unwrap();
    s.restart();
    let devices = s.hub.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "Old laptop");
    assert_eq!(devices[0].paired_by, PairedBy::Unknown);
    // Written back once with the field.
    let stored: serde_json::Value =
        serde_json::from_slice(&s.backing.kv_get("hub.devices").unwrap().unwrap()).unwrap();
    assert_eq!(stored[0]["paired_by"], "unknown");
    // New devices name who paired them, and the old one can still be revoked.
    let code = s.code();
    let new = s.exchange(&code).unwrap();
    s.restart();
    let by = |id| {
        s.hub
            .devices()
            .into_iter()
            .find(|d| d.id == id)
            .unwrap()
            .paired_by
    };
    assert_eq!(by(new.device), PairedBy::Cli);
    let revoked = s
        .hub
        .device_revoke(&DeviceRevoke {
            device: paigares_model::DeviceId(Id::from_u128(5)),
        })
        .unwrap();
    assert_eq!(revoked.len(), 1);
}
