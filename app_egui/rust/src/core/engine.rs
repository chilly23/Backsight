use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::classify::{address_is_temporary, classify_bluetooth, classify_wifi};
use super::models::*;

pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 24 * 60 * MINUTE;
pub const PLACE_RADIUS: f64 = 250.0;
const WEAKEST: i32 = -92;
pub const MAX_DEVICES: usize = 1500;
const MAX_SIGHTINGS: usize = 240;
const MAX_PATH: usize = 4000;
/// Silence longer than this ends a stretch of travelling together.
pub const GAP: i64 = 10 * MINUTE;

/// Why a device was put at a level, in numbers the screens can show.
#[derive(Clone, Copy, Debug)]
pub struct Finding {
    /// The device's number in the store.
    pub device: u32,
    pub level: Level,
    pub minutes: i64,
    pub places: usize,
    pub metres: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heard {
    pub id: String,
    pub rssi: i32,
    pub addr_type: Option<String>,
    pub name: Option<String>,
    pub company: Option<i64>,
    pub mfr: Option<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub service_data: BTreeMap<String, String>,
    pub tx: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Network {
    pub bssid: String,
    pub ssid: Option<String>,
    pub rssi: i32,
    pub freq: Option<i32>,
    pub security: Option<String>,
}

/// Decides which devices are travelling with the user.
///
/// Time comes in with the events, so the whole thing can be replayed in a test.
pub struct Engine {
    pub sensitivity: Sensitivity,
    pub retention_days: i64,
    /// By number, which is also the order in which they first turned up.
    pub devices: BTreeMap<u32, Device>,
    by_radio: HashMap<String, u32>,
    pub places: BTreeMap<u32, Place>,
    pub path: Vec<Fix>,
    /// Minutes in which scanning was running, with the place at that time.
    pub watched: Vec<Sighting>,
    arrivals: Vec<u32>,
    /// Which record took over another when their addresses were joined.
    joined: HashMap<u32, u32>,
    place: u32,
    next_place: u32,
    next_key: u32,
    last_fix: i64,
    last_event: i64,
    strange_scans: u32,
}

#[derive(Serialize)]
struct Saved<'a> {
    devices: Vec<&'a Device>,
    places: Vec<&'a Place>,
    path: &'a [Fix],
    watched: &'a [Sighting],
    place: u32,
    #[serde(rename = "nextPlace")]
    next_place: u32,
    #[serde(rename = "nextKey")]
    next_key: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    devices: Vec<Device>,
    places: Vec<Place>,
    path: Vec<Fix>,
    watched: Vec<Sighting>,
    place: u32,
    next_place: u32,
    next_key: u32,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            sensitivity: Sensitivity::Balanced,
            retention_days: 7,
            devices: BTreeMap::new(),
            by_radio: HashMap::new(),
            places: BTreeMap::new(),
            path: Vec::new(),
            watched: Vec::new(),
            arrivals: Vec::new(),
            joined: HashMap::new(),
            place: 0,
            next_place: 1,
            next_key: 1,
            last_fix: 0,
            last_event: 0,
            strange_scans: 0,
        }
    }
}

impl Engine {
    pub fn current_place_id(&self) -> u32 {
        self.place
    }

    pub fn device_by_key(&self, key: &str) -> Option<&Device> {
        self.devices.get(&number_of(key)?).filter(|d| d.key == key)
    }

    /// The live record for a device a screen may have been holding for a while.
    pub fn find(&self, d: &Device) -> Option<u32> {
        let end = self.end(d.number()?);
        if self.devices.contains_key(&end) {
            return Some(end);
        }
        self.by_radio.get(&d.radio_id).copied()
    }

    /// The same, but puts the record back if it has been dropped since. What
    /// the user decides about a device must not be lost.
    pub fn keep(&mut self, d: &Device) -> Option<u32> {
        if let Some(live) = self.find(d) {
            return Some(live);
        }
        let n = d.number()?;
        self.by_radio.insert(d.radio_id.clone(), n);
        self.devices.insert(n, d.clone());
        Some(n)
    }

    fn end(&self, mut n: u32) -> u32 {
        while let Some(&next) = self.joined.get(&n) {
            n = next;
        }
        n
    }

    // Input

