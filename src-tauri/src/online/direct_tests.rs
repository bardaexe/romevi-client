// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use std::sync::Arc;

use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine as _;
use serde_json::json;

use super::super::quic::tests::Fake;
use super::*;

const ID: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
/// How long the looks of these tests wait for a connection.
const PATIENT: Duration = Duration::from_secs(5);

fn known(address: &str, key: &str, portal_id: Option<&str>) -> Known {
    Known {
        address: address.into(),
        name: "Vice".into(),
        key: key.into(),
        portal_id: portal_id.map(str::to_owned),
        joined: 1,
    }
}

#[test]
fn a_server_nobody_vouches_for_is_asked_about_until_its_key_is_known() {
    let away: IpAddr = "203.0.113.7".parse().unwrap();
    let (key, other) = ("ab".repeat(32), "cd".repeat(32));
    let print = "abab abab abab abab".to_owned();
    // This PC, and a server the portal must vouch for in the join: nothing to ask.
    let here = "127.0.0.1".parse().unwrap();
    assert_eq!(question(here, None, &key, None), None);
    assert_eq!(question(away, Some(ID), &key, None), None);
    // The first time.
    let unknown = Question::Unknown {
        fingerprint: print.clone(),
    };
    assert_eq!(question(away, None, &key, None), Some(unknown));
    // The key the player said yes to; then another one.
    let before = known("a:1", &key, None);
    assert_eq!(question(away, None, &key, Some(&before)), None);
    let before = known("a:1", &other, None);
    let changed = Question::Changed {
        fingerprint: print.clone(),
        before: "cdcd cdcd cdcd cdcd".into(),
    };
    assert_eq!(question(away, None, &key, Some(&before)), Some(changed));
    // It named a portal id when it was joined, and names none now: even with the same key.
    let vouched = known("a:1", &key, Some(ID));
    let changed = Question::Changed {
        fingerprint: print.clone(),
        before: print,
    };
    assert_eq!(question(away, None, &key, Some(&vouched)), Some(changed));
}

/// A server that answers `PUBLIC 1` with `reply`.
fn answering(reply: String) -> Fake {
    Fake::start(Arc::new(move |line: &str| {
        Some(if line == "PUBLIC 1" {
            reply.clone()
        } else {
            "ERROR frame".into()
        })
    }))
}

#[test]
fn a_look_reads_the_server_and_only_what_was_shown_is_joined() {
    // Something else that speaks QUIC there.
    let other = answering("HTTP/1.1 400 Bad Request".into());
    let error = look_at("127.0.0.1", other.address.port(), PATIENT, &[]).unwrap_err();
    assert!(error.contains("is not a ROME VI server"), "{error}");

    let info = json!({
        "name": "Living room", "protocol": "41", "mode": "free-roam", "players": 2,
        "capacity": 8, "password": false, "sign_in": true, "launcher": true,
        "public_key": "cd".repeat(32)
    });
    let encoded = STANDARD_NO_PAD.encode(info.to_string());
    let server = answering(format!("SERVER 1 {encoded}"));
    let port = server.address.port();
    let address = format!("127.0.0.1:{port}");
    let Found::Server {
        address: shown,
        name,
        players,
        question,
        ..
    } = look_at("127.0.0.1", port, PATIENT, &[]).unwrap()
    else {
        panic!("a server answered")
    };
    assert_eq!(shown, address);
    assert_eq!((name.as_str(), players, question), ("Living room", 2, None));
    let joined = chosen(&address, None).unwrap();
    assert_eq!(joined.address, address);
    assert_eq!(joined.key, None, "this PC goes by loopback trust");
    assert!(joined.id.starts_with("local-"));
    // Another address was never looked at.
    assert!(chosen("127.0.0.1:1", None).is_err());

    // One the player must be asked about is given for the fingerprint shown, and no other.
    if let Some(held) = HELD.lock().unwrap().as_mut() {
        held.question = Some(Question::Unknown {
            fingerprint: "abab abab abab abab".into(),
        });
    }
    assert!(chosen(&address, None).is_err());
    assert!(chosen(&address, Some("cdcd cdcd cdcd cdcd")).is_err());
    assert!(chosen(&address, Some("abab abab abab abab")).is_ok());
}

#[test]
fn what_went_wrong_says_what_to_look_at() {
    let said = |ip: &str, failure: Failure| {
        let at: SocketAddr = format!("{ip}:46060").parse().unwrap();
        why_not(at, &failure, &at.to_string(), CONNECT_TIMEOUT)
    };
    let error = said("127.0.0.1", Failure::TimedOut);
    assert!(error.contains("on this PC"), "{error}");
    let error = said("192.168.1.20", Failure::TimedOut);
    assert!(error.contains("firewall"), "{error}");
    assert!(error.contains("within 5 seconds"), "{error}");
    let error = said("203.0.113.7", Failure::TimedOut);
    assert!(error.contains("not open to the internet"), "{error}");
    let error = said("203.0.113.7", Failure::Version);
    assert!(error.contains("newer launcher"), "{error}");
    let error = look_at("no-such-host.invalid", 46060, PATIENT, &[]).unwrap_err();
    assert!(error.contains("could not be found"), "{error}");
}

#[test]
fn the_last_addresses_are_kept_newest_first_and_once() {
    let mut all = Vec::new();
    for n in 0..=KEPT {
        all = with(all, known(&format!("host-{n}:46060"), "ab", None));
    }
    assert_eq!(all.len(), KEPT);
    assert_eq!(all[0].address, format!("host-{KEPT}:46060"));
    all = with(all, known("host-3:46060", "cd", Some(ID)));
    assert_eq!(all.len(), KEPT);
    assert_eq!(all[0], known("host-3:46060", "cd", Some(ID)));

    let folder = std::env::temp_dir().join(format!("romevi-direct-{}", std::process::id()));
    let path = folder.join(FILE);
    assert!(kept(&path).is_empty());
    write(&path, &all);
    assert_eq!(kept(&path), all);
    std::fs::write(&path, "not json").unwrap();
    assert!(kept(&path).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}
