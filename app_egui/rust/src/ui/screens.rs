use egui::{Align, Id, Rect, Ui, pos2, vec2};

use super::alongside::{alongside, path_for, trail};
use super::icons::{Sign, paint_mark, paint_target};
use super::parts::{Button, End, Line, SIDE, Tap, Tone};
use super::theme::{Look, Type, YELLOW};
use super::Gui;
use crate::core::models::*;
use crate::core::report::{count, evidence, span, when};
use crate::state::{Access, App};

/// A screen opened on top of the tabs. Those about a device hold a copy of it,
/// because the live record can be dropped or joined to another meanwhile.
pub enum Page {
    Device(Box<Device>),
    Find(Box<Device>),
    Sos,
    Legal(Legal),
    Limits,
    Licences,
    Licence(usize),
    Kept { blocked: bool },
}

#[derive(Clone, Copy)]
pub enum Legal {
    Terms,
    Privacy,
    Safety,
}

impl Legal {
    fn text(self) -> &'static str {
        match self {
            Self::Terms => include_str!("../../assets/legal/terms.md"),
            Self::Privacy => include_str!("../../assets/legal/privacy.md"),
            Self::Safety => include_str!("../../assets/legal/safety.md"),
        }
    }
}

/// A question or a short form that slides up from the bottom.
pub enum Panel {
    Known(Box<Device>),
    Block(Box<Device>),
    Rename(Box<Device>, String),
    Forget(Box<Device>),
    AddContact { name: String, number: String },
    RemoveContact(Contact),
    AddPlace { place: u32, name: String },
    Number(String),
    Erase,
    NoScreenLock,
}

/// Made by tool/licences.mjs: "=== name" and then the text.
fn licences() -> Vec<(&'static str, &'static str)> {
    include_str!("../../assets/licences.txt")
        .split("=== ")
        .filter_map(|part| part.split_once('\n'))
        .map(|(name, text)| (name.trim(), text.trim()))
        .collect()
}

fn capital(t: &str) -> String {
    let mut chars = t.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

fn refresh(app: &App, held: &mut Box<Device>) {
    if let Some(live) = app.engine.find(held).and_then(|n| app.engine.devices.get(&n)) {
        **held = live.clone();
    }
}

fn relation(d: &Device) -> Option<&'static str> {
    match d.relation {
        Relation::Mine => Some("Yours"),
        Relation::Friend => Some("With you"),
        _ => None,
    }
}

impl Gui {
    // The four tabs

