//! Taps through the app the way a person would. With SHOTS=folder each screen
//! is also saved as a picture, drawn in memory: no window is opened.

mod common;

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use backsight::core::models::Relation;
use backsight::state::Phase;
use backsight::ui::{Gui, Screen, Stage};
use common::*;
use egui::epaint::{ClippedShape, ImageData, Primitive, Shape};
use egui::{Color32, Event, FullOutput, Modifiers, PointerButton, Pos2, Rect, TextureId, pos2, vec2};
use serde_json::{Value, json};

struct Hand {
    p: Phone,
    gui: Gui,
    stage: Stage,
    screen: Screen,
    time: f64,
    last: Vec<ClippedShape>,
    textures: HashMap<TextureId, ([usize; 2], Vec<Color32>)>,
    minutes: i64,
}

fn saved(lock: bool) -> Vec<u8> {
    json!({"version": 1,
        "settings": {"accepted": true, "lock": lock, "hide": false, "number": null, "contacts": [
            {"name": "Meera Nair", "number": "+919880012345"}, {"name": "Arjun Rao", "number": "+919845098450"}]},
        "sensitivity": "balanced", "days": 7, "started": noon(),
        "engine": {"devices": [], "places": [], "path": [], "watched": [], "place": 0, "nextPlace": 1, "nextKey": 1}})
    .to_string()
    .into()
}

fn screen() -> Screen {
    Screen {
        width: 390.0,
        height: 844.0,
        density: 2.0,
        scales: [1.0; 5],
        bars: [0.0; 4],
        keyboard: 0.0,
        dark: false,
        still: false,
    }
}

