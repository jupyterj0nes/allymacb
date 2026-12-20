//! The two dialogs of the window: every key it takes, and the case of agentc00pr a timeline
//! is taken to. Esc closes either before it does anything else.

use std::path::{Path, PathBuf};

use egui::{vec2, Align2, Sense, Stroke};

use super::{theme, App};

pub struct AgentDialog {
    pub exe: PathBuf,
    /// The rows to open agentc00pr on; none: the whole timeline.
    pub rows: Vec<u32>,
    pub cases: Vec<(String, String)>,
    /// agentc00pr is being asked for its cases.
    pub listing: bool,
    pub pick: Option<usize>,
    pub new_name: String,
    pub new_folder: String,
    pub error: Option<String>,
}

/// The name of a saved filter being typed: a new one, or another name for `old`.
pub struct FilterName {
    pub old: Option<String>,
    pub name: String,
    pub error: Option<String>,
    /// The box takes the keyboard on the first frame.
    pub focus: bool,
}

pub enum Dialog {
    Keys,
    Agent(AgentDialog),
    FilterName(FilterName),
}

/// The keys of the window, as the dialog and `docs/window.md` list them.
pub const KEYS: [(&str, &str); 17] = [
    ("\u{2193}  J", "The row below (in Hunt and Folders, the line below)"),
    ("\u{2191}  K", "The row above"),
    ("Shift + \u{2193} \u{2191}", "Pick the rows from the one picked to the one moved to"),
    ("PgDn  PgUp", "A screen of rows down, up"),
    ("Home  End", "The first row shown, the last"),
    ("Enter  Space", "Open or close the detail of the row (in Hunt and Folders: show its rows)"),
    ("1", "Verdict: confirmed (again takes it off)"),
    ("2", "Verdict: suspicious"),
    ("3", "Verdict: benign"),
    ("0", "Take the verdict off"),
    ("N", "The next row the hunt flagged; Shift + N the one before"),
    ("/", "Type in the filter"),
    ("T  H  F", "The views: Timeline, Hunt, Folders"),
    ("?", "This list"),
    ("Esc", "Close a dialog; leave a text; let go of the rows picked"),
    ("Click", "Pick a row. Shift + click: up to it. Ctrl or Cmd + click: it too"),
    ("Right click", "What can be done with the row: copy, narrow, mark, agentc00pr"),
];

