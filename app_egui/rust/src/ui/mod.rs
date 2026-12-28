//! Everything drawn on the screen.

mod alongside;
mod entry;
mod icons;
mod parts;
mod screens;
mod theme;

use std::sync::Arc;
use std::time::Duration;

use egui::{
    Context, Event, FontData, FontDefinitions, FontFamily, FullOutput, Id, Pos2, RawInput, Rect, Sense, Ui,
    ViewportId, Visuals, pos2, vec2,
};

use crate::state::{App, Phase};
use entry::Entry;
use screens::{Page, Panel};
pub use theme::SIZES;
use theme::{DARK, LIGHT, Look, Type};

/// The screen the app is drawn on, in units that do not depend on its density.
#[derive(Clone, Debug)]
pub struct Screen {
    pub width: f32,
    pub height: f32,
    pub density: f32,
    pub scales: [f32; 5],
    /// Left, top, right, bottom: what the system's own bars cover.
    pub bars: [f32; 4],
    /// From the bottom: what the keyboard covers, or zero.
    pub keyboard: f32,
    pub dark: bool,
    pub still: bool,
}

/// Egui with the app's font and settings.
pub struct Stage {
    pub ctx: Context,
}

impl Stage {
    pub fn new() -> Self {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::empty();
        let name = "Schibsted Grotesk".to_owned();
        let data = FontData::from_static(include_bytes!("../../assets/SchibstedGrotesk.ttf"));
        fonts.font_data.insert(name.clone(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.insert(family, vec![name.clone()]);
        }
        ctx.set_fonts(fonts);
        ctx.options_mut(|o| {
            // The closure below acts on taps, so it must run once per frame.
            o.max_passes = std::num::NonZeroUsize::MIN;
            o.input_options.max_click_dist = 10.0;
        });
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(0.0, 0.0);
            s.spacing.interact_size = vec2(0.0, 0.0);
        });
        Self { ctx }
    }

    pub fn frame(&self, gui: &mut Gui, app: &mut App, screen: &Screen, events: Vec<Event>, time: f64) -> FullOutput {
        let p = if screen.dark { &DARK } else { &LIGHT };
        self.ctx.all_styles_mut(|s| {
            let mut v = if screen.dark { Visuals::dark() } else { Visuals::light() };
            v.override_text_color = Some(p.ink);
            v.text_cursor.stroke = egui::Stroke::new(2.0, p.ink);
            v.selection.bg_fill = theme::YELLOW.gamma_multiply(0.45);
            v.selection.stroke = egui::Stroke::new(1.0, p.ink);
            s.visuals = v;
        });
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(screen.width, screen.height))),
            time: Some(time),
            events,
            focused: true,
            ..RawInput::default()
        };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(screen.density);
        self.ctx.run_ui(input, |ui| gui.show(ui, app, screen))
    }

    /// How long nothing needs to be drawn again, going by the last frame.
    pub fn rest(output: &FullOutput) -> Duration {
        output.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay)
    }
}

impl Default for Stage {
    fn default() -> Self {
        Self::new()
    }
}

/// A screen sliding in or out.
struct Motion {
    since: f64,
    /// The screen on its way out, or none if the top one is on its way in.
    leaving: Option<(u64, Page)>,
}

/// Which screens are open and what is half typed. Outlives the window.
#[derive(Default)]
pub struct Gui {
    tab: usize,
    /// Counts up with every visit, so that each starts at the top.
    visit: u64,
    view: usize,
    second_welcome: bool,
    pages: Vec<(u64, Page)>,
    motion: Option<Motion>,
    panel: Option<Panel>,
    panel_since: f64,
    panel_height: f32,
    entry: Entry,
    time: f64,
    /// Fingerprint already asked for since the app was locked.
    prompted: bool,
    seen: Option<Phase>,
    /// The back arrow was tapped while the pages were being drawn.
    close_asked: bool,
}

