use std::fmt::Write;

use super::engine::{Engine, Finding, PLACE_RADIUS};
use super::models::*;

struct Local {
    year: i32,
    month: usize,
    day: i32,
    hour: i32,
    minute: i32,
}

/// The phone's own time zone, through the C library.
fn local(t: i64) -> Local {
    let seconds = t.div_euclid(1000) as libc::time_t;
    // SAFETY: both pointers are to live locals, and all-zero is a valid `tm`.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        #[cfg(windows)]
        libc::localtime_s(&mut tm, &seconds);
        #[cfg(not(windows))]
        libc::localtime_r(&seconds, &mut tm);
        tm
    };
    Local {
        year: tm.tm_year + 1900,
        month: tm.tm_mon.clamp(0, 11) as usize,
        day: tm.tm_mday,
        hour: tm.tm_hour,
        minute: tm.tm_min,
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn clock(t: i64) -> String {
    let d = local(t);
    format!("{:02}:{:02}", d.hour, d.minute)
}

pub fn day(t: i64) -> String {
    let d = local(t);
    format!("{} {} {}", d.day, MONTHS[d.month], d.year)
}

/// For file names: 2026-12-28.
pub fn iso_day(t: i64) -> String {
    let d = local(t);
    format!("{}-{:02}-{:02}", d.year, d.month + 1, d.day)
}

/// "14:05" today, "26 Dec, 14:05" before that.
pub fn when(t: i64, now: i64) -> String {
    if day(t) == day(now) {
        return clock(t);
    }
    let d = local(t);
    format!("{} {}, {}", d.day, MONTHS[d.month], clock(t))
}

pub fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub fn span(minutes: usize) -> String {
    match (minutes / 60, minutes % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => count(m, "minute"),
        (h, 0) => count(h, "hour"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub fn distance(metres: i64) -> String {
    if metres < 1000 {
        format!("{}\u{a0}m", metres / 10 * 10)
    } else {
        format!("{:.1}\u{a0}km", metres as f64 / 1000.0)
    }
}

pub fn evidence(f: &Finding) -> String {
    let mut out = format!("{}, {}", span(f.minutes.max(0) as usize), count(f.places, "place"));
    if f.metres >= 100 {
        let _ = write!(out, ", {} apart", distance(f.metres));
    }
    out
}

/// Plain text, so it can be sent to anyone and read anywhere.
pub fn build_report(e: &Engine, d: &Device, now: i64) -> String {
    // As of the last sighting, so a report sent days later still says it.
    let f = e.judge(d, d.last);
    let mut out = format!(
        "Backsight sighting report\nWritten {}, {}\n\nDevice: {}\nType: {}\nRadio: {}\nAddress: {}\n",
        day(now),
        clock(now),
        d.title(),
        d.kind.label(),
        if d.radio == Radio::Wifi { "Wi-Fi" } else { "Bluetooth" },
        d.radio_id
    );
    if d.address_changes > 0 {
        let _ = writeln!(
            out,
            "Address changed {}. The entries were joined by matching signals, so this could be more than one device.",
            count(d.address_changes as usize, "time")
        );
    }
    let _ = write!(
        out,
        "First heard: {}, {}\nLast heard: {}, {}\nLatest stretch together: {}\n\nSightings (time, signal in dBm, area)\n",
        day(d.first),
        clock(d.first),
        day(d.last),
        clock(d.last),
        evidence(&f)
    );
    let mut last_day = String::new();
    for s in &d.sightings {
        let this_day = day(s.t);
        if this_day != last_day {
            let _ = writeln!(out, "{this_day}");
        }
        last_day = this_day;
        let place = match e.places.get(&s.place).and_then(Place::at) {
            Some((lat, lon)) => format!("{lat:.5}, {lon:.5}"),
            None => "position unknown".into(),
        };
        let _ = writeln!(out, "  {}  {}  {place}", clock(s.t), s.rssi);
    }
    let _ = writeln!(
        out,
        "\nAreas are accurate to about {PLACE_RADIUS} m. This records radio signals. \
         It does not show who carried the device or why."
    );
    out
}
