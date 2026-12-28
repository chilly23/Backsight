use std::sync::LazyLock;

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::core::models::Kind;

/// Backsight's own icons, drawn on a 24 unit grid with one stroke width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Now,
    Nearby,
    Sos,
    Settings,
    Phone,
    Tracker,
    Audio,
    Watch,
    Computer,
    Tv,
    Car,
    Wifi,
    Bluetooth,
    Router,
    Person,
    Block,
    Check,
    Close,
    Back,
    Forward,
    Add,
    Trash,
    Siren,
    Message,
    Share,
    Pencil,
}

/// In the order of [`Sign`]. M, L, C and Z are as in SVG. O is a circle: centre
/// x, centre y, radius. Commands are absolute.
const PATHS: [&str; 26] = [
    "O12 12 6.5 M12 2.5 L12 21.5",
    "M12 12 L12 12.01 M8.2 15.8 C6.1 13.7 6.1 10.3 8.2 8.2 M15.8 8.2 C17.9 10.3 17.9 13.7 15.8 15.8 M5.2 18.8 C1.4 15 1.4 9 5.2 5.2 M18.8 5.2 C22.6 9 22.6 15 18.8 18.8",
    "M12 3 L21.5 20 L2.5 20 Z M12 9.5 L12 14 M12 17 L12 17.01",
    "M3 7 L12 7 M18 7 L21 7 O15 7 2.7 M3 17 L6 17 M12 17 L21 17 O9 17 2.7",
    "M8 2.5 L16 2.5 C17.1 2.5 18 3.4 18 4.5 L18 19.5 C18 20.6 17.1 21.5 16 21.5 L8 21.5 C6.9 21.5 6 20.6 6 19.5 L6 4.5 C6 3.4 6.9 2.5 8 2.5 Z M10.5 18.3 L13.5 18.3",
    "O12 14 7 M9.5 7.4 L9.5 5 C9.5 3.6 10.6 2.5 12 2.5 C13.4 2.5 14.5 3.6 14.5 5 L14.5 7.4 O12 14 2.2",
    "M4 14 L4 12 C4 7.6 7.6 4 12 4 C16.4 4 20 7.6 20 12 L20 14 M4 14 L7.5 14 L7.5 20 L5.5 20 C4.7 20 4 19.3 4 18.5 Z M20 14 L16.5 14 L16.5 20 L18.5 20 C19.3 20 20 19.3 20 18.5 Z",
    "O12 12 5.5 M9 7.2 L9.6 2.5 L14.4 2.5 L15 7.2 M9 16.8 L9.6 21.5 L14.4 21.5 L15 16.8 M12 9.8 L12 12 L13.6 13",
    "M5 5 L19 5 L19 15.5 L5 15.5 Z M2.5 19 L21.5 19",
    "M3 4.5 L21 4.5 L21 16.5 L3 16.5 Z M8 20 L16 20",
    "M3.5 12.5 L5.8 6.5 L18.2 6.5 L20.5 12.5 L20.5 18 L3.5 18 Z M3.5 12.5 L20.5 12.5 M6 18 L6 20.2 M18 18 L18 20.2 M7 15.3 L8 15.3 M16 15.3 L17 15.3",
    "M2.8 9.2 C8 4.3 16 4.3 21.2 9.2 M6 12.8 C9.4 9.6 14.6 9.6 18 12.8 M9.2 16.2 C10.8 14.7 13.2 14.7 14.8 16.2 M12 19.3 L12 19.31",
    "M7 7.5 L17 16.5 L12 21.2 L12 2.8 L17 7.5 L7 16.5",
    "M3 13.5 L21 13.5 L21 19.5 L3 19.5 Z M7 16.5 L7 16.51 M10.5 16.5 L10.5 16.51 M17 13.5 L17 6 M14.2 8 C14.2 6.3 15.4 4.9 17 4.9 C18.6 4.9 19.8 6.3 19.8 8",
    "O12 8 4 M4.5 20.5 C4.5 16.8 7.8 14.8 12 14.8 C16.2 14.8 19.5 16.8 19.5 20.5",
    "O12 12 8.8 M5.8 5.8 L18.2 18.2",
    "M4.5 12.5 L9.8 17.8 L19.5 7",
    "M5.5 5.5 L18.5 18.5 M18.5 5.5 L5.5 18.5",
    "M14.5 4.5 L7 12 L14.5 19.5",
    "M9.5 5.5 L16 12 L9.5 18.5",
    "M12 4.5 L12 19.5 M4.5 12 L19.5 12",
    "M4 6.5 L20 6.5 M9 6.5 L9.6 3.5 L14.4 3.5 L15 6.5 M6 6.5 L7 20.5 L17 20.5 L18 6.5",
    "M4 9.5 L4 14.5 L7.5 14.5 L13 19 L13 5 L7.5 9.5 Z M16.5 9 C18.2 10.7 18.2 13.3 16.5 15 M19 6.2 C22.3 9.4 22.3 14.6 19 17.8",
    "M3.5 4.5 L20.5 4.5 L20.5 16.5 L11 16.5 L6.5 20.5 L6.5 16.5 L3.5 16.5 Z",
    "M12 15 L12 3 M7.5 7.2 L12 2.8 L16.5 7.2 M5 11.5 L5 20.5 L19 20.5 L19 11.5",
    "M4 20 L4.8 15.8 L16 4.6 L19.4 8 L8.2 19.2 Z M13.4 7.2 L16.8 10.6",
];

