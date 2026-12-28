use egui::scroll_area::{DragScroll, ScrollBarVisibility, ScrollSource};
use egui::{Align, Color32, CornerRadius, Id, Painter, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};

use super::icons::Sign;
use super::theme::{Look, ON_YELLOW, Type, YELLOW};

pub const SIDE: f32 = 24.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Main,
    Plain,
    Alarm,
}

#[derive(Clone, Copy)]
pub struct Button<'a> {
    pub text: &'a str,
    pub tone: Tone,
    pub sign: Option<Sign>,
    pub tall: bool,
    pub on: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, tone: Tone::Plain, sign: None, tall: false, on: true }
    }

    pub fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }

    pub fn sign(self, sign: Sign) -> Self {
        Self { sign: Some(sign), ..self }
    }

    pub fn tall(self) -> Self {
        Self { tall: true, ..self }
    }

    pub fn on(self, on: bool) -> Self {
        Self { on, ..self }
    }
}

/// What stands at the end of a line.
#[derive(Clone, Copy)]
pub enum End {
    Nothing,
    Forward,
    /// Signal strength in dBm.
    Bars(i32),
    Switch(bool),
}

/// A full-width line in a list: sign, title, detail, something at the end.
#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub title: &'a str,
    pub detail: Option<&'a str>,
    pub sign: Option<Sign>,
    pub end: End,
    /// Has a cross of its own at the end, to remove the thing.
    pub removable: bool,
    pub tappable: bool,
    pub color: Option<Color32>,
    /// Ties the line to what it shows, so that a tap cannot land on another
    /// one when the list changes under the finger.
    pub id: Option<Id>,
}

