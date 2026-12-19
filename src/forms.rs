//! Short-lived form for the active text snippet.

use crate::macros::{Field, FieldKind};
use egui::{Color32, Id, Key, RichText, TextEdit};

pub struct Form {
    title: String,
    fields: Vec<Field>,
    first_frame: bool,
}

impl Form {
    pub fn new(title: String, fields: Vec<Field>) -> Self {
        Self { title, fields, first_frame: true }
    }

    // TextEdit remembers prior text for undo. Discard that memory between requests.
    fn forget_edits(&self, ctx: &egui::Context, id: Id) {
        for i in 0..self.fields.len() {
            ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id.with(i)));
        }
    }

    /// None while open, Some(None) to cancel, Some(Some(values)) to insert.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Option<Vec<String>>> {
        let id = Id::new("keycraft_form");
        let first = std::mem::take(&mut self.first_frame);
        if first {
            self.forget_edits(ctx, id);
        }
        let mut submit = false;
        let mut cancel = false;
        let mut focus_text = first;
        let frame = egui::Frame::window(&ctx.style()).inner_margin(18);
        let modal = egui::Modal::new(id).frame(frame).show(ctx, |ui| {
            ui.set_width(420.0_f32.min((ctx.screen_rect().width() - 70.0).max(160.0)));
            ui.heading("Textbaustein ausfüllen");
            if !self.title.is_empty() {
                ui.add(egui::Label::new(RichText::new(&self.title).weak()).truncate());
            }
            ui.add_space(6.0);
            let mut scroll = egui::ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 200.0).max(80.0))
                .auto_shrink([false, true]);
            if first {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
                for (i, field) in self.fields.iter_mut().enumerate() {
                    if i != 0 {
                        ui.add_space(7.0);
                    }
                    ui.push_id(i, |ui| {
                        if let FieldKind::Check { on, off } = &field.kind {
                            let mut checked = &field.value == on;
                            if ui.checkbox(&mut checked, &field.label).changed() {
                                field.value = if checked { on.clone() } else { off.clone() };
                            }
                            return;
                        }
                        ui.strong(&field.label);
                        match &field.kind {
                            FieldKind::SingleLine | FieldKind::MultiLine => {
                                let single = matches!(field.kind, FieldKind::SingleLine);
                                let input = if single {
                                    TextEdit::singleline(&mut field.value)
                                } else {
                                    TextEdit::multiline(&mut field.value).desired_rows(4)
                                };
                                let edit_id = id.with(i);
                                let mut edit = input.id(edit_id).desired_width(f32::INFINITY).show(ui);
                                if focus_text {
                                    use egui::text::{CCursor, CCursorRange};
                                    focus_text = false;
                                    edit.response.request_focus();
                                    edit.state.cursor.set_char_range(Some(CCursorRange::two(
                                        CCursor::new(0),
                                        CCursor::new(field.value.chars().count()),
                                    )));
                                    edit.state.store(ctx, edit_id);
                                }
                                if single && edit.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                    submit = true;
                                }
                            }
                            FieldKind::Combo(items) => {
                                egui::ComboBox::from_id_salt("choice")
                                    .width(ui.available_width())
                                    .selected_text(&field.value)
                                    .truncate()
                                    .show_ui(ui, |ui| {
                                        for item in items {
                                            ui.selectable_value(&mut field.value, item.clone(), item);
                                        }
                                    });
                            }
                            FieldKind::Radio(items) => {
                                ui.horizontal_wrapped(|ui| {
                                    for item in items {
                                        ui.radio_value(&mut field.value, item.clone(), item);
                                    }
                                });
                            }
                            FieldKind::Check { .. } => unreachable!(),
                        }
                    });
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = egui::Button::new(RichText::new("Einfügen").color(Color32::WHITE))
                    .fill(Color32::from_rgb(34, 96, 193));
                submit |= ui.add_sized([100.0, 30.0], button).clicked();
                cancel = ui.add_sized([100.0, 30.0], egui::Button::new("Abbrechen")).clicked();
            });
        });
        cancel |= modal.should_close();
        if cancel || submit {
            self.forget_edits(ctx, id);
            return Some((!cancel).then(|| self.fields.drain(..).map(|field| field.value).collect()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill_form(key: Key) -> Option<Option<Vec<String>>> {
        let ctx = egui::Context::default();
        let field = Field { label: "Name".into(), value: "Max".into(), kind: FieldKind::SingleLine };
        let mut form = Form::new("Anrede".into(), vec![field]);
        let mut answer = None;
        let press = egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [vec![], vec![], vec![egui::Event::Text("Sören".into())], vec![press]] {
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                if answer.is_none() {
                    answer = form.show(ctx);
                }
            });
        }
        answer
    }

    #[test]
    fn submit_or_cancel_with_keyboard() {
        assert_eq!(fill_form(Key::Enter), Some(Some(vec!["Sören".into()])));
        assert_eq!(fill_form(Key::Escape), Some(None));
    }
}