    pub fn on_fix(&mut self, fix: Fix) {
        self.follow_clock(fix.t);
        // A coarse position would jump between places that do not exist.
        if fix.acc > 100.0 {
            return;
        }
        self.last_fix = fix.t;
        let at = (fix.lat, fix.lon);
        let moved = self
            .path
            .last()
            .is_none_or(|p| fix.t - p.t >= MINUTE && metres_between((p.lat, p.lon), at) > 30.0);
        if moved {
            self.path.push(fix);
            if self.path.len() > MAX_PATH {
                self.path.drain(..self.path.len() - MAX_PATH);
            }
        }

        if let Some(here) = self.places.get_mut(&self.place)
            && let Some(centre) = here.at()
            // A margin stops the edge between two places from flickering.
            && metres_between(centre, at) <= PLACE_RADIUS * 1.2
        {
            here.last = fix.t;
            return;
        }
        let mut nearest = None;
        let mut best = PLACE_RADIUS;
        for p in self.places.values() {
            let Some(centre) = p.at() else { continue };
            let d = metres_between(centre, at);
            if d <= best {
                nearest = Some(p.id);
                best = d;
            }
        }
        // A place known only by its networks, and still current, is where this
        // fix was taken. Two records for one spot would look like a journey.
        if self.strange_scans == 0
            && let Some(here) = self.places.get_mut(&self.place)
            && here.at().is_none()
            && (0..=2 * MINUTE).contains(&(fix.t - here.last))
        {
            match nearest {
                None => {
                    here.lat = Some(fix.lat);
                    here.lon = Some(fix.lon);
                    here.last = fix.t;
                    return;
                }
                Some(into) => self.merge(self.place, into),
            }
        }
        let id = nearest.unwrap_or_else(|| self.add_place(Some(at), fix.t));
        if let Some(p) = self.places.get_mut(&id) {
            p.last = fix.t;
        }
        self.place = id;
        self.strange_scans = 0;
    }

    fn add_place(&mut self, at: Option<(f64, f64)>, t: i64) -> u32 {
        let id = self.next_place;
        self.next_place += 1;
        self.places.insert(id, Place::new(id, at, t));
        id
    }

    fn merge(&mut self, twin: u32, into: u32) {
        let Some(gone) = self.places.remove(&twin) else { return };
        let sightings = self.devices.values_mut().flat_map(|d| d.sightings.iter_mut());
        for s in sightings.chain(self.watched.iter_mut()) {
            if s.place == twin {
                s.place = into;
            }
        }
        if let Some(p) = self.places.get_mut(&into) {
            remember(p, &gone.networks);
            if gone.safe {
                p.safe = true;
                p.name = p.name.take().or(gone.name);
            }
        }
    }

    /// When the phone's clock is set back, this run is moved with it. Otherwise
    /// the time spent together would come out negative and hide a follower.
    fn follow_clock(&mut self, t: i64) {
        let back = self.last_event - t;
        self.last_event = t;
        if back <= 2 * MINUTE {
            return;
        }
        let by = (back + MINUTE / 2) / MINUTE * MINUTE;
        let mut from = self.watched.last().map_or(t, |s| s.t);
        for pair in self.watched.windows(2).rev() {
            if pair[1].t - pair[0].t > GAP {
                break;
            }
            from = pair[0].t;
        }
        let moved = |v: i64| if v >= from { v - by } else { v };
        let shift = |list: &mut Vec<Sighting>| {
            if list.last().is_none_or(|s| s.t < from) {
                return;
            }
            for s in list.iter_mut() {
                s.t = moved(s.t);
            }
            list.sort_by_key(|s| s.t);
            list.dedup_by_key(|s| s.t);
        };
        shift(&mut self.watched);
        for d in self.devices.values_mut() {
            shift(&mut d.sightings);
            for v in [
                &mut d.first,
                &mut d.last,
                &mut d.address_since,
                &mut d.alerted_at,
                &mut d.quiet_until,
            ] {
                *v = moved(*v);
            }
        }
        for p in self.places.values_mut() {
            p.last = moved(p.last);
        }
        for f in &mut self.path {
            f.t = moved(f.t);
        }
        self.path.sort_by_key(|f| f.t);
        self.last_fix = moved(self.last_fix);
    }

    pub fn on_wifi(&mut self, t: i64, items: &[Network]) {
        self.follow_clock(t);
        self.note_presence(t);
        let fixed = items
            .iter()
            .filter(|i| classify_wifi(i.ssid.as_deref().unwrap_or_default()) == Kind::AccessPoint)
            .map(|i| i.bssid.clone())
            .collect();
        self.place_from_networks(t, &fixed);
        for i in items.iter().filter(|i| i.rssi >= WEAKEST) {
            let ssid = i.ssid.as_deref().unwrap_or_default().trim();
            let n = match self.by_radio.get(&i.bssid) {
                Some(&n) => n,
                None => self.add(&i.bssid, Radio::Wifi, t),
            };
            let place = self.place;
            let Some(d) = self.devices.get_mut(&n) else { continue };
            d.kind = classify_wifi(ssid);
            d.name = (!ssid.is_empty()).then(|| clean(ssid));
            d.channel_freq = i.freq;
            d.security = i.security.clone();
            see(d, t, i.rssi, place);
        }
        self.trim(t);
    }