impl Hand {
    fn new(vault: Option<Vec<u8>>, screen: Screen) -> Self {
        let mut p = Phone::new(vault);
        p.says = vec![("wifiInfo", true, json!({"connected": true, "ssid": "Third Wave Coffee",
            "bssid": "9c:53:22:0a:41:7e", "ip": "192.168.1.24", "gateway": "192.168.1.1", "prefix": 24,
            "dns": ["192.168.1.1"], "linkMbps": 433, "freq": 5180}))];
        let mut h = Self {
            p,
            gui: Gui::default(),
            stage: Stage::new(),
            screen,
            time: 0.0,
            last: vec![],
            textures: HashMap::new(),
            minutes: 0,
        };
        h.settle();
        h
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 0.03;
        let mut out = self.stage.frame(&mut self.gui, &mut self.p.app, &self.screen, events, self.time);
        self.p.run();
        self.last = std::mem::take(&mut out.shapes);
        for (id, delta) in out.textures_delta.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (*id, d))) {
            let ImageData::Color(image) = &delta.image;
            let (size, from) = (image.size(), image.pixels());
            match delta.pos {
                None => {
                    self.textures.insert(id, (size, from.to_vec()));
                }
                Some([x, y]) => {
                    let (full, pixels) = self.textures.get_mut(&id).unwrap();
                    for (row, line) in from.chunks_exact(size[0]).enumerate() {
                        let to = (y + row) * full[0] + x;
                        pixels[to..to + size[0]].copy_from_slice(line);
                    }
                }
            }
        }
        out.textures_delta.clear();
        out
    }

    fn settle(&mut self) {
        for _ in 0..40 {
            self.frame(vec![]);
        }
    }

    /// Everything readable, with where it is.
    fn texts(&self) -> Vec<(String, Rect)> {
        fn walk(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Vec(all) => all.iter().for_each(|s| walk(s, clip, out)),
                Shape::Text(t) => {
                    let r = t.galley.rect.translate(t.pos.to_vec2());
                    if clip.intersects(r) && t.opacity_factor > 0.0 {
                        out.push((t.galley.text().to_owned(), r));
                    }
                }
                _ => {}
            }
        }
        let mut out = vec![];
        self.last.iter().for_each(|s| walk(&s.shape, s.clip_rect, &mut out));
        out
    }

    fn sees(&self, part: &str) -> bool {
        self.texts().iter().any(|(t, _)| t.contains(part))
    }

    fn touch(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn drag(&mut self, by: f32) {
        let from = pos2(self.screen.width / 2.0, self.screen.height * if by < 0.0 { 0.7 } else { 0.3 });
        self.frame(vec![Event::PointerMoved(from), Self::touch(from, true)]);
        for i in 1..=8 {
            self.frame(vec![Event::PointerMoved(from + vec2(0.0, by * i as f32 / 8.0))]);
        }
        // Held still at the end, so that it does not fly on.
        for _ in 0..8 {
            self.frame(vec![]);
        }
        self.frame(vec![Self::touch(from + vec2(0.0, by), false), Event::PointerGone]);
        self.settle();
    }

    fn tap(&mut self, text: &str) {
        for _ in 0..30 {
            let room = Rect::from_min_max(pos2(0.0, 0.0), pos2(self.screen.width, self.screen.height));
            let found = self.texts().into_iter().rev().find(|(t, r)| t == text && room.contains(r.center()));
            if let Some((_, r)) = found {
                let at = r.center();
                self.frame(vec![Event::PointerMoved(at), Self::touch(at, true)]);
                self.frame(vec![Self::touch(at, false), Event::PointerGone]);
                self.settle();
                return;
            }
            self.drag(-150.0);
        }
        panic!("“{text}” is nowhere: {:?}", self.texts().iter().map(|t| &t.0).collect::<Vec<_>>());
    }

    fn back(&mut self) {
        assert!(self.gui.back(&mut self.p.app));
        self.settle();
    }

    /// The same walk as in the tests of the Flutter version.
    fn walk(&mut self, minutes: i64) {
        for s in (0..minutes * 60).step_by(15) {
            let t = self.p.clock.fetch_add(15_000, Ordering::Relaxed) + 15_000;
            let m = (t - noon()) as f64 / 60_000.0;
            let walked = 75.0 * (m - if m > 16.0 { (m - 16.0).clamp(0.0, 6.0) } else { 0.0 });
            let north = walked.min(900.0);
            let east = if walked < 900.0 { 0.0 } else { (walked - 900.0) * 0.9 - (walked - 1500.0).max(0.0) * 0.3 };
            self.p.event(json!({"type": "fix", "t": t, "lat": 12.9716 + north / 111195.0 + east / 500000.0,
                "lon": 77.5946 + east / 108000.0, "acc": 9.0, "speed": 1.3}));
            let b = |id: String, rssi: i64, name: Option<&str>, kind: &str, company: Option<i64>, mfr: Option<String>| {
                json!({"id": id, "rssi": rssi, "addrType": kind, "name": name, "company": company, "mfr": mfr,
                    "services": [], "serviceData": {}})
            };
            let mut items = vec![];
            if m > 6.0 {
                let id = "D4:3A:2C:91:0F:5E".into();
                items.push(b(id, -58 - s % 60 / 15 * 3, Some("Galaxy A54"), "static", Some(0x75), None));
            }
            if m > 19.0 {
                items.push(b("E1:77:10:42:AB:09".into(), -71, Some("OnePlus Buds 3"), "static", None, None));
            }
            if m < 5.0 {
                let tag = format!("121910{}", "00".repeat(24));
                items.push(b("C2:10:93:77:01:44".into(), -80, None, "static", Some(0x4c), Some(tag)));
            }
            let id = format!("C8:55:{:02x}:01:02:03", (m / 3.0) as i64);
            items.push(b(id, -77, None, "resolvable", Some(0x4c), Some("1005011c2a3b44".into())));
            let id = format!("F0:12:33:0A:{:02x}:99", (m / 5.0) as i64);
            items.push(b(id, -84, Some("boAt Airdopes 141"), "static", None, None));
            self.p.event(json!({"type": "ble", "t": t, "items": items}));
            if s % 30 == 0 {
                let mut nets: Vec<Value> = ["Third Wave Coffee", "ACT_5G_2217", "Airtel_Zerotouch", "HDFC-Guest"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| json!({"bssid": format!("9c:53:22:0a:{:02x}:0{i}", (walked / 300.0) as i64),
                        "ssid": n, "rssi": -55 - i as i64 * 9, "freq": if i % 2 == 0 { 5180 } else { 2437 },
                        "security": "WPA2"}))
                    .collect();
                nets.push(json!({"bssid": "62:a1:0c:55:01:07", "ssid": "Redmi Note 13",
                    "rssi": if m > 24.0 { -66 } else { -99 }, "freq": 2437, "security": "WPA2"}));
                self.p.event(json!({"type": "wifi", "t": t, "items": nets}));
            }
        }
        self.minutes += minutes;
        self.settle();
    }

    fn shoot(&mut self, name: &str) {
        let Ok(dir) = std::env::var("SHOTS") else { return };
        let d = self.screen.density;
        let (w, h) = ((self.screen.width * d) as usize, (self.screen.height * d) as usize);
        let mut px = vec![[0f32; 3]; w * h];
        for part in self.stage.ctx.tessellate(self.last.clone(), d) {
            let Primitive::Mesh(mesh) = part.primitive else { continue };
            let (size, texels) = &self.textures[&mesh.texture_id];
            let clip = Rect::from_min_max((part.clip_rect.min.to_vec2() * d).to_pos2(), (part.clip_rect.max.to_vec2() * d).to_pos2());
            for t in mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
                let q = v.map(|v| (v.pos.to_vec2() * d).to_pos2());
                let area = (q[1] - q[0]).x * (q[2] - q[0]).y - (q[1] - q[0]).y * (q[2] - q[0]).x;
                if area == 0.0 {
                    continue;
                }
                let bounds = Rect::from_points(&q).intersect(clip);
                let (x0, x1) = (bounds.min.x.floor().max(0.0) as usize, (bounds.max.x.ceil().max(0.0) as usize).min(w));
                let (y0, y1) = (bounds.min.y.floor().max(0.0) as usize, (bounds.max.y.ceil().max(0.0) as usize).min(h));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let c = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        if !clip.contains(c) {
                            continue;
                        }
                        let side = |a: Pos2, b: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
                        let k = [side(q[1], q[2]) / area, side(q[2], q[0]) / area, side(q[0], q[1]) / area];
                        // An edge shared by two triangles belongs to one of them.
                        let owns = |a: Pos2, b: Pos2| {
                            let e = (b - a) * area.signum();
                            e.y < 0.0 || (e.y == 0.0 && e.x > 0.0)
                        };
                        let edges = [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])];
                        if k.iter().zip(edges).any(|(k, (a, b))| *k < 0.0 || (*k == 0.0 && !owns(a, b))) {
                            continue;
                        }
                        let mix = |f: &dyn Fn(usize) -> f32| k[0] * f(0) + k[1] * f(1) + k[2] * f(2);
                        let u = mix(&|i| v[i].uv.x) * size[0] as f32 - 0.5;
                        let r = mix(&|i| v[i].uv.y) * size[1] as f32 - 0.5;
                        let mut tex = [0f32; 4];
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let fx = u - u.floor();
                            let fy = r - r.floor();
                            let k = (if dx == 1 { fx } else { 1.0 - fx }) * (if dy == 1 { fy } else { 1.0 - fy });
                            let tx = (u.floor() as i64 + dx).clamp(0, size[0] as i64 - 1) as usize;
                            let ty = (r.floor() as i64 + dy).clamp(0, size[1] as i64 - 1) as usize;
                            let c = texels[ty * size[0] + tx].to_array();
                            (0..4).for_each(|i| tex[i] += k * c[i] as f32 / 255.0);
                        }
                        let col = |n: usize| mix(&|i| v[i].color.to_array()[n] as f32 / 255.0) * tex[n];
                        let a = col(3);
                        let at = &mut px[y * w + x];
                        (0..3).for_each(|n| at[n] = col(n) + at[n] * (1.0 - a));
                    }
                }
            }
        }
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(format!("{dir}/{name}.png")).unwrap();
        let mut png = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        png.set_color(png::ColorType::Rgb);
        let bytes: Vec<u8> = px.iter().flatten().map(|v| (v * 255.0 + 0.5) as u8).collect();
        png.write_header().unwrap().write_image_data(&bytes).unwrap();
    }
}

