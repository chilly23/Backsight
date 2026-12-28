//! What the app does with Android on the other side of the queue.

mod common;

use std::sync::atomic::Ordering;

use backsight::core::engine::MINUTE;
use backsight::core::models::*;
use backsight::state::*;
use common::*;
use serde_json::{Value, json};

#[test]
fn a_tail_raises_one_alarm_and_is_saved_at_once() {
    let mut p = Phone::ready();
    p.app.start_watching();
    p.run();
    assert!(p.app.hello.running);
    p.walk(25);
    let alerts = p.did("alert");
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0]["title"], "You’ve got a tail");
    let body = alerts[0]["body"].as_str().unwrap();
    assert!(body.starts_with("Galaxy A54: 20 minutes, "), "{body}");
    assert_eq!(p.did("setStatus").last().unwrap()["body"], "1 device moving with you");
    let saved: Value = serde_json::from_slice(p.vault.as_ref().unwrap()).unwrap();
    assert!(saved["engine"]["devices"][0]["alert"].as_i64().unwrap() > 0);

    // The next start picks up where this one ended.
    let again = Phone::new(p.vault.clone());
    assert_eq!(again.app.phase, Phase::Ready);
    assert_eq!(again.app.engine.devices.len(), 1);
}

#[test]
fn a_file_written_by_the_flutter_version_opens() {
    let flutter = json!({"version": 1,
        "settings": {"accepted": true, "lock": false, "hide": false, "number": null, "contacts": [{"name": "Asha", "number": "98"}]},
        "sensitivity": "high", "days": 30, "started": 5,
        "engine": {"devices": [{"key": "b1", "id": "AA:BB", "radio": "bluetooth", "first": 1, "last": 2,
            "kind": "accessPoint", "maker": null, "name": null, "label": null, "sig": "", "chg": false, "away": false,
            "since": 1, "n": 0, "rssi": -60, "freq": null, "sec": null, "rel": "friend", "quiet": 0, "alert": 0,
            "s": [[0, -60, 1]]}],
            "places": [{"id": 1, "lat": 1.5, "lon": 2, "net": ["x"], "safe": false, "name": null, "last": 2}],
            "path": [[1, 1.5, 2, 10]], "watched": [[0, 0, 1]], "place": 1, "nextPlace": 2, "nextKey": 2}});
    let p = Phone::new(Some(flutter.to_string().into()));
    assert_eq!(p.app.phase, Phase::Ready);
    assert_eq!(p.app.engine.sensitivity, Sensitivity::High);
    assert_eq!(p.app.settings.contacts.len(), 1);
}

#[test]
fn records_that_will_not_open_are_never_overwritten() {
    let mut p = Phone::new(Some(b"garbage".to_vec()));
    assert_eq!(p.app.phase, Phase::Damaged);
    p.app.tick();
    p.app.save();
    p.app.hidden(0);
    p.run();
    assert!(p.did("saveVault").is_empty());
    assert_eq!(p.vault.as_deref(), Some(b"garbage".as_slice()));
    p.app.erase_all();
    p.run();
    assert_eq!((p.app.phase, p.did("wipeVault").len()), (Phase::Welcome, 1));
    // The first tick may write a blank file, but nothing of the old one.
    if let Some(v) = &p.vault {
        let v: Value = serde_json::from_slice(v).unwrap();
        assert_eq!((&v["engine"]["devices"], &v["settings"]["accepted"]), (&json!([]), &json!(false)));
    }
}

#[test]
fn erasing_leaves_nothing_behind() {
    let mut p = Phone::ready();
    p.walk(2);
    p.app.save();
    p.app.erase_all();
    // Reports still coming in must not bring anything back.
    p.app.save();
    p.run();
    assert_eq!(p.log.iter().filter(|c| c["do"] == "saveVault" || c["do"] == "wipeVault").last().unwrap()["do"], "wipeVault");
    assert!(p.app.engine.devices.is_empty() && p.vault.is_none());
    assert_eq!(p.app.phase, Phase::Welcome);
}