    pub(super) fn now(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect, id: Id) {
        let now = app.now();
        let running = app.hello.running;
        let worst = app
            .findings
            .iter()
            .find(|f| f.level != Level::Watch)
            .and_then(|f| Some((*f, app.engine.devices.get(&f.device)?.clone())));
        let watch = app.findings.iter().filter(|f| f.level == Level::Watch).count();
        let (title, detail) = match &worst {
            Some((f, d)) if f.level == Level::Blocked => {
                (format!("{} is back", d.title()), "You blocked it. It’s near you now.".to_owned())
            }
            Some((f, d)) => (
                "You’ve got a tail".to_owned(),
                format!(
                    "{}. {}. Could be someone on your route. Check it.",
                    d.title(),
                    capital(&evidence(f))
                ),
            ),
            None if !running => ("You’re not covered".into(), "Turn it on before you move.".into()),
            None if watch > 0 => (
                if watch == 1 { "One is sticking with you".into() } else { format!("{watch} are sticking with you") },
                "Too early to call. Keep moving.".into(),
            ),
            None => ("No tail found".into(), since(app, now)),
        };

        let button = if running { Button::new("Stop") } else { Button::new("Start").tone(Tone::Main).tall() };
        let height = 8.0 + if running { 56.0_f32 } else { 72.0 }.max(k.line_height(Type::Strong) + 24.0) + 16.0;
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - height), area.max);
        let body = Rect::from_min_max(area.min, pos2(area.right(), foot.top()));
        k.column(ui, id, body, (32.0, 24.0), |ui| {
            let color = if worst.is_some() { k.p.alarm } else { k.p.ink };
            k.write(ui, &title, Type::Statement, color);
            k.gap(ui, 12.0);
            k.body(ui, &detail);
            if let Some((_, d)) = &worst {
                k.gap(ui, 20.0);
                match k.pair(ui, Button::new("Check it").tone(Tone::Alarm), Button::new("I know it")) {
                    Some(0) => self.open(Page::Device(Box::new(d.clone()))),
                    Some(_) => self.ask(Panel::Known(Box::new(d.clone()))),
                    None => {}
                }
            }
            if let Some(problem) = &app.problem
                && k.notice(ui, problem, "Open settings")
            {
                app.open_settings("app");
            }
            let radio = match &app.hello {
                h if !h.running => None,
                h if !h.location => Some(("Location is off. Turn it on or this won’t work.", "location")),
                h if !h.bluetooth => {
                    Some(("Bluetooth is off. Phones and trackers are invisible without it.", "bluetooth"))
                }
                h if !h.wifi => Some(("Wi-Fi is off. Hotspots are invisible without it.", "wifi")),
                _ => None,
            };
            if let Some((text, page)) = radio
                && k.notice(ui, text, "Turn on")
            {
                app.open_settings(page);
            }
            if running && app.hello.permissions.notifications != Access::Granted {
                let text = "Notifications are off. A tail won’t reach you unless you’re looking at this screen.";
                if k.notice(ui, text, "Open settings") {
                    app.open_settings("app");
                }
            }
            k.gap(ui, 40.0);
            if running || !app.findings.is_empty() || !app.engine.watched.is_empty() {
                let tapped = alongside(k, ui, &app.engine, &app.findings, now);
                if let Some(d) = tapped.and_then(|n| app.engine.devices.get(&n)) {
                    self.open(Page::Device(Box::new(d.clone())));
                }
            } else {
                let (_, r) = ui.allocate_space(vec2(ui.available_width(), 300.0));
                paint_target(ui.painter(), r, 0.0, k.p.ink, YELLOW);
            }
            if running && app.findings.is_empty() {
                k.gap(ui, 24.0);
                k.soft(ui, "The bar is you. Each cut is a new place. Anything that stays with you shows up as a line under it.");
            }
        });
        let inner = Rect::from_min_max(foot.min + vec2(SIDE, 8.0), foot.max - vec2(SIDE, 16.0));
        if k.within(ui, id.with("foot"), inner, |ui| k.button(ui, button)) {
            if running {
                app.stop_watching();
            } else {
                app.start_watching();
            }
        }
    }

    pub(super) fn nearby(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect, id: Id) {
        let head = Rect::from_min_max(area.min + vec2(SIDE, 32.0), area.max - vec2(SIDE, 0.0));
        let (tapped, top) = k.within(ui, id.with("head"), head, |ui| {
            k.statement(ui, "Nearby");
            k.gap(ui, 16.0);
            let tapped = k.choice(ui, &["Bluetooth", "Wi-Fi", "My network"], self.view);
            (tapped, ui.next_widget_position().y + 12.0)
        });
        if let Some(view) = tapped {
            self.view = view;
            app.leave_network();
        }
        let body = Rect::from_min_max(pos2(area.left(), top), area.max);
        let id = id.with(self.view);
        if self.view == 2 {
            k.column(ui, id, body, (8.0, 24.0), |ui| network(ui, app, k));
            return;
        }
        let radio = if self.view == 1 { Radio::Wifi } else { Radio::Bluetooth };
        let now = app.now();
        let mut list: Vec<&Device> =
            app.engine.devices.values().filter(|d| d.radio == radio && now - d.last < 2 * 60_000).collect();
        // By time together. Signal jumps about and would keep moving the rows.
        list.sort_by_key(|d| (std::cmp::Reverse(d.sightings.len()), d.first));
        let open = k.column(ui, id, body, (4.0, 24.0), |ui| {
            if list.is_empty() {
                k.gap(ui, 12.0);
                k.body(
                    ui,
                    if app.hello.running {
                        "Nothing yet. First results take a few seconds."
                    } else {
                        "Not scanning. Hit Start on the first tab."
                    },
                );
            }
            let mut open = None;
            for d in list {
                let level = app.findings.iter().find(|f| Some(f.device) == d.number()).map(|f| f.level);
                let mut state = match d.relation {
                    Relation::Blocked => "Blocked".to_owned(),
                    _ => relation(d).map_or_else(|| format!("Heard for {}", span(d.sightings.len())), str::to_owned),
                };
                if d.kind == Kind::Tracker && d.away_from_owner && !d.known() {
                    state += ", away from its owner";
                }
                let title = d.title();
                let line = Line {
                    color: level.is_some_and(|l| l >= Level::Following).then_some(k.p.alarm),
                    id: Some(Id::unique(&d.key)),
                    ..Line::new(&title)
                        .detail(&state)
                        .sign(Sign::for_kind(d.kind))
                        .end(End::Bars(d.rssi))
                };
                if k.line(ui, line) == Tap::Line {
                    open = Some(d.clone());
                }
            }
            open
        });
        if let Some(d) = open {
            self.open(Page::Device(Box::new(d)));
        }
    }

    pub(super) fn sos_tab(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect, id: Id) {
        k.column(ui, id, area, (32.0, 32.0), |ui| {
            k.statement(ui, "Get out, get help");
            k.gap(ui, 12.0);
            self.sos(ui, app, k);
        });
    }

    fn sos(&mut self, ui: &mut Ui, app: &mut App, k: &Look) {
        k.body(ui, "Don’t go home. Go where there are people and staff.");
        k.gap(ui, 28.0);
        let number = app.emergency_number();
        let call = format!("Call {number}");
        if k.button(ui, Button::new(&call).tone(Tone::Alarm).tall().sign(Sign::Phone)) {
            app.call(&number);
        }
        if let Some(problem) = &app.outbound {
            k.gap(ui, 12.0);
            k.write(ui, problem, Type::Body, k.p.alarm);
        }
        k.gap(ui, 12.0);
        if k.button(ui, siren(app).tall()) {
            app.set_siren(!app.siren);
        }
        k.gap(ui, 12.0);
        let text = if app.locating { "Getting your position" } else { "Text my position" };
        let alone = app.settings.contacts.is_empty();
        let mut add = false;
        if k.button(ui, Button::new(text).tall().sign(Sign::Message)) {
            if alone {
                add = true;
            } else {
                app.text_position();
            }
        }
        k.gap(ui, 12.0);
        match app.last_fix.filter(|_| app.position_is_fresh()) {
            _ if alone => k.soft(ui, "Add a contact first."),
            Some(f) => {
                k.soft(ui, &format!("Sends your position from {}. You press send.", when(f.t, app.now())));
            }
            None => k.soft(ui, "Gets your position first. You press send."),
        }
        k.heading(ui, "Your people");
        let mut call = None;
        for c in &app.settings.contacts {
            let line = Line { removable: true, ..Line::new(&c.name).detail(&c.number).sign(Sign::Person) };
            match k.line(ui, line) {
                Tap::Line => call = Some(c.number.clone()),
                Tap::Remove => self.ask(Panel::RemoveContact(c.clone())),
                Tap::None => {}
            }
        }
        if let Some(number) = call {
            app.call(&number);
        }
        add |= k.line(ui, Line::new("Add a contact").sign(Sign::Add)) == Tap::Line;
        if add {
            self.ask(Panel::AddContact { name: String::new(), number: String::new() });
        }
        k.heading(ui, "Know the drill");
        let drill = Line::new("If you’re being followed").sign(Sign::Nearby).end(End::Forward);
        if k.line(ui, drill) == Tap::Line {
            self.open(Page::Legal(Legal::Safety));
        }
    }

    pub(super) fn settings(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect, id: Id) {
        k.column(ui, id, area, (32.0, 32.0), |ui| {
            k.statement(ui, "Settings");
            k.heading(ui, "Sensitivity");
            let at = Sensitivity::ALL.iter().position(|s| *s == app.engine.sensitivity).unwrap_or(1);
            if let Some(i) = k.choice(ui, &Sensitivity::ALL.map(Sensitivity::label), at) {
                app.set_sensitivity(Sensitivity::ALL[i]);
            }
            k.gap(ui, 12.0);
            k.soft(ui, app.engine.sensitivity.detail());

            k.heading(ui, "Devices");
            let number = |n: usize| if n == 0 { "None".to_owned() } else { n.to_string() };
            let trusted = number(app.engine.devices.values().filter(|d| d.known()).count());
            let blocked = number(app.engine.devices.values().filter(|d| d.relation == Relation::Blocked).count());
            if k.link(ui, "Trusted", Some(&trusted)) {
                self.open(Page::Kept { blocked: false });
            }
            if k.link(ui, "Blocked", Some(&blocked)) {
                self.open(Page::Kept { blocked: true });
            }

            k.heading(ui, "Safe places");
            k.soft(ui, "Home, work. What’s near you there doesn’t count.");
            let safe: Vec<(u32, String)> = app
                .engine
                .places
                .values()
                .filter(|p| p.safe)
                .map(|p| (p.id, p.name.clone().unwrap_or_else(|| "Safe place".into())))
                .collect();
            for (place, name) in safe {
                let line = Line { removable: true, tappable: false, ..Line::new(&name) };
                if k.line(ui, line) == Tap::Remove {
                    app.set_safe(place, None);
                }
            }
            match app.engine.places.get(&app.engine.current_place_id()) {
                None => {
                    let line = Line { tappable: false, ..Line::new("Add this place").detail("Start scanning first") };
                    k.line(ui, line);
                }
                Some(here) if !here.safe => {
                    if k.line(ui, Line::new("Add this place").sign(Sign::Add)) == Tap::Line {
                        self.ask(Panel::AddPlace { place: here.id, name: "Home".into() });
                    }
                }
                Some(_) => {}
            }

            k.heading(ui, "Lock");
            let lock = Line::new("App lock").detail("Fingerprint, face or screen lock");
            if k.line(ui, lock.end(End::Switch(app.settings.app_lock))) == Tap::Line {
                app.set_app_lock(!app.settings.app_lock);
            }
            let hide = Line::new("Hide screen contents").detail("Blocks screenshots and hides it in recent apps");
            if k.line(ui, hide.end(End::Switch(app.settings.hide_screen))) == Tap::Line {
                app.set_hide_screen(!app.settings.hide_screen);
            }

            k.heading(ui, "Emergency number");
            let whose = if app.settings.emergency_number.is_some() { "Set by you" } else { "Picked by country" };
            let number = app.emergency_number();
            if k.link(ui, &number, Some(whose)) {
                self.ask(Panel::Number(number));
            }

            k.heading(ui, "History");
            const DAYS: [i64; 3] = [1, 7, 30];
            let at = DAYS.iter().position(|d| *d == app.engine.retention_days).unwrap_or(1);
            if let Some(i) = k.choice(ui, &["1 day", "7 days", "30 days"], at) {
                app.set_retention(DAYS[i]);
            }
            k.gap(ui, 12.0);
            k.soft(ui, "Encrypted, on this phone only. Older records are deleted. No account, no cloud.");
            k.gap(ui, 8.0);
            let detail = app.outbound.clone().unwrap_or_else(|| "One file, not encrypted. Guard it.".into());
            if k.line(ui, Line::new("Export everything").sign(Sign::Share).detail(&detail)) == Tap::Line {
                app.export_all();
            }
            let erase = Line {
                detail: app.erase_problem.as_deref(),
                color: Some(k.p.alarm),
                ..Line::new("Erase everything").sign(Sign::Trash)
            };
            if k.line(ui, erase) == Tap::Line {
                self.ask(Panel::Erase);
            }

            k.heading(ui, "Fine print");
            if k.link(ui, "What it can’t do", None) {
                self.open(Page::Limits);
            }
            if k.link(ui, "Privacy policy", None) {
                self.open(Page::Legal(Legal::Privacy));
            }
            if k.link(ui, "Terms of use", None) {
                self.open(Page::Legal(Legal::Terms));
            }
            if k.link(ui, "Open source licences", None) {
                self.open(Page::Licences);
            }
            k.gap(ui, 24.0);
            k.soft(ui, &format!("Backsight {}, Rust and egui", app.hello.version));
        });
    }

    // Before and instead of the tabs

    pub(super) fn welcome(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect) {
        let least = |h: f32| h.max(k.line_height(Type::Heading) + 24.0);
        let height = 8.0 + least(72.0) + 16.0 + if self.second_welcome { 12.0 + least(56.0) } else { 0.0 };
        let foot = Rect::from_min_max(pos2(area.left() + SIDE, area.bottom() - height + 8.0), area.max - vec2(SIDE, 0.0));
        let body = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - height));
        let id = Id::unique(("welcome", self.second_welcome));
        k.column(ui, id, body, (40.0, 24.0), |ui| {
            if self.second_welcome {
                // Google Play requires this wording before the location prompt.
                k.statement(ui, "Your location");
                k.gap(ui, 16.0);
                k.body(ui, "Backsight collects location data to enable repeat-device alerts and sighting records, even when the app is closed or not in use, while scanning is on. It also records Bluetooth and Wi-Fi signals from devices around you.");
                k.gap(ui, 16.0);
                k.body(ui, "This stays on your phone. Press Stop to end it.");
                return;
            }
            let (_, r) = ui.allocate_space(vec2(104.0, 104.0));
            paint_mark(ui.painter(), r.center(), 104.0, k.p.ink);
            k.gap(ui, 32.0);
            k.statement(ui, "Know who’s behind you");
            k.gap(ui, 16.0);
            k.body(ui, "Phones, trackers and hotspots give off radio signals. Backsight listens. If the same one keeps turning up wherever you go, you hear about it.");
            k.gap(ui, 16.0);
            k.body(ui, "It isn’t proof, and it won’t catch everyone. In danger, call the police first. You must be 18 or over.");
            k.gap(ui, 24.0);
            if k.link(ui, "Terms of use", None) {
                self.open(Page::Legal(Legal::Terms));
            }
            if k.link(ui, "Privacy policy", None) {
                self.open(Page::Legal(Legal::Privacy));
            }
        });
        k.within(ui, id.with("foot"), foot, |ui| {
            if !self.second_welcome {
                self.second_welcome = k.button(ui, Button::new("I accept the terms").tone(Tone::Main).tall());
                return;
            }
            if k.button(ui, Button::new("Agree").tone(Tone::Main).tall()) {
                app.agree();
            }
            k.gap(ui, 12.0);
            if k.button(ui, Button::new("Not now")) {
                app.accept();
            }
        });
    }

    pub(super) fn locked(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect) {
        let inner = area.shrink(24.0);
        // From the bottom up. Drawn from the height it had in the last frame.
        let id = Id::unique("locked");
        let height = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(260.0);
        let middle = pos2(inner.center().x, (inner.top() + inner.bottom() - height) / 2.0);
        paint_mark(ui.painter(), middle, 120.0, k.p.ink);
        let foot = Rect::from_min_max(pos2(inner.left(), (inner.bottom() - height).max(inner.top())), inner.max);
        let used = k.within(ui, id, foot, |ui| {
            for problem in [&app.lock_problem, &app.outbound].into_iter().flatten() {
                k.write(ui, problem, Type::Body, k.p.alarm);
                k.gap(ui, 16.0);
            }
            if app.lock_problem.is_none() {
                if k.button(ui, Button::new("Unlock").tone(Tone::Main).tall()) {
                    app.unlock();
                }
            } else if k.button(ui, Button::new("Set a screen lock").tone(Tone::Main)) {
                app.open_settings("security");
            }
            k.gap(ui, 12.0);
            let number = app.emergency_number();
            if k.button(ui, Button::new(&format!("Call {number}")).sign(Sign::Phone)) {
                app.call(&number);
            }
            k.gap(ui, 12.0);
            if k.button(ui, siren(app).tone(Tone::Plain)) {
                app.set_siren(!app.siren);
            }
            ui.min_rect().height()
        });
        if (used - height).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, used));
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn damaged(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect) {
        k.column(ui, Id::unique("damaged"), area, (area.height() * 0.25, 24.0), |ui| {
            k.statement(ui, "Your records won’t open");
            k.gap(ui, 12.0);
            k.body(ui, "The file is damaged or its key is gone. Nothing has been deleted. Restart the phone and try once more. If that fails, erase and start over.");
            k.gap(ui, 40.0);
            if k.button(ui, Button::new("Try again").tone(Tone::Main)) {
                app.load();
            }
            k.gap(ui, 12.0);
            if k.button(ui, Button::new("Erase and start over").tone(Tone::Alarm)) {
                self.ask(Panel::Erase);
            }
            if let Some(problem) = &app.erase_problem {
                k.gap(ui, 12.0);
                k.write(ui, problem, Type::Body, k.p.alarm);
            }
        });
    }

    // On top of the tabs

    pub(super) fn page(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect, visit: u64, page: &mut Page) {
        let id = Id::unique(("page", visit));
        let back = Rect::from_min_size(area.min + vec2(8.0, 4.0), vec2(48.0, 48.0));
        let (closed, painter) = k.press(ui, back, id.with("back"), true);
        Sign::Back.paint(&painter, back.center(), 26.0, k.p.ink);
        if let Page::Device(d) | Page::Find(d) = page {
            refresh(app, d);
        }
        let title = match page {
            Page::Device(d) | Page::Find(d) => d.title(),
            Page::Sos => "Get out, get help".into(),
            Page::Legal(l) => l.text().lines().next().unwrap_or_default().trim_start_matches("# ").replace('\'', "’"),
            Page::Limits => "What it can’t do".into(),
            Page::Licences => "Open source licences".into(),
            Page::Licence(i) => licences().get(*i).map_or("", |l| l.0).into(),
            Page::Kept { blocked } => if *blocked { "Blocked" } else { "Trusted" }.into(),
        };
        let start = matches!(page, Page::Find(_)) && !app.hello.running;
        let foot = if start { 8.0 + 56.0_f32.max(k.line_height(Type::Strong) + 24.0) + 16.0 } else { 0.0 };
        let body = Rect::from_min_max(
            pos2(area.left(), back.bottom() + 4.0),
            pos2(area.right(), area.bottom() - foot),
        );
        k.column(ui, id, body, (4.0, 32.0), |ui| {
            k.write(ui, &title, Type::Title, k.p.ink);
            k.gap(ui, 16.0);
            match page {
                Page::Device(d) => self.device(ui, app, k, d),
                Page::Find(d) => find(ui, app, k, d),
                Page::Sos => self.sos(ui, app, k),
                Page::Legal(l) => legal(ui, k, l.text()),
                Page::Limits => {
                    for t in LIMITS {
                        k.body(ui, t);
                        k.gap(ui, 16.0);
                    }
                }
                Page::Licences => {
                    for (i, (name, _)) in licences().iter().enumerate() {
                        if k.line(ui, Line::new(name)) == Tap::Line {
                            self.open(Page::Licence(i));
                        }
                    }
                }
                Page::Licence(i) => {
                    for part in licences().get(*i).map_or("", |l| l.1).split("\n\n") {
                        k.body(ui, part);
                        k.gap(ui, 16.0);
                    }
                }
                Page::Kept { blocked } => self.kept(ui, app, k, *blocked),
            }
        });
        if start {
            let r = Rect::from_min_max(pos2(area.left() + SIDE, body.bottom() + 8.0), area.max - vec2(SIDE, 16.0));
            if k.within(ui, id.with("foot"), r, |ui| k.button(ui, Button::new("Start").tone(Tone::Main))) {
                app.start_watching();
            }
        }
        if closed {
            // Closed by the caller's stack once this one is back on it.
            self.close_asked = true;
        }
    }

    fn device(&mut self, ui: &mut Ui, app: &mut App, k: &Look, d: &Device) {
        let now = app.now();
        let f = app.engine.judge(d, now);
        let here = now - d.last < 60_000;
        let alarm = f.level >= Level::Following;
        let verdict = match (d.relation, f.level) {
            (Relation::Mine, _) => "Yours. No alarms.".into(),
            (Relation::Friend, _) => "With you. No alarms.".into(),
            (Relation::Blocked, _) if here => "Blocked, and near you now.".into(),
            (Relation::Blocked, _) => "Blocked. Alarm goes off the moment it’s near.".into(),
            (_, Level::Following) => format!("Moving with you: {}.", evidence(&f)),
            (_, Level::Watch) => format!("Sticking with you: {}. Too early to call.", evidence(&f)),
            _ => "Not following you.".to_owned(),
        };
        k.write(ui, &verdict, Type::Body, if alarm { k.p.alarm } else { k.p.ink });
        k.gap(ui, 24.0);
        let held = || Box::new(d.clone());
        if d.relation == Relation::Blocked {
            if k.button(ui, Button::new("Unblock")) {
                app.set_relation(d, Relation::Unknown);
            }
        } else if d.known() {
            if k.button(ui, Button::new("Stop trusting it")) {
                app.set_relation(d, Relation::Unknown);
            }
        } else {
            let block = Button::new("Block").sign(Sign::Block).tone(if alarm { Tone::Alarm } else { Tone::Plain });
            match k.pair(ui, block, Button::new("I know it").sign(Sign::Person)) {
                Some(0) => self.ask(Panel::Block(held())),
                Some(_) => self.ask(Panel::Known(held())),
                None => {}
            }
        }
        if alarm {
            k.gap(ui, 12.0);
            if k.button(ui, Button::new("Get help").sign(Sign::Sos)) {
                self.open(Page::Sos);
            }
        }
        k.gap(ui, 32.0);
        let path = path_for(&app.engine, d);
        if path.len() > 1 {
            trail(k, ui, &path, d);
            k.gap(ui, 12.0);
            k.soft(ui, "Heavy line: it was with you. Dot: where you are.");
            k.gap(ui, 16.0);
        }
        let seen = if here {
            "Signal gets stronger as you close in".into()
        } else {
            format!("Out of range since {}", when(d.last, now))
        };
        if k.line(ui, Line::new("Find it").sign(Sign::Now).detail(&seen).end(End::Forward)) == Tap::Line {
            self.open(Page::Find(held()));
        }
        let send = Line::new("Send the evidence").sign(Sign::Share).detail("Times, places and signal, as text");
        if k.line(ui, send) == Tap::Line {
            app.send_report(d);
        }
        if let Some(problem) = &app.outbound {
            k.write(ui, problem, Type::Body, k.p.alarm);
        }
        if k.line(ui, Line::new("Rename").sign(Sign::Pencil)) == Tap::Line {
            let name = d.label.clone().or(d.name.clone()).unwrap_or_default();
            self.ask(Panel::Rename(held(), name));
        }
        if k.line(ui, Line::new("Delete its history").sign(Sign::Trash)) == Tap::Line {
            self.ask(Panel::Forget(held()));
        }

        k.heading(ui, "Details");
        let mut fact = |name: &str, value: &str| k.fact(ui, name, value, 8.0);
        fact("Type", d.kind.label());
        if let Some(maker) = &d.maker {
            fact("Made by or for", maker);
        }
        if d.kind == Kind::Tracker {
            fact("Its owner", if d.away_from_owner { "Not with it" } else { "Nearby, or it isn’t saying" });
        }
        let radio = match (d.radio, d.channel_freq) {
            (Radio::Bluetooth, _) => "Bluetooth",
            (_, None) => "Wi-Fi",
            (_, Some(..3000)) => "Wi-Fi, 2.4 GHz",
            (_, Some(..5925)) => "Wi-Fi, 5 GHz",
            _ => "Wi-Fi, 6 GHz",
        };
        fact("Radio", radio);
        if let Some(security) = &d.security {
            fact("Security", security);
        }
        fact("Address", &d.radio_id.to_uppercase());
        if d.address_changes > 0 {
            fact("Address changes", &format!("{}, joined by matching signals", d.address_changes));
        }
        fact("First heard", &when(d.first, now));
        fact("Last heard", &if here { "Now".into() } else { when(d.last, now) });
        fact("Signal", &format!("{} dBm", d.rssi));
        fact("Minutes heard", &d.sightings.len().to_string());
    }

    fn kept(&mut self, ui: &mut Ui, app: &App, k: &Look, blocked: bool) {
        let mut list = app
            .engine
            .devices
            .values()
            .filter(|d| if blocked { d.relation == Relation::Blocked } else { d.known() })
            .peekable();
        if list.peek().is_none() {
            k.body(
                ui,
                if blocked {
                    "Nothing blocked. Open a device and hit Block."
                } else {
                    "Nothing trusted yet. Open a device and tap \"I know it\"."
                },
            );
        }
        for d in list {
            let title = d.title();
            let line = Line {
                id: Some(Id::unique(("kept", &d.key))),
                ..Line::new(&title)
                    .sign(Sign::for_kind(d.kind))
                    .detail(relation(d).unwrap_or("Alarm on sight"))
                    .end(End::Forward)
            };
            if k.line(ui, line) == Tap::Line {
                self.open(Page::Device(Box::new(d.clone())));
            }
        }
    }

    /// Draws the panel's contents. False once it has done its job.
    pub(super) fn panel(&mut self, ui: &mut Ui, app: &mut App, k: &Look, panel: &mut Panel) -> bool {
        let title = |ui: &mut Ui, title: &str, text: &str| {
            k.write(ui, title, Type::Title, k.p.ink);
            if !text.is_empty() {
                k.gap(ui, 8.0);
                k.body(ui, text);
            }
            k.gap(ui, 24.0);
        };
        // Gives true or false once one of the two is tapped.
        let confirm = |ui: &mut Ui, action: &str| {
            let yes = k.button(ui, Button::new(action).tone(Tone::Alarm));
            k.gap(ui, 12.0);
            let no = k.button(ui, Button::new("Cancel"));
            if yes { Some(true) } else { no.then_some(false) }
        };
        let tel = |s: &str| s.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect::<String>();

        match panel {
            Panel::Known(d) => {
                title(
                    ui,
                    "Whose is it?",
                    if d.changes_address {
                        "This device changes its radio address, so it may turn up again as a new one."
                    } else {
                        "It won’t set off the alarm again."
                    },
                );
                let mine = k.button(ui, Button::new("It’s mine").sign(Sign::Check));
                k.gap(ui, 12.0);
                let friend = k.button(ui, Button::new("Someone with me").sign(Sign::Person));
                k.gap(ui, 12.0);
                let quiet = k.button(ui, Button::new("Quiet for an hour"));
                if mine {
                    app.set_relation(d, Relation::Mine);
                } else if friend {
                    app.set_relation(d, Relation::Friend);
                } else if quiet {
                    app.quiet(d);
                }
                !(mine || friend || quiet)
            }
            Panel::Block(d) => {
                title(ui, "Block it?", "The alarm goes off the moment it’s near you. No waiting, no thresholds. No app can shut down someone else’s phone, and jamming is illegal.");
                let answer = confirm(ui, "Block");
                if answer == Some(true) {
                    app.set_relation(d, Relation::Blocked);
                }
                answer.is_none()
            }
            Panel::Rename(d, name) => {
                title(ui, "Rename", "");
                self.entry.field(ui, app, k, "Name", name, false);
                k.gap(ui, 12.0);
                let done = k.button(ui, Button::new("Save").tone(Tone::Main));
                if done {
                    app.rename(d, name);
                }
                !done
            }
            Panel::Forget(d) => {
                title(ui, "Delete this device?", "Every sighting goes. If you need evidence, send it to yourself first.");
                let answer = confirm(ui, "Delete");
                if answer == Some(true) {
                    self.close_page();
                    app.forget(d);
                }
                answer.is_none()
            }
            Panel::AddContact { name, number } => {
                title(ui, "Add a contact", "Someone who picks up.");
                self.entry.field(ui, app, k, "Name", name, false);
                k.gap(ui, 16.0);
                self.entry.field(ui, app, k, "Phone number", number, true);
                k.gap(ui, 24.0);
                let valid = !name.trim().is_empty() && looks_like_a_number(number);
                let done = k.button(ui, Button::new("Add").tone(Tone::Main).on(valid));
                if done {
                    let mut contacts = app.settings.contacts.clone();
                    contacts.push(Contact { name: name.trim().into(), number: tel(number) });
                    app.set_contacts(contacts);
                }
                !done
            }
            Panel::RemoveContact(c) => {
                title(ui, &format!("Remove {}?", c.name), "They won’t get your texts.");
                let answer = confirm(ui, "Remove");
                if answer == Some(true) {
                    let mut contacts = app.settings.contacts.clone();
                    if let Some(i) = contacts.iter().position(|o| o == c) {
                        contacts.remove(i);
                    }
                    app.set_contacts(contacts);
                }
                answer.is_none()
            }
            Panel::AddPlace { place, name } => {
                title(ui, "Add this place", "Covers about 250 metres around you.");
                self.entry.field(ui, app, k, "Name", name, false);
                k.gap(ui, 12.0);
                let done = k.button(ui, Button::new("Add").tone(Tone::Main));
                if done {
                    let name = name.trim();
                    app.set_safe(*place, Some(if name.is_empty() { "Safe place" } else { name }.to_owned()));
                }
                !done
            }
            Panel::Number(number) => {
                title(ui, "Emergency number", "Check it’s right for where you are.");
                self.entry.field(ui, app, k, "Number", number, true);
                k.gap(ui, 12.0);
                let done = k.button(ui, Button::new("Save").tone(Tone::Main));
                if done {
                    app.set_emergency_number(Some(tel(number)).filter(|n| !n.is_empty()));
                }
                !done
            }
            Panel::Erase => {
                title(ui, "Erase everything?", "All devices, places, contacts and settings. There is no copy anywhere.");
                let answer = confirm(ui, "Erase");
                if answer == Some(true) {
                    app.erase_all();
                }
                answer.is_none()
            }
            Panel::NoScreenLock => {
                title(ui, "Set a screen lock first", "Your phone has none, so there’s nothing to lock with.");
                !k.button(ui, Button::new("Close"))
            }
        }
    }
}

