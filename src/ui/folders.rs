//! The folders view: the rows shown, by the folder their file is in. Where the activity of
//! the time range chosen is: a folder with a thousand births in ten minutes says more
//! than a thousand rows read one by one. Enter, or a double click, shows its rows.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme::{self, tint};
use super::{caption, cell_text, Action, App, MOST_LISTED};
use crate::sheet::table::{self, thousands};

const LINE_H: f32 = 30.0;
const HEAD: f32 = 26.0;

/// What the folders are ordered by.
pub const SORTS: [&str; 5] = ["rows", "flagged", "deleted", "born", "last"];

/// The folders listed, in the order chosen.
pub fn listed(app: &App) -> Vec<usize> {
    let f = &app.folders;
    let mut ix: Vec<usize> = (0..f.len()).collect();
    match app.folder_sort {
        1 => ix.sort_by(|&a, &b| f[b].flagged.cmp(&f[a].flagged).then(f[b].rows.cmp(&f[a].rows))),
        2 => ix.sort_by(|&a, &b| f[b].deleted.cmp(&f[a].deleted).then(f[b].rows.cmp(&f[a].rows))),
        3 => ix.sort_by(|&a, &b| f[b].macb[3].cmp(&f[a].macb[3]).then(f[b].rows.cmp(&f[a].rows))),
        4 => ix.sort_by(|&a, &b| f[b].last.cmp(&f[a].last).then(f[b].rows.cmp(&f[a].rows))),
        _ => {}
    }
    ix.truncate(MOST_LISTED);
    ix
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
        let folders = app.folders.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let said = if !app.settled() { "counting the folders...".to_string() } else { format!("{} folders in the {} rows shown", thousands(folders.len() as u64), thousands(app.shown_len() as u64)) };
            ui.label(egui::RichText::new(said).font(theme::strong(14.0)).color(theme::WOOL));
            ui.add_space(10.0);
            ui.label(egui::RichText::new("summed at").color(theme::FAINT));
            for (depth, label, tip) in [(0usize, "each folder", "Every folder on its own (--folders-depth 0)"), (1, "depth 1", "Summed into the first folder under the root: C:\\Users, C:\\Windows, /home"), (2, "2", "Summed two folders deep: C:\\Users\\alice"), (3, "3", "Three folders deep"), (4, "4", "Four folders deep")] {
                if ui.add(super::toggle(label, app.folders_depth == depth, theme::ACCENT)).on_hover_text(tip).clicked() {
                    app.folders_depth = depth;
                }
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("most").color(theme::FAINT));
            for (k, s) in SORTS.iter().enumerate() {
                if ui.add(super::toggle(s, app.folder_sort == k, theme::ACCENT)).on_hover_text(match k {
                    0 => "The folder with most rows first",
                    1 => "The folder with most rows the hunt flagged first",
                    2 => "The folder with most rows of deleted files first",
                    3 => "The folder with most births first",
                    _ => "The folder touched last first",
                }).clicked() {
                    app.folder_sort = k;
                }
            }
        });
        ui.add_space(4.0);
        if folders.is_empty() {
            if app.settled() {
                ui.add_space(14.0);
                ui.label(egui::RichText::new(if app.t.rows.is_empty() { "This timeline has no rows." } else { "No row passes the filters, so there is no folder to count." }).font(theme::strong(15.0)).color(theme::WOOL));
                ui.label(egui::RichText::new("\"Clear every filter\", above, brings every row back.").color(theme::DIM));
            }
            return;
        }
        let shown = listed(app);
        let full = ui.available_width();
        // the columns: the folder takes what the numbers leave
        let nums = [("rows", 92.0), ("m", 64.0), ("a", 64.0), ("c", 64.0), ("b", 64.0), ("deleted", 72.0), ("flagged", 72.0)];
        let times = 2.0 * 138.0;
        let nums_w: f32 = nums.iter().map(|n| n.1).sum::<f32>() + times + 150.0;
        let name_w = (full - nums_w - 12.0).max(220.0);
        let (head, _) = ui.allocate_exact_size(vec2(full, HEAD), Sense::hover());
        {
            let p = ui.painter().with_clip_rect(head);
            p.rect_filled(head, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, theme::PANEL);
            p.text(pos2(head.left() + 12.0, head.center().y), Align2::LEFT_CENTER, "folder", theme::strong(10.5), theme::DIM);
            let mut x = head.left() + name_w + 150.0;
            p.text(pos2(head.left() + name_w + 8.0, head.center().y), Align2::LEFT_CENTER, "share of the rows", theme::strong(10.5), theme::DIM);
            for (k, (name, w)) in nums.iter().enumerate() {
                x += w;
                let c = if (1..=4).contains(&k) { theme::MACB[k - 1] } else { theme::DIM };
                p.text(pos2(x - 8.0, head.center().y), Align2::RIGHT_CENTER, *name, theme::strong(10.5), c);
            }
            p.text(pos2(x + 12.0, head.center().y), Align2::LEFT_CENTER, "first", theme::strong(10.5), theme::DIM);
            p.text(pos2(x + 12.0 + 138.0, head.center().y), Align2::LEFT_CENTER, "last", theme::strong(10.5), theme::DIM);
        }
        let most = folders.iter().map(|f| f.rows).max().unwrap_or(1).max(1) as f32;
        let hosts = app.t.facet(table::Col::Host).len() > 1;
        egui::ScrollArea::vertical().id_salt("folders").auto_shrink([false, false]).show_rows(ui, LINE_H, shown.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in range {
                let i = shown[k];
                let f = &folders[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(full, LINE_H), Sense::click());
                let p = ui.painter().with_clip_rect(rect);
                let on = app.folder_picked == Some(i);
                if on {
                    p.rect_filled(rect, 0.0, theme::ACCENT_DEEP);
                    p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, LINE_H)), 0.0, theme::ACCENT);
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, theme::PANEL);
                }
                p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, tint(theme::LINE_SOFT, 0.7)));
                let mid = rect.center().y;
                let label = if f.path.is_empty() { "(no folder: files at the root, or with no path)" } else { f.path.as_str() };
                let mut x = rect.left() + 12.0;
                if hosts && !f.host.is_empty() {
                    x = cell_text(&p, pos2(x, mid), 110.0, &f.host, theme::sans(11.5), theme::ACCENT) + 8.0;
                }
                cell_text(&p, pos2(x, mid), rect.left() + name_w - x, label, theme::mono(12.0), if f.flagged > 0 { theme::mix(theme::HEATHER, theme::WOOL, 0.6) } else { theme::WOOL });
                // its share of the rows, in the four colours of its letters
                let bar = Rect::from_min_size(pos2(rect.left() + name_w + 8.0, mid - 4.0), vec2(134.0, 8.0));
                p.rect_filled(bar, 2.0, theme::PANEL);
                let len = bar.width() * (f.rows as f32 / most).sqrt();
                let letters: u64 = f.macb.iter().sum::<u64>().max(1);
                let mut bx = bar.left();
                for (m, n) in f.macb.iter().enumerate() {
                    let w = len * *n as f32 / letters as f32;
                    if w > 0.0 {
                        p.rect_filled(Rect::from_min_size(pos2(bx, bar.top()), vec2(w, 8.0)), 0.0, theme::MACB[m]);
                        bx += w;
                    }
                }
                let mut x = rect.left() + name_w + 150.0;
                let values = [f.rows, f.macb[0], f.macb[1], f.macb[2], f.macb[3], f.deleted, f.flagged];
                for (k, ((_, w), v)) in nums.iter().zip(values).enumerate() {
                    x += w;
                    let c = match k {
                        0 => theme::WOOL,
                        5 if v > 0 => theme::SNOW,
                        6 if v > 0 => theme::HEATHER,
                        _ if v == 0 => theme::LINE,
                        _ => theme::DIM,
                    };
                    p.text(pos2(x - 8.0, mid), Align2::RIGHT_CENTER, thousands(v), theme::mono(12.0), c);
                }
                if f.first != table::NO_TIME {
                    p.text(pos2(x + 12.0, mid), Align2::LEFT_CENTER, table::fmt_time(f.first, 0, 0), theme::mono(11.0), theme::FAINT);
                    p.text(pos2(x + 12.0 + 138.0, mid), Align2::LEFT_CENTER, table::fmt_time(f.last, 0, 0), theme::mono(11.0), theme::FAINT);
                }
                if resp.clicked() {
                    app.folder_picked = Some(i);
                }
                if resp.double_clicked() {
                    actions.push(Action::FolderPick(i));
                }
                resp.on_hover_text(format!("{}\n{} rows. Double click, or Enter: its rows in the timeline", label, thousands(f.rows)));
            }
        });
        let _ = caption;
    });
}
