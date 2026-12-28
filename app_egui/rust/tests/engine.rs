//! The same journeys as the Flutter version's tests, so both are held to the
//! same rules.

mod common;

use std::collections::BTreeMap;

use backsight::core::classify::*;
use backsight::core::emergency::*;
use backsight::core::engine::*;
use backsight::core::lan::addresses_around;
use backsight::core::models::*;
use backsight::core::report::build_report;
use common::*;

fn play(e: &mut Engine, from: i64, minutes: i64, pace: f64, start_metres: f64, heard: impl Fn(i64) -> Vec<Heard>) -> i64 {
    for s in (0..minutes * 60).step_by(10) {
        let t = from + s * 1000;
        e.on_fix(Fix::new(t, 12.97 + (start_metres + pace * s as f64 / 60.0) / 111_195.0, 77.59, 10.0));
        e.on_bluetooth(t, &heard(s / 60));
    }
    from + minutes * MINUTE
}

fn walk(e: &mut Engine, minutes: i64, heard: impl Fn(i64) -> Vec<Heard>) -> i64 {
    play(e, noon(), minutes, 80.0, 0.0, heard)
}

fn judge(e: &Engine, id: &str, now: i64) -> Finding {
    e.judge(e.devices.values().find(|d| d.radio_id == id).expect("heard"), now)
}

const ONE: &str = "C0:00:00:00:00:01";
const TWO: &str = "C0:00:00:00:00:02";

#[test]
fn a_device_that_walks_along_is_reported() {
    let mut e = Engine::default();
    let now = walk(&mut e, 25, |_| vec![ble(ONE)]);
    let f = judge(&e, ONE, now);
    assert_eq!((f.level, f.minutes), (Level::Following, 24));
    assert!(f.places >= 3 && f.metres > 800);
}

#[test]
fn sitting_still_never_raises_an_alarm() {
    let mut e = Engine::default();
    let now = play(&mut e, noon(), 180, 0.0, 0.0, |_| vec![ble(ONE)]);
    assert_eq!(judge(&e, ONE, now).level, Level::Clear);
}

#[test]
fn passers_by_and_fixed_networks_stay_quiet() {
    let mut e = Engine::default();
    for m in 0..40 {
        let t = noon() + m * MINUTE;
        e.on_fix(Fix::new(t, 12.97 + 80.0 * m as f64 / 111_195.0, 77.59, 10.0));
        e.on_bluetooth(t, &[ble(&format!("C0:00:00:00:01:{m:02}"))]);
        e.on_wifi(t, &[ap(&format!("aa:00:00:00:00:{:02}", m / 4), "Cafe")]);
    }
    let now = noon() + 40 * MINUTE;
    assert!(e.devices.values().all(|d| e.judge(d, now).level == Level::Clear));
}

#[test]
fn trusted_devices_stay_quiet_and_blocked_ones_alarm_at_once() {
    let mut e = Engine::default();
    let now = walk(&mut e, 25, |_| vec![ble(ONE), ble(TWO)]);
    e.devices.values_mut().next().unwrap().relation = Relation::Friend;
    assert_eq!(judge(&e, ONE, now).level, Level::Clear);

    let mut still = Engine::default();
    let soon = play(&mut still, noon(), 1, 0.0, 0.0, |_| vec![ble(TWO)]);
    still.devices.values_mut().next().unwrap().relation = Relation::Blocked;
    assert_eq!(judge(&still, TWO, soon).level, Level::Blocked);
    assert_eq!(judge(&still, TWO, soon + 5 * MINUTE).level, Level::Clear);
}

#[test]
fn a_finding_ends_once_the_device_is_gone_and_safe_places_do_not_count() {
    let mut e = Engine::default();
    let now = walk(&mut e, 25, |_| vec![ble(ONE)]);
    assert_eq!(judge(&e, ONE, now + 11 * MINUTE).level, Level::Clear);
    e.places.values_mut().for_each(|p| p.safe = true);
    assert_eq!(judge(&e, ONE, now).level, Level::Clear);
}

