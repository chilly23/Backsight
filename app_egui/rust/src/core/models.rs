use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Phone,
    Tracker,
    Audio,
    Watch,
    Computer,
    Tv,
    Car,
    Hotspot,
    AccessPoint,
    Other,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Phone => "Phone",
            Kind::Tracker => "Tracker",
            Kind::Audio => "Headphones",
            Kind::Watch => "Watch",
            Kind::Computer => "Computer",
            Kind::Tv => "TV",
            Kind::Car => "Car or dashcam",
            Kind::Hotspot => "Hotspot",
            Kind::AccessPoint => "Wi-Fi network",
            Kind::Other => "Bluetooth device",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Radio {
    Bluetooth,
    Wifi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Unknown,
    Mine,
    Friend,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Clear,
    Watch,
    Following,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sensitivity {
    Low,
    Balanced,
    High,
}

impl Sensitivity {
    pub const ALL: [Self; 3] = [Self::Low, Self::Balanced, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Balanced => "Balanced",
            Self::High => "High",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::Low => "Fewer alarms. Waits 35 minutes and 4 places.",
            Self::Balanced => "Waits 20 minutes and 3 places.",
            Self::High => "More false alarms. Waits 10 minutes and 2 places.",
        }
    }

    pub fn minutes(self) -> i64 {
        match self {
            Self::Low => 35,
            Self::Balanced => 20,
            Self::High => 10,
        }
    }

    pub fn places(self) -> usize {
        match self {
            Self::Low => 4,
            Self::Balanced => 3,
            Self::High => 2,
        }
    }

    /// Metres between the two furthest places.
    pub fn spread(self) -> f64 {
        match self {
            Self::Low => 2000.0,
            Self::Balanced => 800.0,
            Self::High => 400.0,
        }
    }
}

/// One minute in which a device was heard.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(i64, i32, u32)", into = "(i64, i32, u32)")]
pub struct Sighting {
    pub t: i64,
    pub rssi: i32,
    pub place: u32,
}

impl From<(i64, i32, u32)> for Sighting {
    fn from((t, rssi, place): (i64, i32, u32)) -> Self {
        Self { t, rssi, place }
    }
}

impl From<Sighting> for (i64, i32, u32) {
    fn from(s: Sighting) -> Self {
        (s.t, s.rssi, s.place)
    }
}

/// An area about 250 m across. Known by position, or by the Wi-Fi networks
/// around it when there is no usable position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub id: u32,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    #[serde(rename = "net")]
    pub networks: BTreeSet<String>,
    pub safe: bool,
    pub name: Option<String>,
    pub last: i64,
}

impl Place {
    pub fn new(id: u32, at: Option<(f64, f64)>, last: i64) -> Self {
        Self {
            id,
            lat: at.map(|a| a.0),
            lon: at.map(|a| a.1),
            networks: BTreeSet::new(),
            safe: false,
            name: None,
            last,
        }
    }

    pub fn at(&self) -> Option<(f64, f64)> {
        self.lat.zip(self.lon)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(i64, f64, f64, f64)", into = "(i64, f64, f64, f64)")]
pub struct Fix {
    pub t: i64,
    pub lat: f64,
    pub lon: f64,
    pub acc: f64,
}

impl Fix {
    pub fn new(t: i64, lat: f64, lon: f64, acc: f64) -> Self {
        Self { t, lat, lon, acc }
    }
}

impl From<(i64, f64, f64, f64)> for Fix {
    fn from((t, lat, lon, acc): (i64, f64, f64, f64)) -> Self {
        Self { t, lat, lon, acc }
    }
}

impl From<Fix> for (i64, f64, f64, f64) {
    fn from(f: Fix) -> Self {
        (f.t, f.lat, f.lon, f.acc)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Device {
    /// Stays the same when the radio address is replaced.
    pub key: String,
    #[serde(rename = "id")]
    pub radio_id: String,
    pub radio: Radio,
    pub first: i64,
    pub last: i64,
    pub kind: Kind,
    pub maker: Option<String>,
    pub name: Option<String>,
    pub label: Option<String>,
    #[serde(rename = "sig")]
    pub signature: String,
    #[serde(rename = "chg")]
    pub changes_address: bool,
    #[serde(rename = "away")]
    pub away_from_owner: bool,
    #[serde(rename = "since")]
    pub address_since: i64,
    #[serde(rename = "n")]
    pub address_changes: u32,
    pub rssi: i32,
    #[serde(rename = "freq")]
    pub channel_freq: Option<i32>,
    #[serde(rename = "sec")]
    pub security: Option<String>,
    #[serde(rename = "rel")]
    pub relation: Relation,
    #[serde(rename = "quiet")]
    pub quiet_until: i64,
    #[serde(rename = "alert")]
    pub alerted_at: i64,
    #[serde(rename = "s")]
    pub sightings: Vec<Sighting>,
}

impl Device {
    pub fn new(number: u32, radio_id: &str, radio: Radio, t: i64) -> Self {
        let letter = if radio == Radio::Wifi { 'w' } else { 'b' };
        Self {
            key: format!("{letter}{number}"),
            radio_id: radio_id.to_owned(),
            radio,
            first: t,
            last: t,
            kind: Kind::Other,
            maker: None,
            name: None,
            label: None,
            signature: String::new(),
            changes_address: false,
            away_from_owner: false,
            address_since: t,
            address_changes: 0,
            rssi: -100,
            channel_freq: None,
            security: None,
            relation: Relation::Unknown,
            quiet_until: 0,
            alerted_at: 0,
            sightings: Vec::new(),
        }
    }

    /// The number in the key. Devices are stored in this order, oldest first.
    pub fn number(&self) -> Option<u32> {
        number_of(&self.key)
    }

    pub fn known(&self) -> bool {
        matches!(self.relation, Relation::Mine | Relation::Friend)
    }

    /// Worth keeping when the history is cleared or trimmed.
    pub fn kept(&self) -> bool {
        self.relation != Relation::Unknown || self.label.is_some()
    }

    pub fn title(&self) -> String {
        if let Some(given) = self.label.as_ref().or(self.name.as_ref()) {
            return given.clone();
        }
        match (&self.maker, self.kind) {
            (Some(m), Kind::Tracker) => format!("{m} tracker"),
            (None, Kind::Tracker) => "Tracker".into(),
            (_, Kind::AccessPoint) => "Hidden Wi-Fi network".into(),
            (Some(m), Kind::Other | Kind::Phone) => format!("{m} device"),
            (Some(m), kind) => format!("{m} {}", kind.label().to_lowercase()),
            (None, kind) => kind.label().into(),
        }
    }
}

pub fn number_of(key: &str) -> Option<u32> {
    key.get(1..)?.parse().ok()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub name: String,
    pub number: String,
}

pub fn metres_between(a: (f64, f64), b: (f64, f64)) -> f64 {
    const R: f64 = 6_371_000.0;
    let h = ((b.0 - a.0).to_radians() / 2.0).sin().powi(2)
        + a.0.to_radians().cos() * b.0.to_radians().cos() * ((b.1 - a.1).to_radians() / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().min(1.0).asin()
}