impl<'a> Line<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            detail: None,
            sign: None,
            end: End::Nothing,
            removable: false,
            tappable: true,
            color: None,
            id: None,
        }
    }

    pub fn detail(self, detail: &'a str) -> Self {
        Self { detail: Some(detail), ..self }
    }

    pub fn sign(self, sign: Sign) -> Self {
        Self { sign: Some(sign), ..self }
    }

    pub fn end(self, end: End) -> Self {
        Self { end, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    None,
    Line,
    Remove,
}

impl Look {
    /// Makes a part pressable. The painter it gives back is dimmed while held.
    pub fn press(&self, ui: &Ui, rect: Rect, id: Id, on: bool) -> (bool, Painter) {
        let sense = if on && self.live { Sense::click() } else { Sense::hover() };
        let r = ui.interact(rect, id, sense);
        let mut painter = ui.painter().clone();
        if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.could_any_button_be_click()) {
            painter.multiply_opacity(0.55);
        }
        (r.clicked(), painter)
    }

    pub fn gap(&self, ui: &mut Ui, height: f32) {
        ui.add_space(height);
    }

    pub fn write(&self, ui: &mut Ui, text: &str, t: Type, color: Color32) {
        self.write_aligned(ui, text, t, color, Align::Min);
    }

    pub fn write_aligned(&self, ui: &mut Ui, text: &str, t: Type, color: Color32, align: Align) {
        let width = ui.available_width();
        let galley = self.lay_aligned(ui, text, t, color, width, usize::MAX, align);
        let (_, rect) = ui.allocate_space(vec2(width, galley.size().y));
        if ui.is_rect_visible(rect) {
            let x = if align == Align::Center { rect.center().x } else { rect.left() };
            ui.painter().galley(pos2(x, rect.top()), galley, color);
        }
    }

    pub fn body(&self, ui: &mut Ui, text: &str) {
        self.write(ui, text, Type::Body, self.p.ink);
    }

    pub fn soft(&self, ui: &mut Ui, text: &str) {
        self.write(ui, text, Type::Body, self.p.soft);
    }

    pub fn statement(&self, ui: &mut Ui, text: &str) {
        self.write(ui, text, Type::Statement, self.p.ink);
    }

    pub fn heading(&self, ui: &mut Ui, text: &str) {
        self.gap(ui, 32.0);
        self.write(ui, text, Type::Heading, self.p.ink);
        self.gap(ui, 8.0);
    }

    pub fn button(&self, ui: &mut Ui, b: Button) -> bool {
        let width = ui.available_width();
        let height = self.button_height(ui, b, width);
        let (id, rect) = ui.allocate_space(vec2(width, height));
        self.button_in(ui, b, rect, id)
    }

    fn button_text(&self, ui: &Ui, b: Button, width: f32) -> std::sync::Arc<egui::Galley> {
        let ink = match b.tone {
            Tone::Main => ON_YELLOW,
            Tone::Plain => self.p.ink,
            Tone::Alarm => self.p.on_alarm,
        };
        let room = width - 32.0 - if b.sign.is_some() { 38.0 } else { 0.0 };
        self.lay(ui, b.text, if b.tall { Type::Heading } else { Type::Strong }, ink, room, usize::MAX)
    }

    fn button_height(&self, ui: &Ui, b: Button, width: f32) -> f32 {
        let least: f32 = if b.tall { 72.0 } else { 56.0 };
        least.max(self.button_text(ui, b, width).size().y + 24.0)
    }

    fn button_in(&self, ui: &Ui, b: Button, rect: Rect, id: Id) -> bool {
        let (clicked, mut painter) = self.press(ui, rect, id, b.on);
        if !b.on {
            painter.multiply_opacity(0.45);
        }
        let fill = match b.tone {
            Tone::Main => YELLOW,
            Tone::Plain => self.p.raised,
            Tone::Alarm => self.p.alarm,
        };
        painter.rect_filled(rect, 12.0, fill);
        let text = self.button_text(ui, b, rect.width());
        let ink = text.job.sections.first().map_or(self.p.ink, |s| s.format.color);
        let sign_room = if b.sign.is_some() { 38.0 } else { 0.0 };
        let mut x = rect.center().x - (text.size().x + sign_room) / 2.0;
        if let Some(sign) = b.sign {
            sign.paint(&painter, pos2(x + 13.0, rect.center().y), 26.0, ink);
            x += sign_room;
        }
        painter.galley(pos2(x, rect.center().y - text.size().y / 2.0), text, ink);
        clicked
    }

    /// Two buttons of the same size next to each other. They stack when the
    /// text is set too large to fit side by side.
    pub fn pair(&self, ui: &mut Ui, first: Button, second: Button) -> Option<usize> {
        if self.scale() > 1.4 {
            let a = self.button(ui, first);
            self.gap(ui, 12.0);
            let b = self.button(ui, second);
            return if a { Some(0) } else { b.then_some(1) };
        }
        let width = ui.available_width();
        let half = (width - 12.0) / 2.0;
        let height = self.button_height(ui, first, half).max(self.button_height(ui, second, half));
        let (id, rect) = ui.allocate_space(vec2(width, height));
        let size = vec2(half, height);
        let a = self.button_in(ui, first, Rect::from_min_size(rect.min, size), id.with(0));
        let right = Rect::from_min_size(pos2(rect.right() - half, rect.top()), size);
        let b = self.button_in(ui, second, right, id.with(1));
        if a { Some(0) } else { b.then_some(1) }
    }

    pub fn line(&self, ui: &mut Ui, l: Line) -> Tap {
        let width = ui.available_width();
        let main_width = width - if l.removable { 48.0 } else { 0.0 };
        let left = if l.sign.is_some() { 42.0 } else { 0.0 };
        let end_width = match l.end {
            End::Nothing => 0.0,
            End::Forward => 26.0,
            End::Bars(_) => 32.0,
            End::Switch(_) => 52.0,
        };
        let room = main_width - left - if end_width > 0.0 { end_width + 12.0 } else { 0.0 };
        let color = l.color.unwrap_or(self.p.ink);
        let title = self.lay(ui, l.title, Type::Strong, color, room, 2);
        let detail = l.detail.map(|d| self.lay(ui, d, Type::Body, self.p.soft, room, usize::MAX));
        let text = title.size().y + detail.as_ref().map_or(0.0, |d| d.size().y);
        let (auto, rect) = ui.allocate_space(vec2(width, (text + 24.0).max(64.0)));
        if !ui.is_rect_visible(rect) {
            return Tap::None;
        }
        let id = l.id.unwrap_or(auto);
        let main = Rect::from_min_size(rect.min, vec2(main_width, rect.height()));
        let (tapped, painter) = self.press(ui, main, id, l.tappable);
        let middle = rect.center().y;
        if let Some(sign) = l.sign {
            sign.paint(&painter, pos2(rect.left() + 13.0, middle), 26.0, color);
        }
        let at = pos2(rect.left() + left, middle - text / 2.0);
        if let Some(d) = detail {
            painter.galley(at + vec2(0.0, title.size().y), d, self.p.soft);
        }
        painter.galley(at, title, color);
        let end = Rect::from_min_max(pos2(main.right() - end_width, main.top()), main.max);
        match l.end {
            End::Nothing => {}
            End::Forward => Sign::Forward.paint(&painter, end.center(), 26.0, self.p.soft),
            End::Bars(rssi) => self.bars(&painter, end, rssi),
            End::Switch(on) => self.switch(ui, &painter, end, id, on),
        }
        if l.removable {
            let cross = Rect::from_center_size(pos2(rect.right() - 24.0, middle), vec2(48.0, 48.0));
            let (removed, painter) = self.press(ui, cross, id.with("remove"), true);
            Sign::Close.paint(&painter, cross.center(), 22.0, self.p.soft);
            if removed {
                return Tap::Remove;
            }
        }
        if tapped { Tap::Line } else { Tap::None }
    }

    /// A line that leads to another screen.
    pub fn link(&self, ui: &mut Ui, title: &str, detail: Option<&str>) -> bool {
        self.line(ui, Line { detail, end: End::Forward, ..Line::new(title) }) == Tap::Line
    }

    fn bars(&self, painter: &Painter, rect: Rect, rssi: i32) {
        let level = match rssi {
            -54.. => 4,
            -66.. => 3,
            -79.. => 2,
            _ => 1,
        };
        for i in 1..=4u8 {
            let height = 4.0 + f32::from(i) * 5.0;
            let right = rect.right() - f32::from(4 - i) * 8.0;
            let bar = Rect::from_min_max(
                pos2(right - 5.0, rect.center().y + 12.0 - height),
                pos2(right, rect.center().y + 12.0),
            );
            painter.rect_filled(bar, 0.0, if i <= level { self.p.ink } else { self.p.raised });
        }
    }

    fn switch(&self, ui: &Ui, painter: &Painter, end: Rect, id: Id, on: bool) {
        let time = if self.still { 0.0 } else { 0.14 };
        let t = ui.ctx().animate_bool_with_time(id.with("switch"), on, time);
        let track = Rect::from_center_size(end.center(), vec2(52.0, 32.0));
        painter.rect_filled(track, 16.0, if on { YELLOW } else { self.p.raised });
        let x = egui::lerp(track.left() + 16.0..=track.right() - 16.0, t);
        painter.circle_filled(pos2(x, track.center().y), 12.0, if on { ON_YELLOW } else { self.p.soft });
    }

    /// One choice out of a few, side by side. Gives the one that was tapped.
    pub fn choice(&self, ui: &mut Ui, options: &[&str], chosen: usize) -> Option<usize> {
        let width = ui.available_width();
        let mut at = vec2(0.0, 0.0);
        let mut boxes = Vec::new();
        let mut row = 0.0;
        for (i, o) in options.iter().enumerate() {
            let ink = if i == chosen { self.p.ground } else { self.p.ink };
            let text = self.lay(ui, o, Type::Strong, ink, width - 32.0, 1);
            let size = vec2(text.size().x + 32.0, (text.size().y + 24.0).max(48.0));
            if at.x > 0.0 && at.x + size.x > width {
                at = vec2(0.0, at.y + size.y + 8.0);
            }
            boxes.push((at, size, text, ink));
            at.x += size.x + 8.0;
            row = size.y;
        }
        let (id, rect) = ui.allocate_space(vec2(width, at.y + row));
        let mut tapped = None;
        for (i, (offset, size, text, ink)) in boxes.into_iter().enumerate() {
            let r = Rect::from_min_size(rect.min + offset, size);
            let (clicked, painter) = self.press(ui, r, id.with(i), true);
            painter.rect_filled(r, 10.0, if i == chosen { self.p.ink } else { self.p.raised });
            painter.galley(r.center() - text.size() / 2.0, text, ink);
            if clicked {
                tapped = Some(i);
            }
        }
        tapped
    }

    /// A name and what it is, in two columns.
    pub fn fact(&self, ui: &mut Ui, name: &str, value: &str, pad: f32) {
        let width = ui.available_width();
        let left = (width - 16.0) * 0.4;
        let name = self.lay(ui, name, Type::Body, self.p.soft, left, usize::MAX);
        let value = self.lay(ui, value, Type::Body, self.p.ink, width - 16.0 - left, usize::MAX);
        let height = name.size().y.max(value.size().y) + pad * 2.0;
        let (_, rect) = ui.allocate_space(vec2(width, height));
        let top = rect.top() + pad;
        ui.painter().galley(pos2(rect.left(), top), name, self.p.soft);
        ui.painter().galley(pos2(rect.left() + left + 16.0, top), value, self.p.ink);
    }

    /// Something is in the way of scanning, and one button that helps.
    pub fn notice(&self, ui: &mut Ui, text: &str, action: &str) -> bool {
        self.gap(ui, 24.0);
        let width = ui.available_width();
        let galley = self.lay(ui, text, Type::Body, self.p.ink, width - 32.0, usize::MAX);
        let b = Button::new(action);
        let button = self.button_height(ui, b, width - 32.0);
        let (id, rect) = ui.allocate_space(vec2(width, 16.0 + galley.size().y + 12.0 + button + 16.0));
        ui.painter().rect_filled(rect, 12.0, self.p.surface);
        ui.painter().galley(rect.min + vec2(16.0, 16.0), galley, self.p.ink);
        let r = Rect::from_min_max(
            pos2(rect.left() + 16.0, rect.bottom() - 16.0 - button),
            rect.max - vec2(16.0, 16.0),
        );
        self.button_in(ui, b, r, id)
    }

    /// Draws in a given part of the screen, without affecting what is around it.
    pub fn within<R>(&self, ui: &mut Ui, id: Id, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
        let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(rect));
        add(&mut child)
    }

    /// A column that scrolls by dragging, with the usual margins.
    pub fn column<R>(
        &self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        (top, bottom): (f32, f32),
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.within(ui, id, rect, |ui| {
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            let drag = if self.live { DragScroll::Always } else { DragScroll::Never };
            ScrollArea::vertical()
                .id_salt("scroll")
                .auto_shrink(false)
                .scroll_source(ScrollSource { scroll_bar: false, mouse_wheel: self.live, drag })
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    self.gap(ui, top);
                    let start = ui.next_widget_position();
                    let inner = Rect::from_min_max(
                        pos2(rect.left() + SIDE, start.y),
                        pos2(rect.right() - SIDE, start.y + 1.0),
                    );
                    let mut content = ui.new_child(UiBuilder::new().max_rect(inner));
                    let out = add(&mut content);
                    let used = content.min_rect().height();
                    ui.allocate_space(vec2(rect.width(), used + bottom));
                    out
                })
                .inner
        })
    }

    pub fn sheet(&self, painter: &Painter, rect: Rect) {
        painter.rect_filled(rect, CornerRadius { nw: 20, ne: 20, sw: 0, se: 0 }, self.p.surface);
    }
}