#[test]
fn meeting_again_in_separate_places_is_reported() {
    let mut e = Engine::default();
    let mut t = noon();
    for i in 0..4 {
        play(&mut e, t, 4, 0.0, f64::from(i) * 900.0, |_| vec![ble(ONE)]);
        t += 60 * MINUTE;
    }
    assert_eq!(judge(&e, ONE, t - 56 * MINUTE).level, Level::Following);
}

fn phone(id: String) -> Heard {
    Heard {
        id,
        rssi: -60,
        addr_type: Some("resolvable".into()),
        company: Some(0x4c),
        mfr: Some("1005011c2a3b44".into()),
        ..Heard::default()
    }
}

#[test]
fn a_phone_is_followed_through_its_address_changes() {
    let mut e = Engine::default();
    let now = walk(&mut e, 40, |m| vec![phone(format!("5{}:00:00:00:00:01", m / 13))]);
    assert_eq!(e.devices.len(), 1);
    let d = e.devices.values().next().unwrap();
    assert_eq!(d.address_changes, 3);
    assert_eq!(e.judge(d, now).level, Level::Following);
}

#[test]
fn a_crowd_changing_addresses_together_is_not_joined_up() {
    let mut e = Engine::default();
    walk(&mut e, 20, |m| (1..=2).map(|i| phone(format!("5{}:00:00:00:00:0{i}", m / 13))).collect());
    assert_eq!(e.devices.len(), 4);
}

#[test]
fn without_position_a_change_of_networks_is_a_new_place() {
    let mut e = Engine::default();
    let hotspot = "de:00:00:00:00:01";
    let mut t = noon();
    for m in 0..30 {
        t = noon() + m * MINUTE;
        for half in 0..2 {
            let mut nets: Vec<_> = (0..6).map(|i| ap(&format!("aa:00:00:00:0{}:0{i}", m / 6), "Cafe")).collect();
            nets.push(ap(hotspot, "Ravi iPhone"));
            e.on_wifi(t + half * 30_000, &nets);
            e.on_bluetooth(t + half * 30_000, &[ble(ONE)]);
        }
    }
    assert_eq!(e.places.len(), 5);
    assert_eq!(judge(&e, ONE, t).level, Level::Following);
    assert_eq!(judge(&e, hotspot, t).level, Level::Following);
    // Going back is not somewhere new.
    let first: Vec<_> = (0..6).map(|n| ap(&format!("aa:00:00:00:00:0{n}"), "Cafe")).collect();
    for i in 1..4 {
        e.on_wifi(t + i * MINUTE, &first);
    }
    assert_eq!((e.places.len(), e.current_place_id()), (5, 1));
}

#[test]
fn coarse_positions_are_ignored() {
    let mut e = Engine::default();
    e.on_fix(Fix::new(noon(), 12.97, 77.59, 2000.0));
    assert!(e.places.is_empty());
}

#[test]
fn a_flood_of_addresses_does_not_push_out_a_follower() {
    let mut e = Engine::default();
    let now = walk(&mut e, 25, |_| vec![ble(ONE)]);
    for i in 0..6000 {
        e.on_bluetooth(now + i, &[ble(&format!("C1:{i:04x}"))]);
    }
    assert!(e.devices.len() <= MAX_DEVICES);
    assert_eq!(judge(&e, ONE, now).level, Level::Following);
}

#[test]
fn a_store_full_of_old_devices_does_not_hide_a_new_follower() {
    let mut e = Engine::default();
    let crowd: Vec<_> = (0..MAX_DEVICES).map(|i| ble(&format!("C2:{i:04x}"))).collect();
    for m in 0..5 {
        e.on_bluetooth(noon() - 2 * DAY + m * MINUTE, &crowd);
    }
    let now = walk(&mut e, 25, |m| {
        let others = (0..40).map(|i| ble(&format!("C3:{:04x}", m * 40 + i)));
        std::iter::once(ble(ONE)).chain(others).collect()
    });
    assert!(e.devices.len() <= MAX_DEVICES);
    assert_eq!(judge(&e, ONE, now).level, Level::Following);
}