impl Sign {
    pub fn for_kind(kind: Kind) -> Self {
        match kind {
            Kind::Phone => Self::Phone,
            Kind::Tracker => Self::Tracker,
            Kind::Audio => Self::Audio,
            Kind::Watch => Self::Watch,
            Kind::Computer => Self::Computer,
            Kind::Tv => Self::Tv,
            Kind::Car => Self::Car,
            Kind::Hotspot | Kind::AccessPoint => Self::Wifi,
            Kind::Other => Self::Bluetooth,
        }
    }

    pub fn paint(self, painter: &Painter, center: Pos2, size: f32, color: Color32) {
        let u = size / 24.0;
        let at = |p: Pos2| center + (p - pos2(12.0, 12.0)) * u;
        let stroke = Stroke::new(1.8 * u, color);
        for part in &PARSED[self as usize] {
            match part {
                Part::Circle(c, r) => {
                    paint_ring(painter, at(*c), r * u, stroke);
                }
                Part::Path { points, corners, closed } => {
                    let line: Vec<_> = points.iter().map(|p| at(*p)).collect();
                    painter.add(if *closed {
                        Shape::closed_line(line, stroke)
                    } else {
                        Shape::line(line, stroke)
                    });
                    // Round ends and joints, which egui does not draw itself.
                    for c in corners {
                        painter.circle_filled(at(*c), stroke.width / 2.0, color);
                    }
                }
            }
        }
    }
}

enum Part {
    Circle(Pos2, f32),
    Path { points: Vec<Pos2>, corners: Vec<Pos2>, closed: bool },
}

static PARSED: LazyLock<Vec<Vec<Part>>> = LazyLock::new(|| PATHS.iter().map(|p| parse(p)).collect());

fn parse(source: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut words = source.split(' ').peekable();
    while let Some(word) = words.next() {
        let (command, first) = word.split_at(1);
        let mut n: Vec<f32> = first.parse().into_iter().collect();
        while let Some(v) = words.peek().and_then(|w| w.parse().ok()) {
            n.push(v);
            words.next();
        }
        if command == "O" {
            parts.push(Part::Circle(pos2(n[0], n[1]), n[2]));
            continue;
        }
        if command == "M" {
            let start = pos2(n[0], n[1]);
            parts.push(Part::Path { points: vec![start], corners: vec![start], closed: false });
            continue;
        }
        let Some(Part::Path { points, corners, closed }) = parts.last_mut() else { continue };
        match command {
            "L" => {
                points.push(pos2(n[0], n[1]));
                corners.push(pos2(n[0], n[1]));
            }
            "C" => {
                let from = points[points.len() - 1];
                let c = [from, pos2(n[0], n[1]), pos2(n[2], n[3]), pos2(n[4], n[5])].map(Pos2::to_vec2);
                for i in 1..=14 {
                    let t = i as f32 / 14.0;
                    let s = 1.0 - t;
                    let p = c[0] * (s * s * s) + c[1] * (3.0 * s * s * t) + c[2] * (3.0 * s * t * t) + c[3] * (t * t * t);
                    points.push(p.to_pos2());
                }
                corners.push(c[3].to_pos2());
            }
            _ => *closed = true,
        }
    }
    parts
}

/// Centred on the radius. egui puts the stroke outside of it.
fn paint_ring(painter: &Painter, center: Pos2, radius: f32, stroke: Stroke) {
    painter.circle_stroke(center, radius - stroke.width / 2.0, stroke);
}

/// The mark: a surveyor's sighting target on its staff.
pub fn paint_mark(painter: &Painter, center: Pos2, height: f32, color: Color32) {
    let u = height / 60.0;
    let r = 20.0 * u;
    paint_ring(painter, center, r, Stroke::new(6.0 * u, color));
    let half = (0..=40).map(|i| {
        let a = std::f32::consts::PI * (0.5 + i as f32 / 40.0);
        center + vec2(a.cos(), a.sin()) * r
    });
    painter.add(Shape::convex_polygon(half.collect(), color, Stroke::NONE));
    painter.rect_filled(Rect::from_center_size(center, vec2(6.0 * u, height)), 0.0, color);
}

/// The disc fills the ring as the signal gets stronger.
pub fn paint_target(painter: &Painter, rect: Rect, fill: f32, color: Color32, disc: Color32) {
    let c = rect.center();
    let r = rect.size().min_elem() * 0.38;
    let pen = Stroke::new(5.0, color);
    if fill > 0.0 {
        painter.circle_filled(c, r * fill, disc);
    }
    paint_ring(painter, c, r, pen);
    for side in [-1.0, 1.0] {
        painter.line_segment([c + vec2(0.0, side * r * 1.28), c + vec2(0.0, side * r)], pen);
    }
}
