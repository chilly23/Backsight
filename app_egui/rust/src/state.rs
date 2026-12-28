//! What the app knows and does. Android is reached through a queue of
//! commands: each has a number, and its answer comes back with that number.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::core::emergency::{emergency_number_for, help_message};
use crate::core::engine::{DAY, Engine, Finding, GAP, Heard, MINUTE, Network};
use crate::core::lan::{Scan, WifiInfo};
use crate::core::models::*;
use crate::core::report::{build_report, count, evidence, iso_day};

const FRESH: i64 = 2 * MINUTE;
/// Out of sight for longer than this, the app locks.
const LOCK_AFTER: i64 = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Loading,
    Damaged,
    Welcome,
    Locked,
    Ready,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Granted,
    #[default]
    Denied,
    Blocked,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Permissions {
    pub location: Access,
    pub nearby: Access,
    pub notifications: Access,
}

impl Permissions {
    pub fn can_watch(&self) -> bool {
        self.location == Access::Granted && self.nearby == Access::Granted
    }
}

/// How things stand on the Android side when the core comes up.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hello {
    pub version: String,
    pub country: String,
    pub permissions: Permissions,
    pub running: bool,
    pub bluetooth: bool,
    pub wifi: bool,
    pub location: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub accepted: bool,
    #[serde(rename = "lock")]
    pub app_lock: bool,
    #[serde(rename = "hide")]
    pub hide_screen: bool,
    #[serde(rename = "number")]
    pub emergency_number: Option<String>,
    pub contacts: Vec<Contact>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Ble { t: i64, items: Vec<Heard> },
    Wifi { t: i64, items: Vec<Network> },
    Fix { t: i64, lat: f64, lon: f64, acc: f64 },
    State { running: bool, bluetooth: bool, wifi: bool, location: bool },
    Open { id: String },
    Stopped,
}

/// What a number stands for until its answer arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Load,
    Save,
    Wipe,
    Accept,
    StartAfterAsking,
    Start,
    Refresh,
    HandOver(&'static str),
    Call,
    Locate,
    Wifi,
    WifiThenScan,
    LockPossible,
    Lock(bool),
    Unlock,
    WhyLocked,
}

pub struct App {
    pub engine: Engine,
    pub settings: Settings,
    pub phase: Phase,
    pub hello: Hello,
    pub siren: bool,
    pub problem: Option<String>,
    /// Why the last call, text or report did not go out.
    pub outbound: Option<String>,
    /// Why the app will not unlock, if it is not the user's finger.
    pub lock_problem: Option<String>,
    pub erase_problem: Option<String>,
    pub locating: bool,
    pub started_at: i64,
    pub last_fix: Option<Fix>,
    /// Devices worth showing on the first screen, most serious first.
    pub findings: Vec<Finding>,
    /// Set when an alert was tapped. The shell shows the device and clears it.
    pub to_open: Option<String>,
    /// App lock was asked for on a phone without a screen lock.
    pub needs_screen_lock: bool,

    pub wifi: Option<WifiInfo>,
    pub scan: Option<Scan>,
    pub scan_starting: bool,
    pub scan_error: Option<&'static str>,

    clock: Box<dyn Fn() -> i64 + Send>,
    commands: Vec<Value>,
    blobs: HashMap<u32, Vec<u8>>,
    asked: HashMap<u32, Ask>,
    next_ask: u32,
    waiting: VecDeque<Event>,
    dirty: bool,
    saving: bool,
    save_again: bool,
    erasing: bool,
    urgent: bool,
    last_judged: i64,
    last_saved: i64,
    last_expired: i64,
    hidden_since: Option<i64>,
    status: String,
}

impl App {
    pub fn new(clock: impl Fn() -> i64 + Send + 'static) -> Self {
        Self {
            engine: Engine::default(),
            settings: Settings::default(),
            phase: Phase::Loading,
            hello: Hello::default(),
            siren: false,
            problem: None,
            outbound: None,
            lock_problem: None,
            erase_problem: None,
            locating: false,
            started_at: 0,
            last_fix: None,
            findings: Vec::new(),
            to_open: None,
            needs_screen_lock: false,
            wifi: None,
            scan: None,
            scan_starting: false,
            scan_error: None,
            clock: Box::new(clock),
            commands: Vec::new(),
            blobs: HashMap::new(),
            asked: HashMap::new(),
            next_ask: 1,
            waiting: VecDeque::new(),
            dirty: false,
            saving: false,
            save_again: false,
            erasing: false,
            urgent: false,
            last_judged: 0,
            last_saved: 0,
            last_expired: 0,
            hidden_since: None,
            status: String::new(),
        }
    }

    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    pub fn emergency_number(&self) -> String {
        match &self.settings.emergency_number {
            Some(n) => n.clone(),
            None => emergency_number_for(&self.hello.country).into(),
        }
    }