#[test]
fn state_survives_saving_and_expires() {
    let mut e = Engine::default();
    let now = walk(&mut e, 25, |_| vec![Heard { name: Some("Buds".into()), ..ble(ONE) }, ble(TWO)]);
    e.devices.values_mut().last().unwrap().relation = Relation::Mine;
    let mut copy = Engine::default();
    copy.restore(serde_json::from_str(&e.to_json().to_string()).unwrap()).unwrap();
    assert_eq!(copy.to_json(), e.to_json());
    assert_eq!(judge(&copy, ONE, now).level, Level::Following);
    copy.expire(now + 8 * DAY);
    assert_eq!(copy.devices.len(), 1);
    assert_eq!(copy.devices.values().next().unwrap().relation, Relation::Mine);
    assert!(copy.path.is_empty());
}

fn data(id: &str, hex: &str) -> BTreeMap<String, String> {
    [(id.to_owned(), hex.to_owned())].into()
}

#[test]
fn advertisements_are_recognised() {
    let none = BTreeMap::new();
    let apple = |hex: &str| classify_bluetooth(None, Some(0x4c), Some(hex), &[], &none, None);
    let lost = apple(&format!("121910{}", "00".repeat(24)));
    assert_eq!((lost.kind, lost.maker.as_deref(), lost.away_from_owner), (Kind::Tracker, Some("AirTag"), true));
    assert!(!apple("12021000").away_from_owner);
    assert_eq!(apple("1005011c2a3b44").kind, Kind::Phone);
    let with = |id, hex| classify_bluetooth(None, None, None, &[], &data(id, hex), None);
    assert!(with("fd5a", "13aabb").away_from_owner);
    assert_eq!(with("feaa", "41ff").maker.as_deref(), Some("Google Find Hub"));
    assert_eq!(classify_bluetooth(Some("WH-1000XM5"), None, None, &[], &none, None).kind, Kind::Audio);
    assert_eq!(classify_wifi("Priya's iPhone"), Kind::Hotspot);
    assert_eq!(classify_wifi("Priya’s network"), Kind::Hotspot);
    assert_eq!(classify_wifi("70mai_A800"), Kind::Car);
    assert_eq!(classify_wifi("Airport Free"), Kind::AccessPoint);
}

#[test]
fn hostile_advertisements_do_no_harm() {
    let long = "f".repeat(511);
    for hex in ["", "1", "zz", "12", "12ff00", "1200", "1219", "é1", &long] {
        for id in ["fd5a", "feaa", "fcb2"] {
            classify_bluetooth(None, Some(0x4c), Some(hex), &[], &data(id, hex), None);
        }
    }
    let mut e = Engine::default();
    let name = format!("\u{202e}\u{7}{}", "A".repeat(300));
    e.on_bluetooth(noon(), &[Heard { name: Some(name), ..ble(ONE) }]);
    assert_eq!(e.devices.values().next().unwrap().name, Some("A".repeat(40)));
}

#[test]
fn the_network_scan_never_leaves_the_private_subnet() {
    for bad in ["8.8.8.8", "nonsense", "172.32.0.4"] {
        assert!(addresses_around(bad, Some(24)).is_empty());
    }
    let wide = addresses_around("10.1.2.3", Some(8));
    assert_eq!(wide.len(), 254);
    assert!(wide.iter().all(|a| a.octets()[..3] == [10, 1, 2]));
    assert_eq!(addresses_around("192.168.1.130", Some(26))[0].to_string(), "192.168.1.129");
}