/// Three to twenty digits, spaces, brackets and hyphens, after an optional plus.
fn looks_like_a_number(s: &str) -> bool {
    let s = s.trim();
    let rest = s.strip_prefix('+').unwrap_or(s);
    (3..=20).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit() || " ()-".contains(c))
}

fn siren(app: &App) -> Button<'static> {
    if app.siren {
        Button::new("Kill the siren").tone(Tone::Main).sign(Sign::Siren)
    } else {
        Button::new("Siren").sign(Sign::Siren)
    }
}

fn since(app: &App, now: i64) -> String {
    let start = app.started_at;
    let places: std::collections::HashSet<u32> = app
        .engine
        .watched
        .iter()
        .filter(|w| w.t >= start - 60_000 && w.place != 0)
        .map(|w| w.place)
        .collect();
    let checked = app.engine.devices.values().filter(|d| d.last >= start).count();
    let across = if places.len() > 1 { format!(" in {} places", places.len()) } else { String::new() };
    format!("On since {}. {} checked{across}.", when(start, now), count(checked, "device"))
}

fn find(ui: &mut Ui, app: &App, k: &Look, d: &Device) {
    let running = app.hello.running;
    let heard = running && app.now() - d.last < 20_000;
    let strength = if heard { ((d.rssi + 95) as f32 / 55.0).clamp(0.04, 1.0) } else { 0.0 };
    let word = match d.rssi {
        _ if !running => "Not scanning",
        _ if !heard => "Lost it",
        -49.. => "Right on top of it",
        -64.. => "Close",
        -79.. => "In the area",
        _ => "Far off",
    };
    k.gap(ui, 16.0);
    let width = ui.available_width();
    let (id, r) = ui.allocate_space(vec2(width, width));
    let shown = ui.ctx().animate_value_with_time(id.with(&d.key), strength, if k.still { 0.0 } else { 0.4 });
    paint_target(ui.painter(), r, shown, k.p.ink, YELLOW);
    if running {
        // Says so when nothing has come in for too long.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
    }
    k.gap(ui, 28.0);
    k.write_aligned(ui, word, Type::Statement, k.p.ink, Align::Center);
    k.gap(ui, 8.0);
    let text = if heard {
        "Move a few steps, stop, watch the disc. It updates every few seconds. Walls and bodies weaken the signal."
    } else {
        "Nothing in the last 20 seconds. Go back to where it was strongest."
    };
    k.write_aligned(ui, text, Type::Body, k.p.ink, Align::Center);
}