    pub fn on_bluetooth(&mut self, t: i64, items: &[Heard]) {
        self.follow_clock(t);
        self.note_presence(t);
        for i in items.iter().filter(|i| i.rssi >= WEAKEST) {
            let name = i.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(clean);
            let traits = classify_bluetooth(
                name.as_deref(),
                i.company,
                i.mfr.as_deref(),
                &i.services,
                &i.service_data,
                i.tx,
            );
            let known = self.by_radio.get(&i.id).copied();
            let is_new = known.is_none();
            let n = known.unwrap_or_else(|| self.add(&i.id, Radio::Bluetooth, t));
            let place = self.place;
            let Some(d) = self.devices.get_mut(&n) else { continue };
            d.changes_address = address_is_temporary(&i.id, i.addr_type.as_deref().unwrap_or("unknown"));
            // Devices alternate between a full and a short advertisement; keep
            // the more telling one.
            if is_new || traits.kind != Kind::Other || d.kind == Kind::Other {
                d.kind = traits.kind;
                d.maker = traits.maker.or(d.maker.take());
            }
            if is_new || name.is_some() {
                d.name = name;
            }
            if is_new {
                d.signature = traits.signature;
            }
            d.away_from_owner = traits.away_from_owner;
            see(d, t, i.rssi, place);
            if is_new && d.changes_address {
                self.arrivals.push(n);
            }
        }
        self.join_addresses(t);
        self.trim(t);
    }

    fn add(&mut self, id: &str, radio: Radio, t: i64) -> u32 {
        let n = self.next_key;
        self.next_key += 1;
        self.devices.insert(n, Device::new(n, id, radio, t));
        self.by_radio.insert(id.to_owned(), n);
        n
    }

    fn note_presence(&mut self, t: i64) {
        let m = t - t.rem_euclid(MINUTE);
        match self.watched.last_mut() {
            Some(last) if last.t == m => last.place = self.place,
            _ => {
                self.watched.push(Sighting { t: m, rssi: 0, place: self.place });
                if self.watched.len() > 7 * 24 * 60 {
                    self.watched.remove(0);
                }
            }
        }
    }

    /// Phones replace their address every quarter of an hour or so. A new one
    /// is joined to an old one when the old went quiet as the new appeared, both
    /// look the same and sound as close, and there is only one way to pair them.
    fn join_addresses(&mut self, t: i64) {
        let devices = &self.devices;
        self.arrivals.retain(|n| devices.get(n).is_some_and(|d| t - d.first <= 45_000));
        for n in self.arrivals.clone() {
            let Some(fresh) = self.devices.get(&n) else { continue };
            if t - fresh.first < 6000 || fresh.kept() {
                continue;
            }
            let same_moment = self
                .arrivals
                .iter()
                .filter_map(|o| self.devices.get(o))
                .filter(|o| o.signature == fresh.signature && (o.first - fresh.first).abs() <= 20_000)
                .count();
            if same_moment != 1 {
                continue;
            }
            let mut fits = self.devices.iter().filter(|(k, d)| {
                **k != n
                    && d.radio == Radio::Bluetooth
                    && d.changes_address
                    && d.signature == fresh.signature
                    && t - d.last >= 6000
                    && d.last - fresh.first <= 3000
                    && fresh.first - d.last <= 20_000
                    && fresh.first - d.address_since >= 5 * MINUTE
                    && (d.rssi - fresh.rssi).abs() <= 12
            });
            if let (Some((&old, _)), None) = (fits.next(), fits.next()) {
                self.join(old, n);
                self.arrivals.retain(|a| *a != n);
            }
        }
    }

