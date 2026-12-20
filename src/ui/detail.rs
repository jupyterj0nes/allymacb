//! The detail of the row picked: every one of its 19 columns, said in full, and the
//! analyst's verdict and note on it. It stays on its row when the filters change, until
//! another row is picked. With several rows picked, the verdict and the note go on all.

use egui::{vec2, Sense, Stroke};

use super::theme::{self, tint};
use super::{caption, Action, App};
use crate::sheet::summary;
use crate::sheet::table::{self, bare_path, thousands, Col, NOTE_MAX, NO_SCORE};

/// What each letter of `type` says of the file.
const LETTERS: [(&str, &str); 4] = [("m", "modified: its content was written"), ("a", "accessed: it was read"), ("c", "changed: its record (MFT entry, inode) was written"), ("b", "born: it was created")];

fn field(ui: &mut egui::Ui, name: &str, value: &str, actions: &mut Vec<Action>) {
    if value.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_sized(vec2(78.0, 16.0), egui::Label::new(egui::RichText::new(name).font(theme::sans(11.0)).color(theme::FAINT)).selectable(false).halign(egui::Align::Min));
        let resp = ui.add(egui::Label::new(egui::RichText::new(value).font(theme::mono(12.0)).color(theme::WOOL)).wrap().sense(Sense::click()));
        if resp.on_hover_text("Click to copy").clicked() {
            actions.push(Action::Copy(value.to_string()));
        }
    });
}

fn verdict_buttons(app: &App, ui: &mut egui::Ui, current: Option<&str>, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (k, v) in table::VERDICTS.iter().enumerate() {
            let on = current == Some(*v);
            let c = theme::verdict_color(v);
            let text = egui::RichText::new(format!("{}  {}", k + 1, v)).font(theme::strong(12.5)).color(if on { theme::INK_DEEP } else { c });
            let b = egui::Button::new(text).fill(if on { c } else { tint(c, 0.10) }).stroke(Stroke::new(1.0, tint(c, 0.75))).min_size(vec2(0.0, 28.0));
            if ui.add(b).on_hover_text(format!("{} (key {}). The same again takes it off", v, k + 1)).clicked() {
                actions.push(Action::Verdict(v));
            }
        }
        let _ = app;
    });
}

/// The narrowest the detail is made.
pub const LEAST: f32 = 300.0;

/// The widest the detail is made in a window `window` wide: the table keeps the rest.
pub fn most_in(window: f32) -> f32 {
    (window * 0.6).max(LEAST)
}