fn network(ui: &mut Ui, app: &mut App, k: &Look) {
    let Some(wifi) = app.wifi.clone() else {
        app.look_at_wifi();
        return;
    };
    let Some(ip) = wifi.ip.as_deref().filter(|_| wifi.connected) else {
        k.gap(ui, 8.0);
        k.body(ui, "You’re not on Wi-Fi. Connect to one to see its address and who else is on it.");
        k.gap(ui, 16.0);
        if k.button(ui, Button::new("Check again")) {
            app.look_at_wifi();
        }
        return;
    };
    k.write(ui, wifi.ssid.as_deref().unwrap_or("This Wi-Fi network"), Type::Heading, k.p.ink);
    k.gap(ui, 8.0);
    k.fact(ui, "Your IP address", ip, 6.0);
    if let Some(gateway) = &wifi.gateway {
        k.fact(ui, "Router", gateway, 6.0);
    }
    if !wifi.dns.is_empty() {
        k.fact(ui, "DNS", &wifi.dns.join("\n"), 6.0);
    }
    if let Some(bssid) = &wifi.bssid {
        k.fact(ui, "Access point", &bssid.to_uppercase(), 6.0);
    }
    if let Some(speed) = wifi.link_mbps {
        k.fact(ui, "Link speed", &format!("{speed} Mbps"), 6.0);
    }
    k.gap(ui, 16.0);
    let busy = app.scan_starting || app.scan.as_ref().is_some_and(|s| s.running());
    let done = !busy && app.scan.is_some();
    let text = if busy {
        "Scanning"
    } else if done {
        "Scan again"
    } else {
        "Show who’s on it"
    };
    if k.button(ui, Button::new(text).on(!busy)) {
        app.start_scan();
    }
    if busy {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    }
    k.gap(ui, 8.0);
    k.soft(ui, "Only scan networks you own or have permission to scan.");
    let failed = app.scan.as_ref().is_some_and(|s| s.failed());
    let error = app
        .scan_error
        .or(failed.then_some("The scan failed. Check that you’re still on this Wi-Fi."));
    if let Some(error) = error {
        k.gap(ui, 16.0);
        k.write(ui, error, Type::Body, k.p.alarm);
    }
    let hosts = app.scan.as_ref().map_or(Vec::new(), |s| s.hosts(wifi.gateway.as_deref()));
    if done && error.is_none() {
        if hosts.is_empty() {
            k.heading(ui, "Nobody answered");
            k.body(ui, "Some networks keep devices apart, and phones often ignore this.");
        } else {
            k.heading(ui, &format!("{} answered", count(hosts.len(), "device")));
        }
    } else {
        k.gap(ui, 16.0);
    }
    for (ip, what) in &hosts {
        let sign = match *what {
            "Router" => Sign::Router,
            "Computer" => Sign::Computer,
            "TV or speaker" => Sign::Tv,
            "iPhone or iPad" => Sign::Phone,
            _ => Sign::Wifi,
        };
        k.line(ui, Line { tappable: false, ..Line::new(ip).detail(what).sign(sign) });
    }
}