    fn join(&mut self, old_n: u32, fresh_n: u32) {
        let Some(fresh) = self.devices.remove(&fresh_n) else { return };
        let Some(old) = self.devices.get_mut(&old_n) else { return };
        self.joined.insert(fresh_n, old_n);
        self.by_radio.remove(&old.radio_id);
        self.by_radio.insert(fresh.radio_id.clone(), old_n);
        old.radio_id = fresh.radio_id;
        old.address_since = fresh.first;
        old.address_changes += 1;
        old.away_from_owner = fresh.away_from_owner;
        old.last = fresh.last;
        old.rssi = fresh.rssi;
        let since = old.sightings.last().map_or(i64::MIN, |s| s.t);
        old.sightings.extend(fresh.sightings.into_iter().filter(|s| s.t > since));
    }

    /// Stand-in for position: a mostly different set of networks, twice in a
    /// row, is a different place.
    fn place_from_networks(&mut self, t: i64, now: &BTreeSet<String>) {
        if now.len() < 3 {
            return;
        }
        let has_position = t - self.last_fix < 3 * MINUTE;
        let overlap = |p: &Place| {
            if p.networks.is_empty() {
                return 0.0;
            }
            now.intersection(&p.networks).count() as f64 / now.len().min(p.networks.len()) as f64
        };
        if let Some(here) = self.places.get_mut(&self.place) {
            if has_position {
                remember(here, now);
                return;
            }
            if overlap(here) >= 0.2 {
                self.strange_scans = 0;
                here.last = t;
                remember(here, now);
                return;
            }
            self.strange_scans += 1;
            if self.strange_scans < 2 {
                return;
            }
        } else if has_position {
            return;
        }
        self.strange_scans = 0;
        let found = self.places.values().find(|p| overlap(p) >= 0.3).map(|p| p.id);
        let id = found.unwrap_or_else(|| self.add_place(None, t));
        if let Some(p) = self.places.get_mut(&id) {
            remember(p, now);
            p.last = t;
        }
        self.place = id;
    }

    // Judgement

    pub fn judge(&self, d: &Device, now: i64) -> Finding {
        let counted: Vec<Sighting> = d
            .sightings
            .iter()
            .filter(|s| now - s.t <= DAY && s.place != 0 && !self.places.get(&s.place).is_some_and(|p| p.safe))
            .copied()
            .collect();
        let breaks = |w: &[Sighting]| w[1].t - w[0].t > GAP;
        let start = counted.windows(2).rposition(breaks).map_or(0, |i| i + 1);
        let stretch = &counted[start..];
        let minutes = match stretch {
            [first, .., last] => (last.t - first.t) / MINUTE,
            _ => 0,
        };
        let stretch_places: HashSet<u32> = stretch.iter().map(|s| s.place).collect();
        let spread = self.spread(&stretch_places);
        let at = |level: Level, places: usize, far: Option<f64>| Finding {
            device: d.number().unwrap_or_default(),
            level,
            minutes,
            places,
            metres: far.or(spread).unwrap_or_default().round() as i64,
        };
        let here = |level| at(level, stretch_places.len(), None);

        if d.relation == Relation::Blocked {
            return here(if now - d.last <= 2 * MINUTE { Level::Blocked } else { Level::Clear });
        }
        if d.known() || now - d.last > GAP {
            return here(Level::Clear);
        }

        // A tag that has left its owner should not be moving with somebody
        // else, so it takes less to report one.
        let s = self.sensitivity;
        let (need_minutes, need_places, need_spread) = if d.kind == Kind::Tracker && d.away_from_owner {
            (s.minutes().min(10), 2, 400.0)
        } else {
            (s.minutes(), s.places(), s.spread())
        };
        let far_enough = |metres: Option<f64>| metres.is_none_or(|m| m >= need_spread);

        if stretch.len() >= 5
            && minutes >= need_minutes
            && stretch_places.len() >= need_places
            && far_enough(spread)
        {
            return here(Level::Following);
        }

        // The same device on separate occasions in separate places.
        let all_places: HashSet<u32> = counted.iter().map(|s| s.place).collect();
        let visits = usize::from(!counted.is_empty())
            + counted.windows(2).filter(|w| breaks(w) && w[0].place != w[1].place).count();
        let all_spread = self.spread(&all_places);
        if visits >= 3 && all_places.len() > need_places && far_enough(all_spread) {
            return at(Level::Following, all_places.len(), all_spread);
        }

        if minutes * 2 >= need_minutes && stretch_places.len() >= 2 && stretch.len() >= 3 {
            return here(Level::Watch);
        }
        here(Level::Clear)
    }

    fn spread(&self, ids: &HashSet<u32>) -> Option<f64> {
        let located: Vec<_> = ids.iter().filter_map(|id| self.places.get(id)?.at()).collect();
        if located.len() < 2 && located.len() < ids.len() {
            return None;
        }
        let mut most: f64 = 0.0;
        for (i, a) in located.iter().enumerate() {
            for b in &located[i + 1..] {
                most = most.max(metres_between(*a, *b));
            }
        }
        Some(most)
    }