/// The width of the detail in a room `room` wide: the one given by hand, within what the
/// window allows, or 28 % of the room (330 to 520 points).
pub fn width_in(room: f32, by_hand: Option<f32>) -> f32 {
    match by_hand {
        Some(w) => w.clamp(LEAST, most_in(room)),
        None => (room * 0.28).clamp(330.0, 520.0),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let Some(row) = app.cursor.filter(|c| (*c as usize) < app.t.rows.len()) else { return };
    let t = app.t.clone();
    let r = t.rows[row as usize];
    let width = width_in(ui.available_width(), app.detail_width);
    egui::Panel::right("detail").exact_size(width).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 0, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
        // the left edge is dragged to size the panel; a double click gives it its usual width
        let whole = ui.max_rect();
        let edge = egui::Rect::from_min_max(egui::pos2(whole.left() - 8.0, whole.top()), egui::pos2(whole.left() + 2.0, whole.bottom()));
        let grip = ui.interact(edge, egui::Id::unique("detail_edge"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if grip.dragged() {
            app.detail_width = Some((width - grip.drag_delta().x).clamp(LEAST, most_in(whole.right() + 14.0)));
        }
        if grip.double_clicked() {
            app.detail_width = None;
        }
        if grip.hovered() || grip.dragged() {
            ui.painter().line_segment([egui::pos2(whole.left() - 3.0, whole.top() + 8.0), egui::pos2(whole.left() - 3.0, whole.bottom() - 8.0)], Stroke::new(1.0, if grip.dragged() { theme::ACCENT } else { theme::DIM }));
        }
        egui::Frame::new().fill(theme::PANEL).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.set_width(ui.available_width());
            let many = app.selected.len() > 1;
            ui.horizontal(|ui| {
                ui.label(caption(if many { "THE ROWS PICKED" } else { "THE ROW PICKED" }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("\u{d7}").font(theme::strong(15.0)).color(theme::DIM)).frame(false)).on_hover_text("Close the detail (Enter opens it again)").clicked() {
                        app.detail_open = false;
                    }
                    if app.place_of(row).is_none() {
                        ui.label(egui::RichText::new("not among the rows shown").font(theme::sans(11.0)).color(theme::BROOM)).on_hover_text("The filters leave this row out. It stays here until another is picked");
                    }
                });
            });
            egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
                // ---- the marks: first, where they are reached without moving
                if many {
                    let n = app.selected.len();
                    ui.label(egui::RichText::new(format!("{} rows picked", thousands(n as u64))).font(theme::strong(15.0)).color(theme::WOOL));
                    ui.label(egui::RichText::new("A verdict, or the note below, goes on every one of them.").color(theme::DIM));
                    ui.add_space(4.0);
                    let first = app.selected.iter().next().map(|&s| t.mark(s).verdict);
                    let all_same = first.clone().filter(|v| !v.is_empty() && app.selected.iter().take(2000).all(|&s| t.mark(s).verdict == *v));
                    verdict_buttons(app, ui, all_same.as_deref(), actions);
                    ui.add_space(6.0);
                    ui.label(caption("A NOTE FOR ALL OF THEM"));
                    let edit = ui.add(egui::TextEdit::multiline(&mut app.note_many).id(egui::Id::unique("note_many")).desired_rows(2).desired_width(f32::INFINITY).char_limit(NOTE_MAX).hint_text("Typed here, written on every row picked with the button"));
                    let _ = edit;
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!app.note_many.trim().is_empty(), egui::Button::new(format!("Write it on the {} rows", thousands(n as u64)))).on_hover_text("Puts this note in the place of the one each row has").clicked() {
                            app.note_all();
                        }
                        if ui.button("Take their notes off").clicked() {
                            app.note_many.clear();
                            app.note_all();
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(egui::RichText::new("The row last picked:").color(theme::FAINT));
                } else {
                    let mark = t.mark(row);
                    verdict_buttons(app, ui, Some(mark.verdict.as_str()).filter(|v| !v.is_empty()), actions);
                    ui.add_space(6.0);
                    ui.label(caption("NOTE"));
                    let edit = ui.add(egui::TextEdit::multiline(&mut app.note).id(egui::Id::unique("note_one")).desired_rows(2).desired_width(f32::INFINITY).char_limit(NOTE_MAX).hint_text("What you know of this row. Written into the CSV when you leave the box"));
                    if edit.lost_focus() {
                        app.commit_note();
                    }
                    ui.add_space(8.0);
                    ui.separator();
                }

                // ---- the file
                let name = t.name(&r);
                let bare = bare_path(name);
                let tag = name[bare.len()..].trim();
                let cut = bare.rfind(['\\', '/']).map_or(0, |i| i + 1);
                let (dir, file) = bare.split_at(cut);
                ui.add_space(4.0);
                let title = ui.add(egui::Label::new(egui::RichText::new(if file.is_empty() { bare } else { file }).font(theme::strong(15.0)).color(theme::WOOL)).wrap().sense(Sense::click()));
                if title.on_hover_text("Click to copy the whole path").clicked() {
                    actions.push(Action::Copy(bare.to_string()));
                }
                if !dir.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(dir).font(theme::mono(11.5)).color(theme::DIM)).wrap());
                }
                if !tag.is_empty() {
                    ui.label(egui::RichText::new(tag).font(theme::mono(11.5)).color(theme::EMBER)).on_hover_text("What allymacb added after the path to tell this row from the others of the same file: the $FILE_NAME attribute, a stream, a link");
                }
                ui.add_space(6.0);

                // ---- the moment
                ui.label(caption("THE MOMENT"));
                if r.has_time() {
                    field(ui, "time_created", &table::fmt_time_full(r.secs, r.nanos), actions);
                } else {
                    field(ui, "time_created", &t.cell(row, Col::Time), actions);
                    ui.label(egui::RichText::new("This time could not be read: the row is outside any time range.").color(theme::BROOM));
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_sized(vec2(78.0, 16.0), egui::Label::new(egui::RichText::new("type").font(theme::sans(11.0)).color(theme::FAINT)).selectable(false).halign(egui::Align::Min));
                    // each letter the row has on a line of its own, with what it says
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (k, (letter, what)) in LETTERS.iter().enumerate() {
                            if r.macb & (1 << k) != 0 {
                                ui.add(egui::Label::new(egui::RichText::new(format!("{letter}  {what}")).font(theme::sans(12.0)).color(theme::MACB[k])).wrap());
                            }
                        }
                    });
                });
                let action = t.sym_text(&r, Col::Action);
                field(ui, "action", action, actions);
                field(ui, "source", t.sym_text(&r, Col::Source), actions);
                let deleted = t.sym_text(&r, Col::Deleted);
                if !deleted.is_empty() {
                    field(ui, "deleted", deleted, actions);
                    let said = match deleted {
                        "unallocated" => "The record of the file is free: the file was deleted, when is not known from this row.",
                        "dtime" => "The filesystem recorded when the file was deleted.",
                        "usn" => "The change journal recorded the deletion.",
                        _ => "",
                    };
                    if !said.is_empty() {
                        ui.label(egui::RichText::new(said).font(theme::sans(11.5)).color(theme::SNOW));
                    }
                }
                ui.add_space(6.0);

                // ---- the hunt
                let hunt = t.hunt(&r);
                if !hunt.is_empty() {
                    ui.label(caption("THE HUNT"));
                    ui.horizontal(|ui| {
                        let c = theme::hunt_color(hunt).unwrap_or(theme::DIM);
                        ui.label(egui::RichText::new(hunt).font(theme::strong(13.0)).color(c));
                        if r.score != NO_SCORE {
                            ui.label(egui::RichText::new(format!("score {} of 100", r.score)).font(theme::mono(12.0)).color(c));
                        }
                    });
                    let said = match hunt {
                        "significant" => "Unusual against the baseline of this same disk, beyond the false-discovery rate asked for.",
                        "candidate" => "Among the most unusual of the investigation window, not beyond the rate asked for: worth a look, not a statement.",
                        "habitual" => "In the investigation window, and of a kind this disk has always had.",
                        "baseline" => "Before the investigation window: part of what the disk is measured against.",
                        "not_evaluated" => "The hunt could not measure this row (see hunt_why).",
                        _ => "",
                    };
                    if !said.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(said).font(theme::sans(11.5)).color(theme::DIM)).wrap());
                    }
                    let why = t.sym_text(&r, Col::Why);
                    if !why.is_empty() {
                        ui.add_space(2.0);
                        // each reason on its own line
                        for part in why.split("; ").filter(|s| !s.trim().is_empty()) {
                            ui.horizontal_top(|ui| {
                                ui.label(egui::RichText::new("\u{2022}").color(theme::FAINT));
                                ui.add(egui::Label::new(egui::RichText::new(part.trim()).font(theme::mono(11.5)).color(theme::WOOL)).wrap());
                            });
                        }
                        let rules = summary::rules_of(why);
                        if !rules.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for rule in rules {
                                    if ui.add(egui::Button::new(egui::RichText::new(format!("rule {rule}")).font(theme::sans(11.0)).color(theme::EMBER)).fill(tint(theme::EMBER, 0.10))).on_hover_text("Every row this rule fired on").clicked() {
                                        actions.push(Action::Only(format!("why:\"rule {rule}\"")));
                                    }
                                }
                            });
                        }
                    }
                    ui.add_space(6.0);
                }

                // ---- the rest of the row
                ui.label(caption("THE FILE"));
                field(ui, "host", t.sym_text(&r, Col::Host), actions);
                field(ui, "volume", t.sym_text(&r, Col::Volume), actions);
                field(ui, "size", &format!("{} bytes ({})", thousands(r.size), table::human_size(r.size)), actions);
                field(ui, "mode", t.sym_text(&r, Col::Mode), actions);
                field(ui, "uid", t.sym_text(&r, Col::Uid), actions);
                field(ui, "gid", t.sym_text(&r, Col::Gid), actions);
                field(ui, "meta", t.meta(&r), actions);
                field(ui, "evidence", t.sym_text(&r, Col::Evidence), actions);
                field(ui, "file_name", name, actions);
                field(ui, "timeline", &format!("{}, record {}", t.files[r.file as usize].path.display(), thousands(r.record as u64)), actions);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if !t.meta(&r).is_empty() && ui.button("Every row of this file").on_hover_text("The rows of the same record: its other timestamps, its $FILE_NAME rows, its streams").clicked() {
                        let quote = |s: &str| if s.contains(char::is_whitespace) { format!("\"{s}\"") } else { s.to_string() };
                        let mut term = format!("meta={}", quote(t.meta(&r)));
                        for col in [Col::Volume, Col::Host] {
                            let v = t.sym_text(&r, col);
                            if !v.is_empty() {
                                term.push_str(&format!(" {}={}", col.name(), quote(v)));
                            }
                        }
                        actions.push(Action::Only(term));
                        actions.push(Action::ScrollTo(row));
                    }
                    if r.has_time() && ui.button("A minute around").on_hover_text("The time range becomes the 30 seconds before and after this row").clicked() {
                        actions.push(Action::Range(Some(r.secs - 30), Some(r.secs + 30)));
                        actions.push(Action::ScrollTo(row));
                    }
                    if ui.button("Copy the row").on_hover_text("The row as the CSV has it").clicked() {
                        actions.push(Action::CopyRow(row));
                    }
                    if app.place_of(row).is_some() && ui.button("Show it in the table").clicked() {
                        actions.push(Action::ScrollTo(row));
                    }
                });
            });
        });
    });
}