/// The small part of Markdown that the texts use.
fn legal(ui: &mut Ui, k: &Look, text: &str) {
    for l in text.replace('\'', "’").lines().skip(1).filter(|l| !l.trim().is_empty()) {
        if let Some(h) = l.strip_prefix("## ") {
            k.heading(ui, h);
        } else if let Some(item) = l.strip_prefix("- ") {
            let width = ui.available_width();
            let dot = k.lay(ui, "•", Type::Body, k.p.soft, 20.0, 1);
            let item = k.lay(ui, item, Type::Body, k.p.ink, width - 20.0, usize::MAX);
            let (_, r) = ui.allocate_space(vec2(width, item.size().y));
            ui.painter().galley(r.min, dot, k.p.soft);
            ui.painter().galley(r.min + vec2(20.0, 0.0), item, k.p.ink);
            k.gap(ui, 10.0);
        } else {
            k.body(ui, l);
            k.gap(ui, 12.0);
        }
    }
}

const LIMITS: [&str; 6] = [
    "It hears radios, not people. A tail with Bluetooth and Wi-Fi switched off is invisible.",
    "Phones swap their radio address every few minutes. Backsight joins them up when the match is clean. Sometimes it loses one.",
    "Someone on your bus looks the same as a tail. An alarm means look. It isn’t proof.",
    "It can’t tell you who owns a device.",
    "It can’t shut down someone else’s phone. Nothing legal can.",
    "It can’t restart itself when the phone reboots. Open it and hit Start.",
];