fn keycap(ui: &mut egui::Ui, key: &str) {
    let g = ui.painter().layout_no_wrap(key.to_string(), theme::mono(12.0), theme::WOOL);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, 5.0, theme::CARD);
    ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() * 0.5, g, theme::WOOL);
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut close = false;
    let mut go: Option<(PathBuf, String, Option<String>, Vec<u32>)> = None;
    let mut name_given: Option<(Option<String>, String)> = None;
    let working = app.agent_working;
    let standing = app.filter_to_save("").said();
    match &mut app.dialog {
        None => return,
        Some(Dialog::Keys) => {
            egui::Window::new("Keys").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(560.0);
                ui.label(egui::RichText::new("None of them is taken while a text is being typed, nor with Ctrl, Cmd or Alt held.").color(theme::DIM));
                ui.add_space(6.0);
                egui::Grid::new("keys").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                    for (key, what) in KEYS {
                        ui.horizontal(|ui| keycap(ui, key));
                        ui.label(what);
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        }
        Some(Dialog::FilterName(d)) => {
            let title = if d.old.is_some() { "Rename the saved filter" } else { "Save the filter" };
            egui::Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(460.0);
                match &d.old {
                    Some(old) => ui.label(format!("Another name for the saved filter \"{old}\".")),
                    None => ui.label("The filter as it stands is kept under a name, for this timeline: the filter typed, the fast filters and the time range."),
                };
                if d.old.is_none() {
                    ui.add(egui::Label::new(egui::RichText::new(&standing).font(theme::mono(12.0)).color(theme::ACCENT)).wrap());
                }
                ui.add_space(8.0);
                ui.label(super::caption("NAME"));
                let edit = ui.add(egui::TextEdit::singleline(&mut d.name).id(egui::Id::unique("filter_name")).desired_width(f32::INFINITY).char_limit(crate::sheet::remember::NAME_MOST).hint_text("a few words, as in: births in temp"));
                if std::mem::take(&mut d.focus) {
                    edit.request_focus();
                }
                let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if let Some(e) = &d.error {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(egui::RichText::new(e).color(theme::HEATHER)).wrap());
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if (ui.add_enabled(!d.name.trim().is_empty(), egui::Button::new(if d.old.is_some() { "Rename" } else { "Save" })).clicked() || entered) && !d.name.trim().is_empty() {
                        name_given = Some((d.old.clone(), d.name.clone()));
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        }
        Some(Dialog::Agent(d)) => {
            egui::Window::new("To agentc00pr").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_width(560.0);
                ui.label("agentc00pr is the case workbench of the family: the same evidence through every tool, one timeline of them all. The timeline goes into a case of it and its window opens there.");
                let what = if d.rows.is_empty() { "The whole timeline is shown there.".to_string() } else { format!("Its window opens on {} row(s) of this timeline alone.", d.rows.len()) };
                ui.colored_label(theme::DIM, what);
                ui.add_space(8.0);
                ui.label(super::caption("INTO WHICH CASE"));
                if ui.radio(d.pick.is_none(), "A new case").clicked() {
                    d.pick = None;
                }
                if d.pick.is_none() {
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label("name");
                        ui.add(egui::TextEdit::singleline(&mut d.new_name).desired_width(150.0));
                        ui.label("kept in");
                        ui.add(egui::TextEdit::singleline(&mut d.new_folder).desired_width(190.0).hint_text("the folder of your cases"));
                        if ui.button("Folder...").clicked()
                            && let Some(f) = rfd::FileDialog::new().set_title("The folder your cases are kept in").pick_folder()
                        {
                            d.new_folder = f.to_string_lossy().to_string();
                        }
                    });
                }
                if d.listing {
                    ui.colored_label(theme::DIM, "asking agentc00pr for its cases...");
                }
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (i, (name, folder)) in d.cases.iter().enumerate() {
                        if ui.radio(d.pick == Some(i), format!("{}   {}", name, folder)).clicked() {
                            d.pick = Some(i);
                        }
                    }
                });
                if let Some(e) = &d.error {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(egui::RichText::new(e).color(theme::HEATHER)).wrap());
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ready = match d.pick {
                        Some(_) => true,
                        None => !d.new_name.trim().is_empty() && !d.new_folder.trim().is_empty(),
                    };
                    if ui.add_enabled(ready && !working, egui::Button::new(if working { "Taking it there..." } else { "Take it there and open it" })).clicked() {
                        d.error = None;
                        go = Some(match d.pick {
                            Some(i) => (d.exe.clone(), d.cases[i].1.clone(), None, d.rows.clone()),
                            None => (d.exe.clone(), Path::new(d.new_folder.trim()).join(d.new_name.trim()).to_string_lossy().to_string(), Some(d.new_name.trim().to_string()), d.rows.clone()),
                        });
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        }
    }
    if let Some((old, name)) = name_given {
        let op = match old {
            Some(old) => super::FilterOp::Rename(old, name.clone()),
            None => super::FilterOp::Save(app.filter_to_save(&name)),
        };
        match app.saved_op(op) {
            Ok(()) => {
                app.dialog = None;
                app.say(format!("Saved filter: {}", name.trim()));
            }
            Err(p) => {
                if let Some(Dialog::FilterName(d)) = &mut app.dialog {
                    d.error = Some(p.text().to_string());
                }
            }
        }
    } else if let Some((exe, folder, name, rows)) = go {
        app.agent_go(exe, folder, name, rows);
    } else if close {
        app.dialog = None;
    }
}
