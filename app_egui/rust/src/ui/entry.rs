use egui::text::{CCursor, CCursorRange};
use egui::{Frame, Id, Margin, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2};
use serde_json::json;

use super::theme::{Look, Type};
use crate::state::App;

/// Text fields. The keyboard edits a copy of the text on the Android side, and
/// what it makes of it replaces the text here. Taps move the caret here, and
/// the keyboard is told.
#[derive(Default)]
pub struct Entry {
    pub incoming: Option<(String, usize, usize)>,
    /// The first field of a new panel takes the focus.
    fresh: bool,
    /// The field the keyboard is open for, and what it was last told.
    open: Option<Id>,
    told: (String, usize, usize),
    /// Set by the field in focus while a frame is drawn.
    focused: Option<Id>,
}

impl Entry {
    pub fn start(&mut self) {
        self.fresh = true;
        self.incoming = None;
    }

    pub fn field(&mut self, ui: &mut Ui, app: &mut App, k: &Look, label: &str, text: &mut String, phone: bool) {
        k.write(ui, label, Type::Strong, k.p.ink);
        k.gap(ui, 8.0);
        let width = ui.available_width();
        let line = k.line_height(Type::Body);
        let (auto, rect) = ui.allocate_space(vec2(width, line + 32.0));
        let id = auto.with(label);
        // Not in the frame of the tap that opened the panel: a tap elsewhere
        // takes the focus away again.
        if self.fresh && !ui.input(|i| i.pointer.any_released()) {
            self.fresh = false;
            ui.memory_mut(|m| m.request_focus(id));
        }
        let mut focused = ui.memory(|m| m.has_focus(id));
        if focused && let Some((new, start, end)) = self.incoming.take() {
            *text = new;
            let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(start), CCursor::new(end))));
            state.store(ui.ctx(), id);
            self.told = (text.clone(), start, end);
        }

        ui.painter().rect_filled(rect, 10.0, k.p.ground);
        let edit = TextEdit::singleline(text)
            .id(id)
            .font(k.font(Type::Body))
            .text_color(k.p.ink)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .desired_width(width - 32.0);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(16.0)));
        let beside = ui.interact(rect, id.with("box"), Sense::click()).clicked();
        let out = edit.show(&mut inner);
        if beside {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let tapped = beside || out.response.clicked();
        focused = focused || tapped;
        let (w, c) = if focused { (2.0, k.p.ink) } else { (1.0, k.p.soft) };
        ui.painter().rect_stroke(rect, 10.0, Stroke::new(w, c), StrokeKind::Inside);
        if !focused {
            return;
        }
        self.focused = Some(id);
        let at = out.cursor_range.map_or(text.chars().count()..text.chars().count(), |r| {
            let r = r.as_sorted_char_range();
            r.start.0..r.end.0
        });
        let now = (text.clone(), at.start, at.end);
        if self.open != Some(id) || tapped || now != self.told {
            // Android counts in UTF-16.
            let wide = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>();
            app.tell(
                "keyboard",
                json!({"show": true, "fresh": self.open != Some(id), "text": *text, "start": wide(at.start), "end": wide(at.end), "phone": phone}),
            );
            self.open = Some(id);
            self.told = now;
        }
        ui.scroll_to_rect(Rect::from_min_max(rect.min, rect.max + vec2(0.0, 8.0)), None);
    }

    /// Puts the keyboard away once no field has the focus.
    pub fn finish(&mut self, ui: &Ui, app: &mut App, shown: bool) {
        let focused = self.focused.take().filter(|_| shown);
        if self.open.is_some() && focused.is_none() {
            self.open = None;
            app.tell("keyboard", json!({"show": false}));
            if !shown && let Some(id) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        }
        if focused.is_none() {
            self.incoming = None;
        }
    }
}
