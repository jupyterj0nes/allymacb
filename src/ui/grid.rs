//! The table of the timeline: the 19 columns of the file, in its order, the ones chosen in
//! sight. Only the rows in sight are drawn, each at a whole row from the first, so the
//! table moves the same over forty rows and over forty million.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme::{self, tint};
use super::{cell_text, short, Action, App, Pick, View, ROW_H};
use crate::sheet::table::{self, bare_path, thousands, Col, NO_SCORE};

/// The room of the bar the rows are moved by.
const BAR: f32 = 12.0;
const HEAD: f32 = 28.0;

/// The width a column is given. `file_name` takes what the others leave.
fn width(col: Col) -> f32 {
    match col {
        Col::Time => 192.0,
        Col::Host => 96.0,
        Col::Action => 72.0,
        Col::Type => 50.0,
        Col::Source => 58.0,
        Col::Uid | Col::Gid => 52.0,
        Col::Volume => 60.0,
        Col::Size => 90.0,
        Col::Mode => 104.0,
        Col::Deleted => 96.0,
        Col::Meta => 96.0,
        Col::FileName => 190.0,
        Col::Evidence => 160.0,
        Col::Hunt => 94.0,
        Col::Score => 84.0,
        Col::Why => 300.0,
        Col::Verdict => 86.0,
        Col::Notes => 100.0,
    }
}