    // The Android side

    pub fn tell(&mut self, what: &str, mut args: Value) {
        args["do"] = what.into();
        self.commands.push(args);
    }

    fn ask(&mut self, what: &str, mut args: Value, ask: Ask) -> u32 {
        let id = self.next_ask;
        self.next_ask += 1;
        self.asked.insert(id, ask);
        args["id"] = id.into();
        self.tell(what, args);
        id
    }

    pub fn has_commands(&self) -> bool {
        !self.commands.is_empty()
    }

    pub fn take_commands(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.commands)
    }

    /// The bytes that go with a command, such as a file to save.
    pub fn take_blob(&mut self, id: u32) -> Option<Vec<u8>> {
        self.blobs.remove(&id)
    }

    pub fn begin(&mut self, hello: Hello) {
        self.hello = hello;
        self.load();
    }

    pub fn load(&mut self) {
        self.phase = Phase::Loading;
        self.ask("loadVault", json!({}), Ask::Load);
    }

    fn loaded(&mut self, bytes: Option<Vec<u8>>) {
        let read = match bytes {
            None => Ok(()),
            Some(b) => self.read_saved(&b),
        };
        if read.is_err() {
            // Never carry on with empty data: the next save would overwrite
            // evidence. Without records nothing is judged, so scanning on
            // would be a lie.
            self.phase = Phase::Damaged;
            self.waiting.clear();
            if self.hello.running {
                self.hello.running = false;
                self.tell("stop", json!({}));
                self.alert("vault", "Protection stopped", "Open Backsight. Your records won’t open.");
            }
            return;
        }
        self.open_up();
    }

    fn read_saved(&mut self, bytes: &[u8]) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Saved {
            settings: Settings,
            sensitivity: Sensitivity,
            days: i64,
            started: i64,
            engine: Value,
        }
        let saved: Saved = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        self.engine.restore(saved.engine)?;
        self.engine.sensitivity = saved.sensitivity;
        self.engine.retention_days = saved.days;
        self.settings = saved.settings;
        self.started_at = saved.started;
        Ok(())
    }

    fn open_up(&mut self) {
        self.tell("secureScreen", json!({"on": self.settings.hide_screen}));
        self.phase = match &self.settings {
            s if !s.accepted => Phase::Welcome,
            s if s.app_lock => Phase::Locked,
            _ => Phase::Ready,
        };
        while let Some(e) = self.waiting.pop_front() {
            self.on_event(e);
        }
        self.tick();
    }

    pub fn on_event(&mut self, e: Event) {
        match self.phase {
            Phase::Loading => {
                if self.waiting.len() >= 120 {
                    self.waiting.pop_front();
                }
                self.waiting.push_back(e);
                return;
            }
            Phase::Damaged => {
                if let Event::State { running, .. } = e {
                    self.hello.running = running;
                }
                return;
            }
            _ => {}
        }
        match e {
            Event::Ble { t, items } => {
                self.engine.on_bluetooth(t, &items);
                self.heard();
            }
            Event::Wifi { t, items } => {
                self.engine.on_wifi(t, &items);
                self.heard();
            }
            Event::Fix { t, lat, lon, acc } => {
                let fix = Fix::new(t, lat, lon, acc);
                self.engine.on_fix(fix);
                // A rough fix must not replace a good one that is still fresh.
                let worse =
                    |last: Fix| fix.acc > 100.0 && fix.acc > last.acc && (fix.t - last.t).abs() < FRESH;
                if !self.last_fix.is_some_and(worse) {
                    self.last_fix = Some(fix);
                }
                self.dirty = true;
            }
            Event::State { running, bluetooth, wifi, location } => {
                let had_location = self.hello.location;
                self.hello.running = running;
                self.hello.bluetooth = bluetooth;
                self.hello.wifi = wifi;
                self.hello.location = location;
                if running && had_location && !location {
                    self.alert("radios", "Location is off", "Backsight can’t scan until you turn it on.");
                } else if !had_location && (location || !running) {
                    self.cancel_alert("radios");
                }
                self.judge();
            }
            Event::Open { id } => self.to_open = Some(id),
            Event::Stopped => {
                self.hello.running = false;
                self.save();
            }
        }
    }

    fn heard(&mut self) {
        self.dirty = true;
        self.follow_clock();
        if self.now() - self.last_judged >= 4000 {
            self.judge();
        }
        self.save_alerts();
    }

    /// After the clock is set back these would otherwise wait for the old time.
    fn follow_clock(&mut self) {
        let t = self.now();
        if self.last_judged > t {
            self.last_judged = 0;
        }
        if self.last_saved > t {
            self.last_saved = 0;
        }
        self.last_expired = self.last_expired.min(t);
    }

    /// An alert is evidence, so it does not wait for the next routine save.
    fn save_alerts(&mut self) {
        if std::mem::take(&mut self.urgent) {
            self.save();
        }
    }

    fn alert(&mut self, id: &str, title: &str, body: &str) {
        self.tell("alert", json!({"alert": id, "title": title, "body": body}));
    }

    fn cancel_alert(&mut self, id: &str) {
        self.tell("cancelAlert", json!({"alert": id}));
    }

    fn judge(&mut self) {
        let t = self.now();
        self.last_judged = t;
        let mut found: Vec<Finding> = self
            .engine
            .devices
            .values()
            .filter(|d| t - d.last <= GAP)
            .map(|d| self.engine.judge(d, t))
            .filter(|f| f.level != Level::Clear)
            .collect();
        for f in &found {
            self.maybe_alert(f, t);
        }
        found.sort_by_key(|f| std::cmp::Reverse((f.level, f.minutes)));
        self.findings = found;
        if !self.hello.running {
            return;
        }
        let worst = self.findings.iter().filter(|f| f.level >= Level::Following).count();
        let status = if !self.hello.location {
            "Location is off. Not scanning.".into()
        } else if worst > 0 {
            format!("{} moving with you", count(worst, "device"))
        } else if !self.hello.bluetooth {
            "Bluetooth is off. Phones and trackers are missed.".into()
        } else {
            "No tail found".to_owned()
        };
        if status != self.status {
            self.tell("setStatus", json!({"title": "Backsight is on", "body": status}));
            self.status = status;
        }
    }

    fn maybe_alert(&mut self, f: &Finding, t: i64) {
        let Some(d) = self.engine.devices.get_mut(&f.device) else { return };
        if f.level == Level::Watch || t < d.quiet_until {
            return;
        }
        let pause = if f.level == Level::Blocked { 10 } else { 30 };
        if t - d.alerted_at < pause * MINUTE {
            return;
        }
        d.alerted_at = t;
        let (key, title) = (d.key.clone(), d.title());
        self.dirty = true;
        self.urgent = true;
        if f.level == Level::Blocked {
            self.alert(&key, &format!("{title} is back"), "You blocked it. It’s near you now.");
        } else {
            self.alert(&key, "You’ve got a tail", &format!("{title}: {}.", evidence(f)));
        }
    }

    /// Every fifteen seconds, whether or not the app is on screen.
    pub fn tick(&mut self) {
        if matches!(self.phase, Phase::Damaged | Phase::Loading) {
            return;
        }
        self.follow_clock();
        let t = self.now();
        self.judge();
        self.save_alerts();
        if t - self.last_expired > 60 * MINUTE {
            self.last_expired = t;
            self.engine.expire(t);
            self.dirty = true;
        }
        // Each save rewrites the whole file. A crash costs five minutes at
        // most, which is less than the gap that would break up a stretch.
        if self.dirty && t - self.last_saved > 5 * MINUTE {
            self.save();
        }
    }

    // Saving. Never two writes at once.

    pub fn save(&mut self) {
        if matches!(self.phase, Phase::Damaged | Phase::Loading) || self.erasing {
            return;
        }
        if self.saving {
            self.save_again = true;
            return;
        }
        self.saving = true;
        self.dirty = false;
        self.last_saved = self.now();
        let bytes = serde_json::to_vec(&self.snapshot()).expect("plain data");
        let id = self.ask("saveVault", json!({}), Ask::Save);
        self.blobs.insert(id, bytes);
    }

    fn snapshot(&self) -> Value {
        json!({
            "version": 1,
            "settings": self.settings,
            "sensitivity": self.engine.sensitivity,
            "days": self.engine.retention_days,
            "started": self.started_at,
            "engine": self.engine.to_json(),
        })
    }

    fn changed(&mut self) {
        self.judge();
        self.urgent = false;
        self.save();
    }

    pub fn on_reply(&mut self, id: u32, ok: bool, body: Option<Vec<u8>>) {
        let Some(ask) = self.asked.remove(&id) else { return };
        self.blobs.remove(&id);
        if ask == Ask::Load {
            // A failure to read is not the same as having nothing saved.
            self.loaded(if ok { body } else { Some(Vec::new()) });
            return;
        }
        let value: Value = body.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let yes = ok && value == Value::Bool(true);
        match ask {
            Ask::Load => {}
            Ask::Save => {
                self.saving = false;
                if !ok {
                    self.dirty = true;
                    self.problem = Some("Couldn’t save. Free up storage.".into());
                }
                if std::mem::take(&mut self.save_again) {
                    self.save();
                }
            }
            Ask::Wipe => self.wiped(ok),
            Ask::Accept => {
                self.read_permissions(value);
                self.accept();
            }
            Ask::Refresh => self.read_permissions(value),
            Ask::StartAfterAsking => {
                self.read_permissions(value);
                self.start_if_allowed();
            }
            Ask::Start => {
                self.problem = match value.get("error").and_then(Value::as_str) {
                    Some(e) => Some(e.to_owned()),
                    None if !ok => Some("Watching could not start".into()),
                    None => None,
                };
                if self.problem.is_none() {
                    self.hello.running = true;
                    self.status.clear();
                    self.started_at = self.now();
                }
                self.changed();
            }
            Ask::HandOver(failed) => {
                if !ok {
                    self.outbound = Some(failed.into());
                }
            }
            Ask::Call => {
                if !ok {
                    let number = value.as_str().unwrap_or_default();
                    self.outbound =
                        Some(format!("This phone can’t make calls. Use another one to call {number}."));
                }
            }
            Ask::Locate => {
                self.locating = false;
                let fix = serde_json::from_value::<Fixed>(value).ok().map(|f| Fix::new(f.t, f.lat, f.lon, f.acc));
                if let Some(fix) = fix {
                    let now = self.now();
                    let recent = self.last_known().is_some_and(|l| now - l.t < 30 * MINUTE);
                    if !(fix.acc > 500.0 && recent) {
                        self.last_fix = Some(fix);
                    }
                }
                // The text matters more than the position. It goes out either way.
                self.write_text();
            }
            Ask::Wifi => self.wifi = Some(serde_json::from_value(value).unwrap_or_default()),
            Ask::WifiThenScan => {
                self.scan_starting = false;
                let wifi: WifiInfo = serde_json::from_value(value).unwrap_or_default();
                if wifi.vpn {
                    self.scan_error = Some("Turn off your VPN first. The scan would go through it.");
                } else if let (true, Some(ip)) = (wifi.connected, &wifi.ip) {
                    self.scan = Some(Scan::start(ip, wifi.prefix));
                }
                self.wifi = Some(wifi);
            }
            Ask::LockPossible => {
                if yes {
                    self.ask("authenticate", json!({"reason": "Turn on app lock"}), Ask::Lock(true));
                } else {
                    self.needs_screen_lock = true;
                }
            }
            Ask::Lock(on) => {
                if yes {
                    self.settings.app_lock = on;
                    self.changed();
                }
            }
            Ask::Unlock => {
                if yes {
                    self.lock_problem = None;
                    if self.phase == Phase::Locked {
                        self.phase = Phase::Ready;
                    }
                } else {
                    self.ask("canAuthenticate", json!({}), Ask::WhyLocked);
                }
            }
            Ask::WhyLocked => {
                self.lock_problem = (!yes)
                    .then(|| "This phone has no screen lock any more. Set one to open Backsight.".into());
            }
        }
    }

    fn read_permissions(&mut self, value: Value) {
        if let Ok(p) = serde_json::from_value(value) {
            self.hello.permissions = p;
        }
    }

    // What the screens can do

    pub fn accept(&mut self) {
        self.settings.accepted = true;
        self.phase = Phase::Ready;
        self.changed();
    }

    pub fn agree(&mut self) {
        self.ask("requestPermissions", json!({}), Ask::Accept);
    }

    pub fn open_settings(&mut self, page: &str) {
        self.tell("openSettings", json!({"page": page}));
    }

    pub fn start_watching(&mut self) {
        self.problem = None;
        let p = &self.hello.permissions;
        if p.can_watch() && p.notifications == Access::Granted {
            self.start_if_allowed();
        } else {
            self.ask("requestPermissions", json!({}), Ask::StartAfterAsking);
        }
    }

    fn start_if_allowed(&mut self) {
        if self.hello.permissions.can_watch() {
            self.ask("start", json!({}), Ask::Start);
        } else {
            self.problem = Some("Allow location and nearby devices. It can’t run without them.".into());
        }
    }

    pub fn stop_watching(&mut self) {
        self.tell("stop", json!({}));
        self.hello.running = false;
        self.changed();
    }

    /// A screen can hold a record that has been trimmed or joined meanwhile, so
    /// the choice goes to the live one.
    fn decide(&mut self, d: &Device, change: impl FnOnce(&mut Device)) {
        let live = self.engine.keep(d).and_then(|n| self.engine.devices.get_mut(&n));
        if let Some(live) = live {
            change(live);
            let key = live.key.clone();
            self.cancel_alert(&key);
            if key != d.key {
                self.cancel_alert(&d.key);
            }
        }
        self.changed();
    }

    pub fn set_relation(&mut self, d: &Device, r: Relation) {
        self.decide(d, |x| {
            x.relation = r;
            x.alerted_at = 0;
            x.quiet_until = 0;
        });
    }

    pub fn quiet(&mut self, d: &Device) {
        let until = self.now() + 60 * MINUTE;
        self.decide(d, |x| x.quiet_until = until);
    }

    pub fn rename(&mut self, d: &Device, label: &str) {
        let label = label.trim();
        if let Some(x) = self.engine.keep(d).and_then(|n| self.engine.devices.get_mut(&n)) {
            x.label = (!label.is_empty()).then(|| label.to_owned());
        }
        self.changed();
    }

    pub fn forget(&mut self, d: &Device) {
        self.cancel_alert(&d.key);
        if let Some(n) = self.engine.find(d) {
            let key = self.engine.devices[&n].key.clone();
            self.cancel_alert(&key);
            self.engine.forget(n);
        }
        self.changed();
    }

    pub fn set_safe(&mut self, place: u32, name: Option<String>) {
        if let Some(p) = self.engine.places.get_mut(&place) {
            p.safe = name.is_some();
            p.name = name;
        }
        self.changed();
    }

    pub fn set_sensitivity(&mut self, s: Sensitivity) {
        self.engine.sensitivity = s;
        self.changed();
    }

    pub fn set_retention(&mut self, days: i64) {
        self.engine.retention_days = days;
        self.engine.expire(self.now());
        self.changed();
    }

    pub fn set_contacts(&mut self, contacts: Vec<Contact>) {
        self.settings.contacts = contacts;
        self.changed();
    }

    pub fn set_emergency_number(&mut self, number: Option<String>) {
        self.settings.emergency_number = number;
        self.changed();
    }

    pub fn set_app_lock(&mut self, on: bool) {
        if on {
            self.ask("canAuthenticate", json!({}), Ask::LockPossible);
        } else {
            self.ask("authenticate", json!({"reason": "Turn off app lock"}), Ask::Lock(false));
        }
    }

    pub fn set_hide_screen(&mut self, on: bool) {
        self.tell("secureScreen", json!({"on": on}));
        self.settings.hide_screen = on;
        self.changed();
    }

    pub fn unlock(&mut self) {
        self.ask("authenticate", json!({"reason": "Unlock Backsight"}), Ask::Unlock);
    }

    pub fn set_siren(&mut self, on: bool) {
        self.tell("siren", json!({"on": on}));
        self.siren = on;
    }

    /// The best position there is, if it is less than a day old.
    pub fn last_known(&self) -> Option<Fix> {
        let walked = self.engine.path.last().copied();
        let best = self.last_fix.into_iter().chain(walked).max_by_key(|f| f.t)?;
        ((self.now() - best.t).abs() < DAY).then_some(best)
    }

    pub fn position_is_fresh(&self) -> bool {
        self.last_fix.is_some_and(|f| (self.now() - f.t).abs() <= FRESH)
    }

    pub fn text_position(&mut self) {
        if self.locating {
            return;
        }
        if self.position_is_fresh() {
            self.write_text();
        } else {
            self.locating = true;
            self.ask("locate", json!({}), Ask::Locate);
        }
    }

    fn write_text(&mut self) {
        let numbers: Vec<&str> = self.settings.contacts.iter().map(|c| c.number.as_str()).collect();
        let args = json!({"numbers": numbers, "body": help_message(self.last_known(), self.now())});
        self.hand_over("sms", args, "This phone has no app for texts.");
    }

    /// Hands something to another app and says so if there is none. An SOS
    /// button that does nothing would be worse than none.
    fn hand_over(&mut self, what: &str, args: Value, failed: &'static str) -> u32 {
        self.outbound = None;
        self.ask(what, args, Ask::HandOver(failed))
    }

    pub fn call(&mut self, number: &str) {
        self.outbound = None;
        self.ask("dial", json!({"number": number}), Ask::Call);
    }

    pub fn send_report(&mut self, d: &Device) {
        let text = build_report(&self.engine, d, self.now());
        let args = json!({"subject": "Backsight sighting report", "text": text});
        self.hand_over("share", args, "No app on this phone can take the report.");
    }

    /// Everything held, as one readable file.
    pub fn export_all(&mut self) {
        let bytes = serde_json::to_vec_pretty(&self.snapshot()).expect("plain data");
        let name = format!("backsight-{}.json", iso_day(self.now()));
        let id = self.hand_over("exportFile", json!({"name": name}), "The file couldn’t be saved.");
        self.blobs.insert(id, bytes);
    }

    pub fn look_at_wifi(&mut self) {
        if !self.asked.values().any(|a| matches!(a, Ask::Wifi | Ask::WifiThenScan)) {
            self.ask("wifiInfo", json!({}), Ask::Wifi);
        }
    }

    pub fn start_scan(&mut self) {
        self.scan = None;
        self.scan_error = None;
        self.scan_starting = true;
        // Read again: the phone may have moved to another network since.
        self.ask("wifiInfo", json!({}), Ask::WifiThenScan);
    }

    /// Leaving the screen ends the scan and forgets what it found.
    pub fn leave_network(&mut self) {
        self.wifi = None;
        self.scan = None;
        self.scan_error = None;
        self.scan_starting = false;
    }

    pub fn erase_all(&mut self) {
        if self.erasing {
            return;
        }
        // From here nothing may be saved, or the old records would come back. A
        // save on its way is written before the wipe: both use one queue.
        self.erasing = true;
        self.erase_problem = None;
        self.hello.running = false;
        self.tell("stop", json!({}));
        self.ask("wipeVault", json!({}), Ask::Wipe);
    }

    fn wiped(&mut self, ok: bool) {
        self.erasing = false;
        if !ok {
            self.erase_problem = Some("Couldn’t erase everything. Try again.".into());
            return;
        }
        self.engine.clear();
        self.engine.sensitivity = Sensitivity::Balanced;
        self.engine.retention_days = 7;
        self.settings = Settings::default();
        self.findings.clear();
        self.last_fix = None;
        self.problem = None;
        self.outbound = None;
        self.started_at = 0;
        self.dirty = false;
        self.urgent = false;
        self.save_again = false;
        self.open_up();
    }

    // On and off the screen. `at` is time since the phone started, which goes
    // on in standby and cannot be set back to slip past the lock.

    pub fn hidden(&mut self, at: i64) {
        if self.phase == Phase::Ready {
            self.hidden_since = Some(at);
        }
        if matches!(self.phase, Phase::Ready | Phase::Locked) {
            self.save();
        }
    }

    pub fn shown(&mut self, at: i64) {
        self.lock_if_away(at);
        self.hidden_since = None;
        self.lock_problem = None;
        if !matches!(self.phase, Phase::Loading | Phase::Damaged) {
            self.ask("permissions", json!({}), Ask::Refresh);
        }
    }

    pub fn lock_if_away(&mut self, at: i64) {
        let away = self.hidden_since.is_some_and(|since| at - since >= LOCK_AFTER);
        if away && self.phase == Phase::Ready && self.settings.app_lock {
            self.phase = Phase::Locked;
        }
    }
}

#[derive(Deserialize)]
struct Fixed {
    t: i64,
    lat: f64,
    lon: f64,
    acc: f64,
}