const TABS: [(icons::Sign, &str); 4] = [
    (icons::Sign::Now, "Now"),
    (icons::Sign::Nearby, "Nearby"),
    (icons::Sign::Sos, "SOS"),
    (icons::Sign::Settings, "Settings"),
];

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Gui {
    pub fn open(&mut self, page: Page) {
        self.visit += 1;
        self.pages.push((self.visit, page));
        self.motion = Some(Motion { since: self.time, leaving: None });
    }

    fn close_page(&mut self) {
        if let Some(top) = self.pages.pop() {
            self.motion = Some(Motion { since: self.time, leaving: Some(top) });
        }
    }

    pub fn ask(&mut self, panel: Panel) {
        self.panel = Some(panel);
        self.panel_since = self.time;
        self.panel_height = 0.0;
        self.visit += 1;
        self.entry.start();
    }

    pub fn choose_tab(&mut self, app: &mut App, tab: usize) {
        self.tab = tab;
        self.visit += 1;
        self.view = 0;
        app.leave_network();
    }

    fn start_over(&mut self) {
        self.pages.clear();
        self.panel = None;
        self.motion = None;
    }

    /// The back button. False if there is nothing left to go back from.
    pub fn back(&mut self, app: &mut App) -> bool {
        if matches!(app.phase, Phase::Locked | Phase::Loading) {
            return false;
        }
        if self.panel.take().is_some() {
            return true;
        }
        if !self.pages.is_empty() {
            self.close_page();
        } else if app.phase == Phase::Welcome && self.second_welcome {
            self.second_welcome = false;
        } else if app.phase == Phase::Ready && self.tab != 0 {
            self.choose_tab(app, 0);
        } else {
            return false;
        }
        true
    }

    /// The keyboard changed the text. Positions are in characters.
    pub fn typed(&mut self, text: String, start: usize, end: usize) {
        self.entry.incoming = Some((text, start, end));
    }

    fn show(&mut self, ui: &mut Ui, app: &mut App, screen: &Screen) {
        self.time = ui.input(|i| i.time);
        let p = if screen.dark { &DARK } else { &LIGHT };
        let k = Look { p, scales: screen.scales, live: true, still: screen.still };
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, p.ground);

        if self.seen != Some(app.phase) {
            // The lock only covers what was open. Anything else begins afresh.
            let unlocking = matches!(self.seen, Some(Phase::Locked)) || app.phase == Phase::Locked;
            if !unlocking {
                self.start_over();
                self.tab = 0;
                self.second_welcome = false;
            }
            self.seen = Some(app.phase);
        }
        self.prompted &= app.phase == Phase::Locked;
        if app.phase == Phase::Ready
            && let Some(key) = app.to_open.take()
            && let Some(d) = app.engine.device_by_key(&key)
        {
            let page = Page::Device(Box::new(d.clone()));
            self.start_over();
            self.open(page);
        }
        if std::mem::take(&mut app.needs_screen_lock) {
            self.ask(Panel::NoScreenLock);
        }

        let [left, top, right, bottom] = screen.bars;
        let mut area = Rect::from_min_max(
            full.min + vec2(left, top),
            full.max - vec2(right, bottom),
        );
        if area.width() > 640.0 {
            area = Rect::from_center_size(area.center(), vec2(640.0, area.height()));
        }

        match app.phase {
            Phase::Loading => return,
            Phase::Locked => {
                if !std::mem::replace(&mut self.prompted, true) {
                    app.unlock();
                }
                self.locked(ui, app, &k, area);
                self.entry.finish(ui, app, false);
                return;
            }
            Phase::Damaged | Phase::Welcome | Phase::Ready => {}
        }

        let time = if screen.still { 0.0 } else { 0.18 };
        let progress = self.motion.as_ref().map_or(1.0, |m| (self.time - m.since) as f32 / time);
        if progress >= 1.0 {
            self.motion = None;
        } else {
            ui.ctx().request_repaint();
        }
        let leaving = self.motion.as_mut().and_then(|m| m.leaving.take());
        let still = self.motion.is_none() && self.panel.is_none();

        // While a screen moves, the one it covers shows underneath.
        let mut pages = std::mem::take(&mut self.pages);
        let top_moves = self.motion.is_some() && leaving.is_none();
        let settled = pages.len() - usize::from(top_moves && !pages.is_empty());
        let base = Look { live: still, ..k };
        match pages[..settled].last_mut() {
            Some((visit, page)) => self.page(ui, app, &base, area, *visit, page),
            None => match app.phase {
                Phase::Damaged => self.damaged(ui, app, &base, area),
                Phase::Welcome => self.welcome(ui, app, &base, area),
                _ => self.shell(ui, app, &base, area),
            },
        }
        let moving = Look { live: false, ..k };
        let mut slide = |gui: &mut Self, ui: &mut Ui, (visit, page): &mut (u64, Page), shown: f32| {
            let mut over = ui.new_child(egui::UiBuilder::new().id_salt("moving").max_rect(full));
            over.multiply_opacity(shown);
            over.painter().rect_filled(full, 0.0, p.ground);
            let area = area.translate(vec2(full.width() * 0.06 * (1.0 - shown), 0.0));
            gui.page(&mut over, app, &moving, area, *visit, page);
        };
        if let Some(mut gone) = leaving {
            slide(self, ui, &mut gone, 1.0 - ease(progress));
            if let Some(m) = &mut self.motion
                && m.leaving.is_none()
            {
                m.leaving = Some(gone);
            }
        } else if top_moves && let Some(entry) = pages.last_mut() {
            slide(self, ui, entry, ease(progress));
        }
        pages.append(&mut self.pages);
        self.pages = pages;
        if std::mem::take(&mut self.close_asked) {
            self.close_page();
        }

        self.show_panel(ui, app, &k, full, screen);
        self.entry.finish(ui, app, true);
    }

    fn show_panel(&mut self, ui: &mut Ui, app: &mut App, k: &Look, full: Rect, screen: &Screen) {
        let Some(mut panel) = self.panel.take() else { return };
        let time = if k.still { 0.0 } else { 0.22 };
        let shown = ((self.time - self.panel_since) as f32 / time).clamp(0.0, 1.0);
        if shown < 1.0 {
            ui.ctx().request_repaint();
        }
        let shown = ease(if shown.is_nan() { 1.0 } else { shown });
        let id = Id::unique(("panel", self.visit));
        let cover = ui.interact(full, id.with("cover"), Sense::click_and_drag());
        ui.painter().rect_filled(full, 0.0, egui::Color32::from_black_alpha((153.0 * shown) as u8));

        let bottom = screen.bars[3].max(screen.keyboard);
        let most = full.height() - screen.bars[1] - bottom - 24.0;
        let width = full.width().min(640.0);
        // The first time round the height is unknown, so nothing is shown yet.
        let known = self.panel_height > 0.0;
        let height = self.panel_height.min(most);
        let y = full.bottom() - (height + bottom) * shown;
        let sheet = Rect::from_min_max(
            pos2(full.center().x - width / 2.0, y),
            pos2(full.center().x + width / 2.0, full.bottom() + 40.0),
        );
        ui.interact(sheet, id.with("sheet"), Sense::click_and_drag());
        let mut over = ui.new_child(egui::UiBuilder::new().scope_id(id).max_rect(full));
        if !known {
            over.set_opacity(0.0);
            ui.ctx().request_repaint();
        }
        k.sheet(over.painter(), sheet);
        let inside = Rect::from_min_size(sheet.min, vec2(width, if known { height } else { most }));
        let (keep, used) = k.column(&mut over, id.with("column"), inside, (28.0, 24.0), |ui| {
            let keep = self.panel(ui, app, k, &mut panel);
            (keep, ui.min_rect().height())
        });
        self.panel_height = used + 28.0 + 24.0;
        // A tap beside the panel puts it away. One of its own buttons may have
        // opened another panel in the meantime.
        if keep && !cover.clicked() && self.panel.is_none() {
            self.panel = Some(panel);
        }
    }

    fn shell(&mut self, ui: &mut Ui, app: &mut App, k: &Look, area: Rect) {
        let bar = 10.0 + 26.0 + 4.0 + k.line_height(Type::Tab) + 10.0;
        let split = area.bottom() - bar;
        let body = Rect::from_min_max(area.min, pos2(area.right(), split));
        let id = Id::unique(("tab", self.visit));
        match self.tab {
            0 => self.now(ui, app, k, body, id),
            1 => self.nearby(ui, app, k, body, id),
            2 => self.sos_tab(ui, app, k, body, id),
            _ => self.settings(ui, app, k, body, id),
        }
        let edge = Rect::from_min_size(pos2(area.left(), split), vec2(area.width(), 1.0));
        ui.painter().rect_filled(edge, 0.0, k.p.line);
        let width = area.width() / TABS.len() as f32;
        for (i, (sign, name)) in TABS.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(area.left() + width * i as f32, split + 1.0), vec2(width, bar - 1.0));
            let (clicked, painter) = k.press(ui, r, Id::unique(("bar", i)), true);
            let (color, t) = if i == self.tab { (k.p.ink, Type::TabOn) } else { (k.p.soft, Type::Tab) };
            sign.paint(&painter, pos2(r.center().x, r.top() + 23.0), 26.0, color);
            let text = k.lay(ui, name, t, color, width, 1);
            painter.galley(pos2(r.center().x - text.size().x / 2.0, r.top() + 40.0), text, color);
            if clicked {
                self.choose_tab(app, i);
            }
        }
    }
}