    // Upkeep

    fn trim(&mut self, t: i64) {
        if self.devices.len() <= MAX_DEVICES {
            return;
        }
        // First those not heard for a day, which no longer count. Then those
        // heard for the fewest minutes, so a flood of made-up addresses cannot
        // push out something that has really been around. Evidence goes last.
        let rank = |d: &Device| match d.alerted_at > 0 {
            true => 2,
            false => i32::from(t - d.last <= DAY),
        };
        let mut spare: Vec<_> = self
            .devices
            .iter()
            .filter(|(_, d)| !d.kept())
            .map(|(n, d)| (rank(d), d.sightings.len(), d.last, *n))
            .collect();
        spare.sort_unstable();
        for (.., n) in spare.into_iter().take(self.devices.len() - MAX_DEVICES + 150) {
            self.forget(n);
        }
    }

    pub fn forget(&mut self, n: u32) {
        if let Some(d) = self.devices.remove(&n)
            && self.by_radio.get(&d.radio_id) == Some(&n)
        {
            self.by_radio.remove(&d.radio_id);
        }
    }

    /// Applies the retention period. Devices heard only briefly go after a day.
    pub fn expire(&mut self, now: i64) {
        let oldest = now - self.retention_days * DAY;
        let mut gone = Vec::new();
        for (n, d) in &mut self.devices {
            d.sightings.retain(|s| s.t >= oldest);
            let brief = d.sightings.len() < 3 && now - d.last > DAY;
            if !d.kept() && (d.last < oldest || brief) {
                gone.push(*n);
            }
        }
        for n in gone {
            self.forget(n);
        }
        self.path.retain(|f| f.t >= oldest);
        self.watched.retain(|s| s.t >= oldest);
        let used: HashSet<u32> = self.devices.values().flat_map(|d| &d.sightings).map(|s| s.place).collect();
        let here = self.place;
        self.places
            .retain(|id, p| p.safe || *id == here || p.last >= oldest || used.contains(id));
        // A chain is only of use while something is still at the end of it.
        let ends: Vec<u32> = self.joined.keys().map(|n| self.end(*n)).filter(|e| !self.devices.contains_key(e)).collect();
        self.joined.retain(|_, to| !ends.contains(to));
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(Saved {
            devices: self.devices.values().collect(),
            places: self.places.values().collect(),
            path: &self.path,
            watched: &self.watched,
            place: self.place,
            next_place: self.next_place,
            next_key: self.next_key,
        })
        .expect("plain data")
    }

    pub fn restore(&mut self, saved: serde_json::Value) -> Result<(), String> {
        let saved: Loaded = serde_json::from_value(saved).map_err(|e| e.to_string())?;
        self.clear();
        for d in saved.devices {
            let n = d.number().ok_or("a device has a bad key")?;
            self.by_radio.insert(d.radio_id.clone(), n);
            self.devices.insert(n, d);
        }
        self.places = saved.places.into_iter().map(|p| (p.id, p)).collect();
        self.path = saved.path;
        self.watched = saved.watched;
        self.place = saved.place;
        self.next_place = saved.next_place;
        self.next_key = saved.next_key;
        Ok(())
    }

    /// Forgets everything recorded. Numbers are not used again, so a screen
    /// still holding an old device cannot end up with a new one.
    pub fn clear(&mut self) {
        *self = Self {
            sensitivity: self.sensitivity,
            retention_days: self.retention_days,
            next_key: self.next_key,
            ..Self::default()
        };
    }
}

fn see(d: &mut Device, t: i64, rssi: i32, place: u32) {
    d.last = t;
    d.rssi = rssi;
    let m = t - t.rem_euclid(MINUTE);
    if let Some(s) = d.sightings.last_mut().filter(|s| s.t == m) {
        s.rssi = s.rssi.max(rssi);
        s.place = place;
        return;
    }
    d.sightings.push(Sighting { t: m, rssi, place });
    if d.sightings.len() > MAX_SIGHTINGS {
        d.sightings.remove(0);
    }
}

fn remember(p: &mut Place, networks: &BTreeSet<String>) {
    for n in networks {
        if p.networks.len() >= 40 {
            return;
        }
        p.networks.insert(n.clone());
    }
}

/// Without control and direction characters, which could disguise a name.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(40)
        .collect()
}
