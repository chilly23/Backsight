#![allow(dead_code)]

use backsight::core::engine::{Heard, Network};
use backsight::core::report::{clock, day};
use backsight::state::*;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

/// 27 December 2026, 14:00 local time.
pub fn noon() -> i64 {
    let utc = 1_798_380_000_000; // The same reading in UTC.
    (-56..=56)
        .map(|quarter| utc + quarter * 15 * 60_000)
        .find(|t| day(*t) == "27 Dec 2026" && clock(*t) == "14:00")
        .expect("a time zone")
}

pub fn ble(id: &str) -> Heard {
    Heard { id: id.into(), rssi: -60, addr_type: Some("static".into()), ..Heard::default() }
}

pub fn ap(bssid: &str, ssid: &str) -> Network {
    Network {
        bssid: bssid.into(),
        ssid: Some(ssid.into()),
        rssi: -60,
        freq: Some(2437),
        security: Some("WPA2".into()),
    }
}

/// Android as far as the app can tell: carries out commands and answers.
pub struct Phone {
    pub app: App,
    pub clock: Arc<AtomicI64>,
    pub vault: Option<Vec<u8>>,
    pub log: Vec<Value>,
    /// Answers to give; anything not listed gets a plain yes.
    pub says: Vec<(&'static str, bool, Value)>,
}

impl Phone {
    pub fn new(vault: Option<Vec<u8>>) -> Self {
        let clock = Arc::new(AtomicI64::new(noon()));
        let c = clock.clone();
        let mut p =
            Self { app: App::new(move || c.load(Ordering::Relaxed)), clock, vault, log: vec![], says: vec![] };
        p.app.begin(hello());
        p.run();
        p
    }

    pub fn ready() -> Self {
        let mut p = Self::new(None);
        p.app.accept();
        p.run();
        p
    }

    pub fn run(&mut self) {
        while self.app.has_commands() {
            for c in self.app.take_commands() {
                let what = c["do"].as_str().unwrap().to_owned();
                let said = self.says.iter().find(|s| s.0 == what).cloned();
                if let Some(id) = c["id"].as_u64().map(|i| i as u32) {
                    let (mut ok, mut body) = (true, Some(b"true".to_vec()));
                    match what.as_str() {
                        "loadVault" => body = self.vault.clone(),
                        "saveVault" => self.vault = self.app.take_blob(id),
                        "wipeVault" => self.vault = None,
                        "permissions" | "requestPermissions" => {
                            body = Some(granted().to_string().into());
                        }
                        "start" => body = Some(b"{\"error\":null}".to_vec()),
                        _ => {}
                    }
                    if let Some((_, o, b)) = said {
                        (ok, body) = (o, Some(b.to_string().into()));
                    }
                    self.app.on_reply(id, ok, body);
                }
                self.log.push(c);
            }
        }
    }

    pub fn did(&self, what: &str) -> Vec<&Value> {
        self.log.iter().filter(|c| c["do"] == what).collect()
    }

    pub fn event(&mut self, e: Value) {
        self.app.on_event(serde_json::from_value(e).unwrap());
        self.run();
    }

    /// Walks north with one device along, and lets the clock follow.
    pub fn walk(&mut self, minutes: i64) {
        for s in (0..minutes * 60).step_by(10) {
            let t = self.clock.fetch_add(10_000, Ordering::Relaxed) + 10_000;
            let lat = 12.97 + 80.0 * s as f64 / 60.0 / 111_195.0;
            self.event(json!({"type": "fix", "t": t, "lat": lat, "lon": 77.59, "acc": 10}));
            let item = json!({"id": "C0:00:00:00:00:01", "rssi": -60, "addrType": "static", "name": "Galaxy A54",
                "company": null, "mfr": null, "services": [], "serviceData": {}, "tx": null, "connectable": true});
            self.event(json!({"type": "ble", "t": t, "items": [item]}));
        }
    }
}

pub fn granted() -> Value {
    json!({"location": "granted", "nearby": "granted", "notifications": "granted"})
}

pub fn hello() -> Hello {
    serde_json::from_value(json!({"version": "1.0.0", "country": "IN", "permissions": granted(),
        "running": false, "bluetooth": true, "wifi": true, "location": true}))
    .unwrap()
}
