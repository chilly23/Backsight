use super::models::Fix;
use super::report::when;

/// Police or general emergency number by country. 112 works from mobile
/// phones in most of the rest.
pub fn emergency_number_for(country: &str) -> &'static str {
    match country {
        "US" | "CA" | "MX" | "AR" | "PH" | "SA" => "911",
        "GB" | "IE" | "SG" | "HK" | "MY" | "AE" | "BD" | "KE" => "999",
        "AU" => "000",
        "NZ" => "111",
        "JP" | "CN" | "TW" => "110",
        "BR" => "190",
        "PK" => "15",
        "LK" => "119",
        "NP" | "IL" => "100",
        "TH" => "191",
        "VN" => "113",
        "ZA" => "10111",
        "EG" => "122",
        "CL" => "133",
        "CO" => "123",
        "PE" => "105",
        _ => "112",
    }
}

pub fn help_message(fix: Option<Fix>, now: i64) -> String {
    let call = "Someone is following me. Call me now.";
    let Some(fix) = fix else { return call.into() };
    let old = (now - fix.t).abs() > 10 * 60_000;
    let position = if old { "last known position, from" } else { "position at" };
    let rough = if fix.acc > 100.0 {
        format!(", within about {} m", (fix.acc / 100.0).ceil() as i64 * 100)
    } else {
        String::new()
    };
    format!(
        "{call} My {position} {}{rough}: https://maps.google.com/?q={:.5},{:.5}",
        when(fix.t, now),
        fix.lat,
        fix.lon
    )
}
