use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex_lite::Regex;

use super::models::Kind;

/// What an advertisement says about the thing that sent it.
#[derive(Clone, Debug)]
pub struct Traits {
    pub kind: Kind,
    pub maker: Option<String>,
    pub away_from_owner: bool,
    /// The parts of the advertisement that survive an address change.
    pub signature: String,
}

fn maker_of(company: Option<i64>) -> Option<&'static str> {
    Some(match company? {
        0x004c => "Apple",
        0x0075 => "Samsung",
        0x00e0 => "Google",
        0x0006 => "Microsoft",
        0x0087 => "Garmin",
        0x009e => "Bose",
        0x012d => "Sony",
        0x0157 => "Huami",
        0x027d => "Huawei",
        0x038f => "Xiaomi",
        0x0057 => "JBL",
        0x072f => "OnePlus",
        0x079a => "Oppo",
        0x0837 => "Vivo",
        0x08a4 => "Realme",
        _ => return None,
    })
}

fn pattern(p: &str) -> Regex {
    Regex::new(&format!("(?i){p}")).expect("a fixed pattern")
}

static NAMED: LazyLock<Vec<(Regex, Kind)>> = LazyLock::new(|| {
    [
        (
            r"buds|airpods|headphone|earphone|headset|\bwh-|\bwf-|jbl|bose|soundcore|speaker|airdopes",
            Kind::Audio,
        ),
        (r"watch|\bband\b|fitbit|garmin|forerunner|fenix|amazfit|whoop", Kind::Watch),
        (r"\btv\b|\[tv\]|bravia|roku|fire ?stick|chromecast", Kind::Tv),
        (
            r"dash ?cam|70mai|viofo|ddpai|obd|carplay|android ?auto|\bbmw\b|\baudi\b|tesla|toyota|hyundai|\bkia\b|mahindra|\bmyvw",
            Kind::Car,
        ),
        (r"macbook|laptop|desktop-|thinkpad|\bpc\b|surface", Kind::Computer),
        (
            r"iphone|ipad|galaxy|pixel|redmi|oneplus|\bpoco\b|realme|\bvivo\b|\boppo\b|xperia|nothing phone|moto ",
            Kind::Phone,
        ),
    ]
    .map(|(p, k)| (pattern(p), k))
    .into()
});

static HOTSPOT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"iphone|ipad|android|galaxy|pixel|redmi|oneplus|\bpoco\b|realme|\bvivo\b|\boppo\b|hotspot|^direct-|['’]s ",
    )
});

fn kind_from_name(name: &str) -> Option<Kind> {
    NAMED.iter().find(|(p, _)| p.is_match(name)).map(|(_, k)| *k)
}

fn bytes(hex: Option<&str>) -> Vec<u8> {
    let Some(hex) = hex.filter(|h| h.is_ascii() && h.len() % 2 == 0) else {
        return Vec::new();
    };
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .unwrap_or_default()
}

/// Splits Apple's payload into its type and body pairs. Stops at the first
/// malformed one, because anybody can broadcast this.
fn apple_parts(bytes: &[u8]) -> BTreeMap<u8, &[u8]> {
    let mut parts = BTreeMap::new();
    let mut rest = bytes;
    while let [kind, len, tail @ ..] = rest {
        let Some((body, after)) = tail.split_at_checked(usize::from(*len)) else {
            break;
        };
        parts.insert(*kind, body);
        rest = after;
    }
    parts
}

fn join<T: ToString>(items: impl Iterator<Item = T>) -> String {
    items.map(|i| i.to_string()).collect::<Vec<_>>().join(".")
}

pub fn classify_bluetooth(
    name: Option<&str>,
    company: Option<i64>,
    mfr: Option<&str>,
    services: &[String],
    service_data: &BTreeMap<String, String>,
    tx: Option<i64>,
) -> Traits {
    let uuids: BTreeSet<&str> = services.iter().chain(service_data.keys()).map(String::as_str).collect();
    let has = |id: &str| uuids.contains(id);
    let data = |id: &str| bytes(service_data.get(id).map(String::as_str));
    let payload = if company == Some(0x4c) { bytes(mfr) } else { Vec::new() };
    let apple = apple_parts(&payload);
    let dash = |v: Option<i64>| v.map_or("-".to_owned(), |v| v.to_string());
    let signature = [
        dash(company),
        join(apple.keys()),
        join(uuids.iter()),
        dash(tx),
        name.unwrap_or_default().to_owned(),
    ]
    .join("|");
    let make = |kind: Kind, maker: Option<&str>, away: bool| Traits {
        kind,
        maker: maker.or(maker_of(company)).map(str::to_owned),
        away_from_owner: away,
        signature: signature.clone(),
    };

    if let Some(find_my) = apple.get(&0x12).filter(|b| !b.is_empty()) {
        let away = find_my.len() >= 0x19;
        return match (find_my[0] >> 4) & 3 {
            // An Apple phone, tablet or computer that is offline.
            0 => make(Kind::Phone, Some("Apple"), away),
            3 => make(Kind::Audio, Some("Apple"), away),
            1 => make(Kind::Tracker, Some("AirTag"), away),
            _ => make(Kind::Tracker, Some("Find My"), away),
        };
    }
    if has("fd5a") {
        let state = data("fd5a").first().map_or(0, |b| b & 7);
        return make(Kind::Tracker, Some("Samsung"), (1..=3).contains(&state));
    }
    if has("feed") || has("feec") {
        return make(Kind::Tracker, Some("Tile"), false);
    }
    if has("fe33") || has("fe65") {
        return make(Kind::Tracker, Some("Chipolo"), false);
    }
    if let Some(frame @ (0x40 | 0x41)) = data("feaa").first() {
        return make(Kind::Tracker, Some("Google Find Hub"), *frame == 0x41);
    }
    if has("fcb2") {
        return make(Kind::Tracker, None, data("fcb2").get(1).is_some_and(|b| b & 1 == 0));
    }

    if let Some(kind) = name.and_then(kind_from_name) {
        return make(kind, None, false);
    }
    let says = |k: u8| apple.contains_key(&k);
    if says(0x07) {
        return make(Kind::Audio, None, false);
    }
    if says(0x02) {
        return make(Kind::Other, None, false);
    }
    if says(0x10) || says(0x0c) || says(0x0f) {
        return make(Kind::Phone, None, false);
    }
    if has("180d") {
        return make(Kind::Watch, None, false);
    }
    if has("fcf1") || has("fef3") || has("fd6f") {
        return make(Kind::Phone, Some(maker_of(company).unwrap_or("Android")), false);
    }
    if has("fe2c") {
        return make(Kind::Audio, None, false);
    }
    match company {
        Some(0x0006) => make(Kind::Computer, None, false),
        Some(0x0075) => make(Kind::Phone, None, false),
        _ => make(Kind::Other, None, false),
    }
}

pub fn classify_wifi(ssid: &str) -> Kind {
    if kind_from_name(ssid) == Some(Kind::Car) {
        Kind::Car
    } else if HOTSPOT.is_match(ssid) {
        Kind::Hotspot
    } else {
        Kind::AccessPoint
    }
}

/// Whether a Bluetooth address is of a kind that is replaced every few
/// minutes. Older Android versions do not say, so the top bits decide.
pub fn address_is_temporary(id: &str, addr_type: &str) -> bool {
    match addr_type {
        "resolvable" | "nonresolvable" => true,
        "public" | "static" => false,
        _ => match id.split_once(':').map(|(top, _)| u32::from_str_radix(top, 16)) {
            Some(Ok(top)) => top >> 6 == 1,
            _ => true,
        },
    }
}