/// Where each column shown starts and how wide it is, in a table `room` wide: the path
/// takes what is left over, and when the columns do not fit the table moves sideways.
pub fn layout(cols: &[Col], room: f32) -> (Vec<(f32, f32)>, f32) {
    let total: f32 = cols.iter().map(|c| width(*c)).sum();
    let spare = (room - total).max(0.0);
    let grows = cols.iter().position(|c| *c == Col::FileName).or(cols.len().checked_sub(1));
    // the notes are read too: a part of the room left over is theirs
    let notes = cols.iter().position(|c| *c == Col::Notes).filter(|k| Some(*k) != grows);
    let for_notes = if notes.is_some() { (spare * 0.22).min(240.0) } else { 0.0 };
    let mut x = 0.0;
    let mut out = Vec::with_capacity(cols.len());
    for (k, c) in cols.iter().enumerate() {
        let w = width(*c) + if Some(k) == grows { spare - for_notes } else if Some(k) == notes { for_notes } else { 0.0 };
        out.push((x, w));
        x += w;
    }
    (out, x)
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 10, top: 2, bottom: 6 })).show(ui, |ui| {
        let cols = app.shown_columns();
        let full = ui.available_width() - BAR;
        let (edges, total_w) = layout(&cols, full);
        let over = (total_w - full).max(0.0);
        app.hscroll = app.hscroll.clamp(0.0, over);

        // the names of the columns, as the file has them
        let (head, _) = ui.allocate_exact_size(vec2(full + BAR, HEAD), Sense::hover());
        ui.painter().rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, theme::PANEL);
        let head_clip = Rect::from_min_max(head.min, pos2(head.left() + full, head.bottom()));
        for (c, (x, w)) in cols.iter().zip(&edges) {
            let cell = Rect::from_min_size(pos2(head.left() + x - app.hscroll, head.top()), vec2(w - 6.0, HEAD)).intersect(head_clip);
            if cell.width() <= 0.0 {
                continue;
            }
            let p = ui.painter().with_clip_rect(cell);
            let is_time = *c == Col::Time;
            let right = c == &Col::Size;
            let at = if right { pos2(cell.right() - 4.0, cell.center().y) } else { pos2(cell.left() + 10.0, cell.center().y) };
            let g = p.text(at, if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, c.name(), theme::strong(10.5), if is_time { theme::ACCENT } else { theme::DIM });
            if is_time {
                // the one column the rows are ordered by: a click turns the order
                p.text(pos2(g.right() + 6.0, cell.center().y), Align2::LEFT_CENTER, if app.newest_first { "\u{25bc} newest first" } else { "\u{25b2} oldest first" }, theme::sans(10.0), theme::FAINT);
                let resp = ui.interact(cell, egui::Id::unique("head_time"), Sense::click()).on_hover_text("The rows are in time order. Click: the newest first, or the oldest first");
                if resp.clicked() {
                    actions.push(Action::Order);
                }
            }
        }
        ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, theme::LINE));

        // a bar to move sideways, when the columns chosen do not fit
        let bottom = if over > 0.0 { 10.0 } else { 0.0 };
        let (view, ground) = ui.allocate_exact_size(vec2(full + BAR, (ui.available_height() - bottom).max(ROW_H)), Sense::hover());
        #[cfg(test)]
        {
            app.table_rect = view;
        }
        let height = view.height();
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("table_height"), height));
        let total = app.shown_len();
        let mut scroll = app.scroll;
        if app.settled()
            && let Some(row) = app.scroll_to.take()
            && let Some(place) = app.place_of(row)
        {
            // a row far from sight is gone to; one nearly in sight is brought in
            let near = (place as f64 - scroll.first as f64).abs() < (height / ROW_H) as f64 * 2.0;
            if near { scroll.show(place, total, height) } else { scroll.go(place, total, height) }
        }
        if ground.contains_pointer() {
            let delta = ui.input(|i| i.smooth_scroll_delta);
            scroll.by(-delta.y, total, height);
            app.hscroll = (app.hscroll - delta.x).clamp(0.0, over);
        }
        // fewer rows than before: the table stays within them
        scroll.by(0.0, total, height);
        let track = Rect::from_min_max(pos2(view.right() - BAR + 3.0, view.top()), view.right_bottom());
        if let Some((top, len)) = scroll.handle(total, height) {
            let bar = ui.interact(track, egui::Id::unique("table_bar"), Sense::click_and_drag());
            let grab = egui::Id::unique("table_bar_grab");
            let held = bar.is_pointer_button_down_on();
            match ui.input(|i| i.pointer.interact_pos()).filter(|_| held) {
                Some(pos) => {
                    let y = pos.y - view.top();
                    // the handle is held where it was caught; a press beside it brings its middle there
                    let caught: f32 = ui.data(|d| d.get_temp(grab)).unwrap_or(if y >= top && y <= top + len { y - top } else { len * 0.5 });
                    ui.data_mut(|d| d.insert_temp(grab, caught));
                    scroll.drag(y - caught, total, height);
                }
                None => ui.data_mut(|d| d.remove::<f32>(grab)),
            }
            let (top, len) = scroll.handle(total, height).unwrap_or((top, len));
            let p = ui.painter();
            p.rect_filled(track, 3.0, theme::PANEL);
            let color = if held { theme::ACCENT } else if bar.hovered() { theme::DIM } else { theme::FAINT };
            p.rect_filled(Rect::from_min_size(pos2(track.left(), view.top() + top), vec2(track.width(), len)), 3.0, color);
        }
        app.scroll = scroll;

        let t = app.t.clone();
        let clip = Rect::from_min_max(view.min, pos2(view.left() + full, view.bottom()));
        let painter = ui.painter().with_clip_rect(clip);
        if total == 0 {
            empty(app, ui, clip);
        }
        let many = app.selected.len() > 1;
        let mut day_above: Option<i64> = None;
        for i in scroll.rows(total, height) {
            let row_ix = app.row_at(i);
            let r = &t.rows[row_ix as usize];
            let rect = Rect::from_min_size(pos2(view.left(), view.top() + (i - scroll.first) as f32 * ROW_H - scroll.off), vec2(full, ROW_H));
            // a row half under the top edge is clicked only where it is seen
            let resp = ui.interact(rect.intersect(clip), egui::Id::unique(("row", row_ix)), Sense::click());
            let p = &painter;
            let picked = app.selected.contains(&row_ix);
            let at_cursor = app.cursor == Some(row_ix);
            let hunt_word = t.hunt(r);
            let hunt = theme::hunt_color(hunt_word);
            if picked || at_cursor {
                p.rect_filled(rect, 0.0, if at_cursor { theme::ACCENT_DEEP } else { theme::mix(theme::ACCENT_DEEP, theme::INK, 0.35) });
                if at_cursor {
                    p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, ROW_H)), 0.0, theme::ACCENT);
                }
            } else if let Some(c) = hunt {
                // what the hunt flagged is seen down the table before it is read
                p.rect_filled(rect, 0.0, tint(c, if resp.hovered() { 0.13 } else { 0.07 }));
                p.rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, ROW_H)), 0.0, c);
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, theme::PANEL);
            }
            p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, tint(theme::LINE_SOFT, 0.7)));
            let mid = rect.center().y;
            let mark = t.mark(row_ix);
            let day = r.has_time().then(|| r.secs.div_euclid(86_400));
            let same_day = day.is_some() && day == day_above;
            day_above = day;
            let font = theme::mono(12.0);
            for (c, (x, w)) in cols.iter().zip(&edges) {
                let left = view.left() + x - app.hscroll + 10.0;
                let right = view.left() + x - app.hscroll + w - 6.0;
                if right < clip.left() || left > clip.right() {
                    continue;
                }
                let room = right - left;
                let said = |text: &str, color: egui::Color32, from: f32| cell_text(p, pos2(from, mid), right - from, text, font.clone(), color);
                match c {
                    Col::Time => {
                        if r.has_time() {
                            let text = table::fmt_time(r.secs, r.nanos, 3);
                            // the day is said once: a row of the same day as the one above says it faintly
                            let x = said(&text[..10], if same_day { theme::LINE } else { theme::DIM }, left);
                            let x = said(&text[11..19], theme::WOOL, x + 7.0);
                            said(&text[19..], theme::FAINT, x);
                        } else {
                            said("no time", theme::FAINT, left);
                        }
                    }
                    Col::Type => {
                        // the four letters, each in its colour; a dot where the row is not of it
                        for (k, letter) in ["m", "a", "c", "b"].iter().enumerate() {
                            let on = r.macb & (1 << k) != 0;
                            p.text(pos2(left + k as f32 * 9.0, mid), Align2::LEFT_CENTER, if on { *letter } else { "\u{b7}" }, font.clone(), if on { theme::MACB[k] } else { theme::LINE });
                        }
                    }
                    Col::Action => {
                        let a = t.sym_text(r, Col::Action);
                        said(a, theme::action_color(a), left);
                    }
                    Col::Size => {
                        let text = thousands(r.size);
                        let g = p.layout_no_wrap(text, font.clone(), theme::DIM);
                        if g.size().x <= room {
                            p.galley(pos2(right - 4.0 - g.size().x, mid - g.size().y * 0.5), g, theme::DIM);
                        } else {
                            said(&table::human_size(r.size), theme::DIM, left);
                        }
                    }
                    Col::Deleted => {
                        said(t.sym_text(r, Col::Deleted), theme::SNOW, left);
                    }
                    Col::FileName => {
                        // the folder faintly, the name of the file plainly, what allymacb added after it faintly
                        let name = t.name(r);
                        let bare = bare_path(name);
                        let tag = &name[bare.len()..];
                        let cut = bare.rfind(['\\', '/']).map_or(0, |i| i + 1);
                        let (dir, file) = bare.split_at(cut);
                        let file_color = if mark.verdict.is_empty() { hunt.map_or(theme::WOOL, |c| theme::mix(c, theme::WOOL, 0.55)) } else { theme::mix(theme::verdict_color(&mark.verdict), theme::WOOL, 0.45) };
                        let file_w = p.layout_no_wrap(file.to_string(), font.clone(), file_color).size().x;
                        // the name is what is read: the folder gives way to it
                        let dir_room = (room - file_w.min(room * 0.7)).max(40.0);
                        let x = cell_text(p, pos2(left, mid), dir_room, dir, font.clone(), theme::FAINT);
                        let x = said(file, file_color, x);
                        said(tag, theme::FAINT, x);
                    }
                    Col::Hunt => {
                        if let Some(c) = hunt {
                            let g = p.layout_no_wrap(hunt_word.to_string(), theme::sans(11.0), c);
                            let plate = Rect::from_min_size(pos2(left - 2.0, mid - 9.0), vec2((g.size().x + 14.0).min(room + 2.0), 18.0));
                            p.rect_filled(plate, 9.0, tint(c, 0.16));
                            p.rect_stroke(plate, 9.0, Stroke::new(1.0, tint(c, 0.8)), egui::StrokeKind::Inside);
                            p.with_clip_rect(plate.intersect(clip)).galley(pos2(plate.left() + 7.0, mid - g.size().y * 0.5), g, c);
                        } else {
                            said(hunt_word, theme::FAINT, left);
                        }
                    }
                    Col::Score => {
                        if r.score != NO_SCORE {
                            // how rare the record is, as a length and as its number
                            let c = hunt.unwrap_or(theme::FAINT);
                            let bar = Rect::from_min_size(pos2(left, mid - 3.0), vec2((room - 30.0).max(8.0), 6.0));
                            p.rect_filled(bar, 3.0, theme::PANEL);
                            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * r.score as f32 / 100.0, 6.0)), 3.0, tint(c, 0.85));
                            p.text(pos2(right - 2.0, mid), Align2::RIGHT_CENTER, r.score.to_string(), font.clone(), c);
                        }
                    }
                    Col::Why => {
                        said(t.sym_text(r, Col::Why), theme::DIM, left);
                    }
                    Col::Verdict => {
                        if !mark.verdict.is_empty() {
                            let c = theme::verdict_color(&mark.verdict);
                            p.circle_filled(pos2(left + 3.0, mid), 3.5, c);
                            said(&mark.verdict, c, left + 11.0);
                        }
                    }
                    Col::Notes => {
                        said(&mark.notes, theme::mix(theme::WOOL, theme::DIM, 0.4), left);
                    }
                    Col::Meta => {
                        said(t.meta(r), theme::DIM, left);
                    }
                    other => {
                        said(t.sym_text(r, *other), theme::DIM, left);
                    }
                }
            }
            if resp.clicked() {
                let mods = ui.input(|i| i.modifiers);
                let how = if mods.shift {
                    Pick::Range
                } else if mods.command || mods.ctrl {
                    Pick::Toggle
                } else {
                    Pick::One
                };
                actions.push(Action::Cursor(row_ix, how));
            }
            if resp.double_clicked() {
                app.detail_open = true;
            }
            if resp.secondary_clicked() && !picked {
                actions.push(Action::Cursor(row_ix, Pick::One));
            }
            egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(320.0);
                let name = t.name(r);
                let bare = bare_path(name);
                let folder = table::folder_of(name, 0);
                ui.colored_label(theme::DIM, short(bare, 60));
                ui.separator();
                if ui.button("Copy the path").clicked() {
                    actions.push(Action::Copy(bare.to_string()));
                    ui.close();
                }
                if ui.button("Copy the row (as in the CSV)").clicked() {
                    actions.push(Action::CopyRow(row_ix));
                    ui.close();
                }
                ui.separator();
                if !folder.is_empty() && ui.button(format!("Only this folder: {}", short(folder, 34))).clicked() {
                    actions.push(Action::Term(folder_term(folder, false)));
                    ui.close();
                }
                if !folder.is_empty() && ui.button(format!("Leave this folder out: {}", short(folder, 30))).clicked() {
                    actions.push(Action::Term(folder_term(folder, true)));
                    ui.close();
                }
                if !t.meta(r).is_empty() && ui.button(format!("Every row of this file (meta {})", short(t.meta(r), 20))).on_hover_text("The rows of the same record (MFT entry, inode): its other timestamps, its $FILE_NAME rows, its streams").clicked() {
                    actions.push(Action::Term(record_term(&t, r)));
                    ui.close();
                }
                if r.has_time() {
                    for (label, half) in [("A minute around this moment", 30), ("An hour around this moment", 1800), ("The day of this moment", -1)] {
                        if ui.button(label).clicked() {
                            let (from, to) = if half < 0 { (r.secs.div_euclid(86_400) * 86_400, r.secs.div_euclid(86_400) * 86_400 + 86_399) } else { (r.secs - half, r.secs + half) };
                            actions.push(Action::Range(Some(from), Some(to)));
                            actions.push(Action::ScrollTo(row_ix));
                            ui.close();
                        }
                    }
                }
                ui.separator();
                let rows = if many && picked { app.targets() } else { vec![row_ix] };
                let label = if rows.len() > 1 { format!("These {} rows in agentc00pr", rows.len()) } else { "This row in agentc00pr".to_string() };
                if ui.button(label).clicked() {
                    actions.push(Action::Agent(rows));
                    ui.close();
                }
                if ui.button(format!("Pick every row shown ({})", thousands(total as u64))).clicked() {
                    actions.push(Action::SelectAll);
                    ui.close();
                }
                ui.separator();
                for v in table::VERDICTS {
                    let label = if mark.verdict == v && !many { format!("Take the mark off ({})", v) } else if many && picked { format!("Mark the {} rows picked {}", app.selected.len(), v) } else { format!("Mark {}", v) };
                    if ui.button(label).clicked() {
                        actions.push(Action::Verdict(v));
                        ui.close();
                    }
                }
            });
        }

        if over > 0.0 {
            let (track, resp) = ui.allocate_exact_size(vec2(full, 8.0), Sense::click_and_drag());
            let len = (full * full / total_w).max(30.0);
            if let Some(pos) = resp.interact_pointer_pos() {
                app.hscroll = (((pos.x - track.left() - len * 0.5) / (full - len).max(1.0)).clamp(0.0, 1.0)) * over;
            }
            let x = track.left() + (full - len) * (app.hscroll / over);
            ui.painter().rect_filled(track, 3.0, theme::PANEL);
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, track.top()), vec2(len, 8.0)), 3.0, if resp.hovered() || resp.dragged() { theme::DIM } else { theme::FAINT });
        }
    });
}

