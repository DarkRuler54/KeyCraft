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

    // TextEdit remembers prior text for undo, including after a window close or pause.
    pub fn cancel(&self, ctx: &egui::Context) {
        let id = Id::new("keycraft_form");
        ctx.memory_mut(|mem| {
            for i in 0..self.fields.len() {
                mem.surrender_focus(id.with(i));
                mem.data.remove::<egui::text_edit::TextEditState>(id.with(i));
            }
        });
    }

    /// None while open, Some(None) to cancel, Some(Some(values)) to insert.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Option<Vec<String>>> {
        let id = Id::new("keycraft_form");
        let first = std::mem::take(&mut self.first_frame);
        if first {
            self.cancel(ctx);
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
                                // Tab selects a default for replacement, as on first open.
                                // A mouse click must still place the caret at the clicked position.
                                let keyboard_focus = edit.response.gained_focus()
                                    && !edit.response.is_pointer_button_down_on() && !edit.response.clicked();
                                if focus_text || keyboard_focus {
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
            self.cancel(ctx);
            return Some((!cancel).then(|| self.fields.drain(..).map(|field| field.value).collect()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Event;

    fn key_event(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn fill(ctx: &egui::Context, form: &mut Form, input: Vec<Event>) -> Option<Option<Vec<String>>> {
        let mut answer = None;
        for events in [vec![], vec![]].into_iter().chain(input.into_iter().map(|e| vec![e])) {
            let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                if answer.is_none() {
                    answer = form.show(ctx);
                }
            });
        }
        answer
    }

    fn fill_form(key: Key) -> Option<Option<Vec<String>>> {
        let ctx = egui::Context::default();
        let field = Field { label: "Name".into(), value: "Max".into(), kind: FieldKind::SingleLine };
        let mut form = Form::new("Anrede".into(), vec![field]);
        let answer = fill(&ctx, &mut form, vec![Event::Text("Sören".into()), key_event(key)]);
        assert!(TextEdit::load_state(&ctx, Id::new("keycraft_form").with(0usize)).is_none());
        answer
    }

    #[test]
    fn submit_or_cancel_with_keyboard() {
        assert_eq!(fill_form(Key::Enter), Some(Some(vec!["Sören".into()])));
        assert_eq!(fill_form(Key::Escape), Some(None));
    }

    #[test]
    fn appointment_form_replaces_defaults_when_tabbing_between_fields() {
        let ctx = egui::Context::default();
        let fields = [("Name", "Alex"), ("Datum", ""), ("Uhrzeit", "10:00")].into_iter()
            .map(|(label, value)| Field { label: label.into(), value: value.into(), kind: FieldKind::SingleLine })
            .collect();
        let mut form = Form::new("Termin".into(), fields);
        let answer = fill(&ctx, &mut form, vec![
            Event::Text("Jörg".into()), key_event(Key::Tab), Event::Text("05.01.".into()),
            key_event(Key::Tab), Event::Text("13:30".into()), key_event(Key::Enter),
        ]);
        assert_eq!(answer, Some(Some(vec!["Jörg".into(), "05.01.".into(), "13:30".into()])));
    }

    #[test]
    fn multiline_enter_and_external_cancel_clear_edit_history() {
        let ctx = egui::Context::default();
        let field = Field { label: "Nachricht".into(), value: String::new(), kind: FieldKind::MultiLine };
        let mut form = Form::new("Antwort".into(), vec![field]);
        let answer = fill(&ctx, &mut form, vec![
            Event::Text("Zeile 1".into()), key_event(Key::Enter), Event::Text("Zeile 2".into()),
        ]);
        assert_eq!(answer, None);
        assert_eq!(form.fields[0].value, "Zeile 1\nZeile 2");
        let id = Id::new("keycraft_form").with(0usize);
        assert!(TextEdit::load_state(&ctx, id).is_some());
        form.cancel(&ctx);
        assert!(TextEdit::load_state(&ctx, id).is_none());
        assert!(!ctx.memory(|m| m.has_focus(id)));
        let next = Field { label: "Name".into(), value: "Alex".into(), kind: FieldKind::SingleLine };
        let mut next = Form::new("Neue Anfrage".into(), vec![next]);
        let undo = Event::Key {
            key: Key::Z, physical_key: None, pressed: true, repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        assert_eq!(fill(&ctx, &mut next, vec![undo, key_event(Key::Enter)]), Some(Some(vec!["Alex".into()])));
    }

    #[test]
    fn tab_and_space_choose_radio_and_checkbox_before_submission() {
        let ctx = egui::Context::default();
        let macros = crate::macros::Context {
            now: Default::default(), clipboard: &String::new, lookup: &|_| None,
        };
        let template = "{#formradiogroup -text Versand -items Post|E-Mail} {#formcheckbox -text Rückruf -items Ja|Nein}";
        let fields = crate::macros::try_fields(template, &macros).unwrap();
        let mut form = Form::new("Versand".into(), fields);
        let answer = fill(&ctx, &mut form, vec![
            key_event(Key::Tab), key_event(Key::Tab), key_event(Key::Space),
            key_event(Key::Tab), key_event(Key::Space), key_event(Key::Tab), key_event(Key::Enter),
        ]);
        let answers = answer.flatten().expect("Einfügen per Tastatur");
        let text = crate::macros::try_expand_with_answers(template, &macros, &answers).unwrap();
        assert_eq!(text.plain(), "E-Mail Ja");
    }
}