#[test]
fn a_spot_found_by_its_networks_gets_no_twin_when_gps_arrives() {
    for known in [false, true] {
        let mut e = Engine::default();
        e.sensitivity = Sensitivity::High;
        if known {
            e.on_fix(Fix::new(noon() - 60 * MINUTE, 12.97, 77.59, 10.0));
        }
        let nets: Vec<_> = (0..4).map(|i| ap(&format!("aa:00:00:00:00:0{i}"), &format!("Office {i}"))).collect();
        for s in (0..40 * 60).step_by(30) {
            let t = noon() + s * 1000;
            e.on_wifi(t, &nets);
            e.on_bluetooth(t, &[ble(ONE)]);
            if s > 120 {
                e.on_fix(Fix::new(t, 12.97, 77.59, 20.0));
            }
        }
        assert_eq!(e.places.len(), 1);
        assert_eq!(judge(&e, ONE, noon() + 40 * MINUTE).level, Level::Clear);
    }
}

#[test]
fn a_choice_about_a_dropped_or_joined_device_is_not_lost() {
    let mut e = Engine::default();
    walk(&mut e, 1, |_| vec![ble(ONE)]);
    let (n, held) = e.devices.iter().next().map(|(n, d)| (*n, d.clone())).unwrap();
    e.forget(n);
    assert_eq!(e.find(&held), None);
    let kept = e.keep(&held).unwrap();
    e.devices.get_mut(&kept).unwrap().relation = Relation::Blocked;
    e.on_bluetooth(noon() + 2 * MINUTE, &[ble(ONE)]);
    assert_eq!(judge(&e, ONE, noon() + 2 * MINUTE).level, Level::Blocked);

    e.forget(n);
    e.on_bluetooth(noon() + 3 * MINUTE, &[ble(ONE)]);
    assert_eq!(e.keep(&held), e.devices.keys().next().copied());

    let mut e = Engine::default();
    walk(&mut e, 13, |_| vec![phone("50:00:00:00:00:01".into())]);
    e.on_bluetooth(noon() + 13 * MINUTE, &[phone("51:00:00:00:00:01".into())]);
    let fresh = e.devices.values().last().unwrap().clone();
    e.on_bluetooth(noon() + 13 * MINUTE + 10_000, &[phone("51:00:00:00:00:01".into())]);
    assert_eq!(e.devices.len(), 1);
    assert_eq!(e.find(&fresh), e.devices.keys().next().copied());
}

#[test]
fn setting_the_clock_back_does_not_hide_a_follower() {
    let mut e = Engine::default();
    let t = walk(&mut e, 15, |_| vec![ble(ONE)]);
    let now = play(&mut e, t - 60 * MINUTE, 10, 80.0, 1200.0, |_| vec![ble(ONE)]);
    let f = judge(&e, ONE, now);
    assert_eq!((f.level, f.minutes), (Level::Following, 24));
    assert!(e.devices[&f.device].sightings.is_sorted_by_key(|s| s.t));
}

#[test]
fn a_report_sent_days_later_still_tells_what_happened() {
    let mut e = Engine::default();
    walk(&mut e, 25, |_| vec![ble(ONE)]);
    let report = build_report(&e, e.devices.values().next().unwrap(), noon() + 2 * DAY);
    assert!(report.contains("Latest stretch together: 24 minutes, "), "{report}");
}

#[test]
fn the_help_text_is_honest_about_an_old_or_rough_position() {
    assert!(!help_message(None, noon()).contains("position"));
    let good = help_message(Some(Fix::new(noon(), 12.5, 77.5, 10.0)), noon() + MINUTE);
    assert!(good.contains("My position at 14:00: https"), "{good}");
    let old = help_message(Some(Fix::new(noon() - DAY, 12.5, 77.5, 640.0)), noon());
    assert!(old.contains("last known position, from 26 Dec, 14:00, within about 700 m: https"), "{old}");
}

#[test]
fn emergency_numbers() {
    assert_eq!(["IN", "US", ""].map(emergency_number_for), ["112", "911", "112"]);
}