/// The term that keeps (or leaves out) the files of a folder.
fn folder_term(folder: &str, not: bool) -> String {
    let sep = if folder.contains('/') && !folder.contains('\\') { '/' } else { '\\' };
    format!("{}path:\"{}{}\"", if not { "-" } else { "" }, folder.trim_end_matches(sep), sep)
}

/// The terms that keep the rows of the record a row is of.
fn record_term(t: &table::Table, r: &table::Row) -> String {
    let quote = |s: &str| if s.contains(char::is_whitespace) { format!("\"{s}\"") } else { s.to_string() };
    let mut terms = vec![format!("meta={}", quote(t.meta(r)))];
    for col in [Col::Volume, Col::Host] {
        let v = t.sym_text(r, col);
        if !v.is_empty() {
            terms.push(format!("{}={}", col.name(), quote(v)));
        }
    }
    terms.join(" ")
}

/// With no row to show: why, and what brings them back.
fn empty(app: &App, ui: &egui::Ui, area: Rect) {
    let p = ui.painter().with_clip_rect(area);
    let at = pos2(area.left() + 18.0, area.top() + 26.0);
    if !app.settled() {
        p.text(at, Align2::LEFT_CENTER, "Narrowing the rows...", theme::sans(14.0), theme::DIM);
        return;
    }
    if app.t.rows.is_empty() {
        p.text(at, Align2::LEFT_CENTER, "This timeline has a header and no rows.", theme::strong(15.0), theme::WOOL);
        p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, "The evidence it was written from gave nothing: see what allymacb said when it wrote it.", theme::sans(13.0), theme::DIM);
        return;
    }
    p.text(at, Align2::LEFT_CENTER, "No row passes the filters.", theme::strong(15.0), theme::WOOL);
    let f = app.filter();
    let mut lines: Vec<String> = Vec::new();
    if f.from.is_some() || f.to.is_some() {
        lines.push(format!("time range: {} to {}", f.from.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the start".into()), f.to.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the end".into())));
    }
    for c in &f.clauses {
        lines.push(c.text());
    }
    if !f.events.is_empty() {
        lines.push(format!("{} row(s) named by agentc00pr", f.events.len()));
    }
    p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, format!("{} rows are in the timeline; these leave none:", thousands(app.t.rows.len() as u64)), theme::sans(13.0), theme::DIM);
    for (i, l) in lines.iter().take(12).enumerate() {
        p.text(at + vec2(14.0, 48.0 + i as f32 * 19.0), Align2::LEFT_CENTER, short(l, 110), theme::mono(12.0), theme::ACCENT);
    }
    p.text(at + vec2(0.0, 58.0 + lines.len().min(12) as f32 * 19.0), Align2::LEFT_CENTER, "\"Clear every filter\", above, brings every row back.", theme::sans(13.0), theme::FAINT);
    let _ = View::Timeline;
}