#[test]
fn the_lock_closes_after_half_a_minute_and_opens_only_on_a_yes() {
    let mut p = Phone::ready();
    p.app.set_app_lock(true);
    p.run();
    assert!(p.app.settings.app_lock);
    p.app.hidden(1000);
    p.app.shown(20_000);
    assert_eq!(p.app.phase, Phase::Ready);
    p.app.hidden(30_000);
    p.app.lock_if_away(61_000);
    assert_eq!(p.app.phase, Phase::Locked);
    p.says = vec![("authenticate", true, json!(false))];
    p.app.unlock();
    p.run();
    assert_eq!((p.app.phase, p.app.lock_problem.is_none()), (Phase::Locked, true));
    p.says.push(("canAuthenticate", true, json!(false)));
    p.app.unlock();
    p.run();
    assert!(p.app.lock_problem.is_some());
    p.says.clear();
    p.app.unlock();
    p.run();
    assert_eq!(p.app.phase, Phase::Ready);
    assert_eq!(Phone::new(p.vault.clone()).app.phase, Phase::Locked);
}

#[test]
fn a_call_for_help_goes_out_or_says_why_not() {
    let mut p = Phone::ready();
    p.app.set_contacts(vec![Contact { name: "Asha".into(), number: "+9198".into() }]);
    p.says = vec![("locate", true, json!({"t": noon(), "lat": 12.5, "lon": 77.5, "acc": 12.0}))];
    p.app.text_position();
    p.run();
    let text = p.did("sms")[0];
    assert_eq!(text["numbers"], json!(["+9198"]));
    assert!(text["body"].as_str().unwrap().ends_with("?q=12.50000,77.50000"));

    // No position to be had, then no app for texts, then no calls.
    p.clock.fetch_add(48 * 60 * MINUTE, Ordering::Relaxed);
    p.says = vec![("locate", false, json!(null)), ("sms", false, json!(null)), ("dial", false, json!("112"))];
    p.app.text_position();
    p.run();
    assert_eq!(p.did("sms")[1]["body"], "Someone is following me. Call me now.");
    assert_eq!(p.app.outbound.as_deref(), Some("This phone has no app for texts."));
    p.app.call("112");
    p.run();
    assert!(p.app.outbound.as_deref().unwrap().ends_with("call 112."));
}

#[test]
fn blocking_a_device_that_was_dropped_still_counts() {
    let mut p = Phone::ready();
    p.walk(1);
    let held = p.app.engine.devices.values().next().unwrap().clone();
    p.app.forget(&held);
    p.app.set_relation(&held, Relation::Blocked);
    p.run();
    p.walk(1);
    assert_eq!(p.did("alert").last().unwrap()["title"], "Galaxy A54 is back");
}

#[test]
fn a_failed_save_is_reported_and_tried_again() {
    let mut p = Phone::ready();
    p.says = vec![("saveVault", false, json!(null))];
    p.app.save();
    p.app.save();
    p.run();
    assert_eq!(p.app.problem.as_deref(), Some("Couldn’t save. Free up storage."));
    let before = p.did("saveVault").len();
    p.says.clear();
    p.clock.fetch_add(6 * MINUTE, Ordering::Relaxed);
    p.app.tick();
    p.run();
    assert_eq!(p.did("saveVault").len(), before + 1);
}

#[test]
fn location_going_off_is_announced() {
    let mut p = Phone::ready();
    let state = |location: bool| json!({"type": "state", "running": true, "bluetooth": true, "wifi": true, "location": location});
    p.event(state(true));
    p.event(state(false));
    assert_eq!(p.did("alert")[0]["title"], "Location is off");
    assert_eq!(p.did("setStatus").last().unwrap()["body"], "Location is off. Not scanning.");
    p.event(state(true));
    assert_eq!(p.did("cancelAlert").last().unwrap()["alert"], "radios");
}