#[test]
fn first_run() {
    let mut h = Hand::new(None, screen());
    h.shoot("01-welcome");
    h.tap("I accept the terms");
    assert!(!h.p.app.settings.accepted);
    h.shoot("02-location");
    h.tap("Agree");
    assert_eq!(h.p.app.phase, Phase::Ready);
    h.shoot("03-off");
}

#[test]
fn a_tail_from_alarm_to_block() {
    let mut h = Hand::new(Some(saved(false)), screen());
    h.tap("Start");
    assert!(h.p.app.hello.running);
    h.walk(4);
    assert!(h.sees("No tail found"));
    h.shoot("04-clear");
    h.walk(14);
    h.shoot("05-sticking");
    h.walk(18);
    assert!(h.sees("You’ve got a tail"));
    assert_eq!(h.p.did("alert").len(), 1);
    h.shoot("06-tail");
    h.tap("Check it");
    h.shoot("07-device");
    h.tap("Get help");
    assert!(h.sees("Siren"));
    h.shoot("07b-help");
    h.back();
    h.tap("Block");
    h.shoot("08-block");
    h.tap("Block");
    let d = h.p.app.engine.devices.values().find(|d| d.name.as_deref() == Some("Galaxy A54")).unwrap();
    assert_eq!(d.relation, Relation::Blocked);
    h.tap("Send the evidence");
    assert!(h.p.did("share")[0]["text"].as_str().unwrap().contains("Address: D4:3A:2C:91:0F:5E"));
    h.drag(500.0);
    h.tap("Find it");
    h.shoot("09-find");
}

