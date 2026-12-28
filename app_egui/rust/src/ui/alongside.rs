use std::collections::HashSet;

use egui::{Color32, Painter, Pos2, Rect, Ui, pos2, vec2};

use super::theme::{Look, Type, YELLOW};
use crate::core::engine::{DAY, Engine, Finding, MINUTE};
use crate::core::models::*;
use crate::core::report::clock;

const LANES: usize = 4;

/// Joins minutes less than three minutes apart.
fn stretches(sightings: &[Sighting], from: i64) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for s in sightings.iter().filter(|s| s.t >= from) {
        match out.last_mut() {
            Some(last) if s.t - last.1 <= 3 * MINUTE => last.1 = s.t + MINUTE,
            _ => out.push((s.t, s.t + MINUTE)),
        }
    }
    out
}

/// The user's journey as a band over time, cut where they reached a new place.
/// Whatever stays with them runs underneath. A line that keeps crossing the
/// cuts is moving with them. Gives the device that was tapped.
pub fn alongside(k: &Look, ui: &mut Ui, engine: &Engine, findings: &[Finding], now: i64) -> Option<u32> {
    let journey = &engine.watched;
    let oldest = journey.first().map_or(now, |s| s.t);
    let from = oldest.max(now - 120 * MINUTE).min(now - 30 * MINUTE);
    let cuts: Vec<i64> = journey
        .windows(2)
        .filter(|w| w[1].t >= from && w[0].place != 0 && w[1].place != w[0].place)
        .map(|w| w[1].t)
        .collect();
    let shown: Vec<(&Device, bool)> = findings
        .iter()
        .take(LANES)
        .filter_map(|f| Some((engine.devices.get(&f.device)?, f.level != Level::Watch)))
        .collect();

    let name = k.line_height(Type::Body) + 4.0;
    let lane = 18.0 + name + 8.0;
    let width = ui.available_width();
    let height = name + 14.0 + lane * shown.len() as f32 + 20.0 + name;
    let (id, rect) = ui.allocate_space(vec2(width, height));
    let x = |t: i64| rect.left() + width * ((t - from) as f32 / (now - from) as f32).clamp(0.0, 1.0);
    let band = |painter: &Painter, parts: &[(i64, i64)], y: f32, thick: f32, color: Color32| {
        for (a, b) in parts {
            let left = x(*a);
            let right = x(*b).max(left + 3.0).min(rect.right());
            let r = Rect::from_min_max(pos2(left, y - thick / 2.0), pos2(right, y + thick / 2.0));
            painter.rect_filled(r, 0.0, color);
        }
    };
    // On a ground of its own, so that the cuts stop short of the words.
    let label = |ui: &Ui, painter: &Painter, at: Pos2, text: &str, t: Type, color: Color32| {
        let g = k.lay(ui, text, t, color, width, 1);
        painter.rect_filled(Rect::from_min_size(at, g.size() + vec2(8.0, 4.0)), 0.0, k.p.ground);
        painter.galley(at, g, color);
    };

    let painter = ui.painter().clone();
    for c in &cuts {
        let r = Rect::from_min_max(
            pos2(x(*c) - 0.75, rect.top() + name),
            pos2(x(*c) + 0.75, rect.bottom() - name - 2.0),
        );
        painter.rect_filled(r, 0.0, k.p.line);
    }
    label(ui, &painter, rect.min, "You", Type::Body, k.p.ink);
    let you = rect.top() + name + 7.0;
    band(&painter, &stretches(journey, from), you, 14.0, YELLOW);
    for c in &cuts {
        painter.rect_filled(Rect::from_center_size(pos2(x(*c), you), vec2(4.0, 15.0)), 0.0, k.p.ground);
    }

    let mut tapped = None;
    for (i, (d, serious)) in shown.iter().enumerate() {
        let top = rect.top() + name + 14.0 + lane * i as f32;
        let r = Rect::from_min_size(pos2(rect.left(), top), vec2(width, lane));
        let (clicked, painter) = k.press(ui, r, id.with(&d.key), true);
        if clicked {
            tapped = d.number();
        }
        let (color, t) = if *serious { (k.p.alarm, Type::Strong) } else { (k.p.ink, Type::Body) };
        label(ui, &painter, r.min + vec2(0.0, 18.0), &d.title(), t, color);
        let thick = if *serious { 8.0 } else { 5.0 };
        band(&painter, &stretches(&d.sightings, from), r.bottom() - 4.0, thick, color);
    }

    let foot = rect.bottom() - name;
    label(ui, &painter, pos2(rect.left(), foot), &clock(from), Type::Body, k.p.soft);
    let end = k.lay(ui, "Now", Type::Body, k.p.soft, width, 1);
    painter.galley(pos2(rect.right() - end.size().x, foot), end, k.p.soft);
    tapped
}

/// The path since shortly before the device first turned up in its history.
pub fn path_for(e: &Engine, d: &Device) -> Vec<Fix> {
    let Some(first) = d.sightings.first() else { return Vec::new() };
    let from = first.t.max(d.last - DAY) - 10 * MINUTE;
    e.path.iter().filter(|f| f.t >= from && f.t <= d.last + 10 * MINUTE).copied().collect()
}

/// The path walked, with the stretches where the device was heard drawn heavy.
pub fn trail(k: &Look, ui: &mut Ui, path: &[Fix], d: &Device) {
    let width = ui.available_width();
    let (_, rect) = ui.allocate_space(vec2(width, width / 1.4));
    ui.painter().rect_filled(rect, 12.0, k.p.surface);
    let minutes: HashSet<i64> = d.sightings.iter().map(|s| s.t).collect();
    let heard: Vec<bool> = path
        .iter()
        .map(|f| (-2..=2).any(|i| minutes.contains(&(f.t - f.t.rem_euclid(MINUTE) + i * MINUTE))))
        .collect();
    let flat = path[0].lat.to_radians().cos();
    let points: Vec<(f64, f64)> = path.iter().map(|f| (f.lon * flat, -f.lat)).collect();
    let bounds = |get: fn(&(f64, f64)) -> f64| {
        points.iter().map(get).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (x, y) = (bounds(|p| p.0), bounds(|p| p.1));
    let room = rect.shrink(28.0).size();
    let scale = (f64::from(room.x) / (x.1 - x.0).max(1e-5)).min(f64::from(room.y) / (y.1 - y.0).max(1e-5));
    let at = |p: &(f64, f64)| {
        rect.center() + vec2(((p.0 - (x.0 + x.1) / 2.0) * scale) as f32, ((p.1 - (y.0 + y.1) / 2.0) * scale) as f32)
    };
    let painter = ui.painter();
    for (i, w) in points.windows(2).enumerate() {
        let (thick, color) = if heard[i] && heard[i + 1] { (8.0, k.p.alarm) } else { (2.0, k.p.soft) };
        let ends = [at(&w[0]), at(&w[1])];
        painter.line_segment(ends, (thick, color));
        for p in ends {
            painter.circle_filled(p, thick / 2.0, color);
        }
    }
    let (first, last) = (at(&points[0]), at(&points[points.len() - 1]));
    painter.circle_filled(first, 6.0, k.p.soft);
    painter.circle_filled(last, 10.0, k.p.ink);
    painter.circle_filled(last, 6.0, YELLOW);
}