#[test]
fn trusting_a_device_clears_the_alarm() {
    let mut h = Hand::new(Some(saved(false)), screen());
    h.tap("Start");
    h.walk(36);
    h.tap("I know it");
    h.shoot("10-known");
    h.tap("Someone with me");
    assert!(!h.sees("You’ve got a tail"));
    assert!(!h.p.did("cancelAlert").is_empty());
}

#[test]
fn nearby_network_sos_and_settings() {
    let mut h = Hand::new(Some(saved(false)), screen());
    h.tap("Start");
    h.walk(36);
    h.tap("Nearby");
    h.shoot("11-nearby");
    h.tap("Wi-Fi");
    h.shoot("12-wifi");
    h.tap("My network");
    assert!(h.sees("192.168.1.24"));
    h.shoot("13-network");
    h.tap("SOS");
    h.shoot("14-sos");
    h.tap("Call 112");
    assert_eq!(h.p.did("dial")[0]["number"], "112");
    h.tap("Text my position");
    assert!(h.p.did("sms")[0]["body"].as_str().unwrap().contains("https://maps.google.com/?q=12.9"));
    h.tap("Siren");
    h.tap("Kill the siren");
    assert_eq!(h.p.did("siren").last().unwrap()["on"], false);
    h.tap("If you’re being followed");
    h.shoot("15-safety");
    h.back();
    h.tap("Settings");
    h.shoot("16-settings");
    h.tap("High");
    h.tap("Export everything");
    assert_eq!(h.p.did("exportFile")[0]["name"], "backsight-2026-12-27.json");
    h.tap("Erase everything");
    h.tap("Erase");
    assert_eq!(h.p.app.phase, Phase::Welcome);
}

#[test]
fn typing_a_contact() {
    let mut h = Hand::new(Some(saved(false)), screen());
    h.tap("SOS");
    h.tap("Add a contact");
    h.shoot("17-contact");
    let asked = h.p.did("keyboard").len();
    assert!(asked > 0, "the keyboard comes up by itself");
    h.gui.typed("Asha".into(), 4, 4);
    h.settle();
    assert!(h.sees("Asha"), "{:?} {:?}", h.texts(), h.p.did("keyboard"));
    // The caret must not be sent back in answer to typing, or it jumps.
    assert_eq!(h.p.did("keyboard").iter().filter(|k| k["fresh"] == true).count(), 1);
}

#[test]
fn the_lock_covers_everything() {
    let mut h = Hand::new(Some(saved(true)), screen());
    assert_eq!(h.p.app.phase, Phase::Ready, "asks by itself, and the phone said yes");
    h.p.says.push(("authenticate", true, json!(false)));
    h.p.app.hidden(0);
    h.p.app.shown(31_000);
    h.settle();
    h.shoot("23-locked");
    assert_eq!(h.p.app.phase, Phase::Locked);
    assert!(!h.gui.back(&mut h.p.app));
    h.p.says.pop();
    h.tap("Unlock");
    assert_eq!(h.p.app.phase, Phase::Ready);
}

fn everything(dark: bool, screen: Screen, name: &str) {
    let mut h = Hand::new(Some(saved(false)), Screen { dark, ..screen });
    h.shoot(&format!("{name}-off"));
    h.tap("Start");
    h.walk(36);
    h.shoot(&format!("{name}-tail"));
    for t in ["Nearby", "SOS", "Settings"] {
        h.tap(t);
        h.shoot(&format!("{name}-{t}"));
    }
    h.tap("Now");
    h.tap("Check it");
    h.shoot(&format!("{name}-device"));
}

#[test]
fn dark() {
    everything(true, screen(), "20-dark");
}

#[test]
fn small_phone_with_large_text() {
    everything(false, Screen { width: 320.0, height: 640.0, scales: [2.0; 5], ..screen() }, "30-large");
}
