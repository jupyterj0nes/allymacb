//! The hunt view: the records the hunt flagged, one a line, the strongest first. A row of
//! the timeline is a timestamp; a finding is a file, with every flagged timestamp of it.
//! Enter, or a double click, shows its rows in the timeline.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme;
use super::{caption, cell_text, short, Action, App, MOST_LISTED};
use crate::sheet::table::{self, thousands, NO_SCORE};

const LINE_H: f32 = 44.0;

/// The findings listed: the ones of the state and the rule chosen, in rank order.
pub fn listed(app: &App) -> Vec<usize> {
    app.findings
        .iter()
        .enumerate()
        .filter(|(_, f)| app.finding_state.is_none_or(|s| f.state == s))
        .filter(|(_, f)| app.finding_rule.as_ref().is_none_or(|r| f.rules.iter().any(|x| x == r)))
        .map(|(i, _)| i)
        .take(MOST_LISTED)
        .collect()
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let findings = app.findings.clone();
    // ---- at the right, the finding picked, in full
    let picked = app.finding_picked.filter(|i| *i < findings.len());
    if let Some(i) = picked {
        let f = &findings[i];
        let width = (ui.available_width() * 0.32).clamp(340.0, 540.0);
        egui::Panel::right("finding").exact_size(width).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 0, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
            egui::Frame::new().fill(theme::PANEL).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                ui.set_width(ui.available_width());
                let c = theme::hunt_color(&f.state).unwrap_or(theme::DIM);
                ui.label(caption("THE FINDING"));
                egui::ScrollArea::vertical().id_salt("finding_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    let cut = f.name.rfind(['\\', '/']).map_or(0, |i| i + 1);
                    let (dir, file) = f.name.split_at(cut);
                    ui.add(egui::Label::new(egui::RichText::new(if file.is_empty() { f.name.as_str() } else { file }).font(theme::strong(15.0)).color(theme::WOOL)).wrap());
                    if !dir.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new(dir).font(theme::mono(11.5)).color(theme::DIM)).wrap());
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("#{}", i + 1)).font(theme::mono(13.0)).color(theme::DIM));
                        ui.label(egui::RichText::new(&f.state).font(theme::strong(13.0)).color(c));
                        if f.score != NO_SCORE {
                            ui.label(egui::RichText::new(format!("score {} of 100", f.score)).font(theme::mono(12.0)).color(c));
                        }
                    });
                    ui.add(egui::Label::new(egui::RichText::new(if f.state == "significant" { "Significant: unusual against the baseline of this same disk, beyond the false-discovery rate asked for (--alpha)." } else { "Candidate: among the most unusual of the investigation window, not beyond the rate asked for. Worth a look, not a statement." }).font(theme::sans(11.5)).color(theme::DIM)).wrap());
                    ui.add_space(6.0);
                    ui.label(caption("WHY IT IS UNUSUAL"));
                    for part in f.why.split("; ").filter(|s| !s.trim().is_empty()) {
                        ui.horizontal_top(|ui| {
                            ui.label(egui::RichText::new("\u{2022}").color(theme::FAINT));
                            ui.add(egui::Label::new(egui::RichText::new(part.trim()).font(theme::mono(11.5)).color(theme::WOOL)).wrap());
                        });
                    }
                    ui.add_space(6.0);
                    ui.label(caption("WHAT IT IS"));
                    let mut line = |name: &str, value: String| {
                        if !value.is_empty() {
                            ui.horizontal_top(|ui| {
                                ui.add_sized(vec2(84.0, 16.0), egui::Label::new(egui::RichText::new(name).font(theme::sans(11.0)).color(theme::FAINT)).halign(egui::Align::Min));
                                ui.add(egui::Label::new(egui::RichText::new(value).font(theme::mono(12.0)).color(theme::WOOL)).wrap());
                            });
                        }
                    };
                    line("flagged rows", thousands(f.rows as u64));
                    if f.first != table::NO_TIME {
                        line("first", table::fmt_time(f.first, 0, 0));
                        if f.last != f.first {
                            line("last", table::fmt_time(f.last, 0, 0));
                        }
                    }
                    line("host", f.host.clone());
                    line("volume", f.volume.clone());
                    line("meta", f.meta.clone());
                    if let Some(t) = &f.tested {
                        line("rank", format!("{} in the hunt's own table", t.rank));
                        line("p", t.p.clone());
                        line("q", t.q.clone());
                        line("signature", t.signature.clone());
                        line("evidence", t.evidence.clone());
                    }
                    ui.add_space(10.0);
                    let go = egui::Button::new(egui::RichText::new("Show its rows in the timeline").font(theme::strong(13.0)).color(theme::INK_DEEP)).fill(theme::ACCENT).min_size(vec2(0.0, 30.0));
                    if ui.add(go).on_hover_text("Every row of this record, flagged or not: the filter becomes its meta, volume and host (Enter)").clicked() {
                        actions.push(Action::Finding(i));
                    }
                    ui.add_space(4.0);
                    if ui.button("Copy the path").clicked() {
                        actions.push(Action::Copy(f.name.clone()));
                    }
                });
            });
        });
    }

    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 6 })).show(ui, |ui| {
        if findings.is_empty() {
            let area = ui.available_rect_before_wrap();
            let p = ui.painter();
            let at = pos2(area.left() + 18.0, area.top() + 26.0);
            let hunted = app.t.facet(table::Col::Hunt).iter().any(|(s, _)| !app.t.syms.text(*s).is_empty());
            if hunted {
                p.text(at, Align2::LEFT_CENTER, "The hunt flagged nothing in this timeline.", theme::strong(15.0), theme::WOOL);
                p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, "Every row of the investigation window is of a kind this disk has always had. That is a result, not a failure.", theme::sans(13.0), theme::DIM);
                p.text(at + vec2(0.0, 46.0), Align2::LEFT_CENTER, "A higher --alpha, or an earlier --investigation-from, makes the hunt say more.", theme::sans(13.0), theme::FAINT);
            } else {
                p.text(at, Align2::LEFT_CENTER, "This timeline was written without the hunt.", theme::strong(15.0), theme::WOOL);
                p.text(at + vec2(0.0, 24.0), Align2::LEFT_CENTER, "The hunt needs to know when the investigation starts. Write the timeline again with:", theme::sans(13.0), theme::DIM);
                p.text(at + vec2(0.0, 48.0), Align2::LEFT_CENTER, "allymacb -f disk.E01 --investigation-from 2026-11-01 -o timeline.csv", theme::mono(12.5), theme::ACCENT);
                p.text(at + vec2(0.0, 72.0), Align2::LEFT_CENTER, "docs/hunt.md says what it measures and what significant and candidate mean.", theme::sans(13.0), theme::FAINT);
            }
            return;
        }
        // ---- what there is, and the choices
        let significant = findings.iter().filter(|f| f.state == "significant").count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            ui.label(egui::RichText::new(format!("{} records flagged", thousands(findings.len() as u64))).font(theme::strong(14.0)).color(theme::WOOL));
            ui.label(egui::RichText::new(format!("{} significant, {} candidate{}", thousands(significant as u64), thousands((findings.len() - significant) as u64), app.hunt_table.as_ref().map(|s| format!("  \u{b7}  {s}")).unwrap_or_default())).color(theme::DIM));
            ui.add_space(8.0);
            for (state, label, c) in [(None, "all", theme::ACCENT), (Some("significant"), "significant", theme::HEATHER), (Some("candidate"), "candidate", theme::BROOM)] {
                if ui.add(super::toggle(label, app.finding_state == state, c)).clicked() {
                    app.finding_state = state;
                }
            }
            // the rules that fired, most findings first
            let mut rules: Vec<(String, usize)> = Vec::new();
            for f in findings.iter() {
                for r in &f.rules {
                    match rules.iter_mut().find(|(n, _)| n == r) {
                        Some((_, n)) => *n += 1,
                        None => rules.push((r.clone(), 1)),
                    }
                }
            }
            rules.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            if !rules.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("rules").color(theme::FAINT));
            }
            for (rule, n) in rules.iter().take(10) {
                let on = app.finding_rule.as_ref() == Some(rule);
                if ui.add(super::toggle(&format!("{rule}  {n}"), on, theme::EMBER)).on_hover_text("Only the findings this rule fired on. Again: all of them").clicked() {
                    app.finding_rule = if on { None } else { Some(rule.clone()) };
                }
            }
        });
        ui.add_space(4.0);
        let shown = listed(app);
        if shown.is_empty() {
            ui.label(egui::RichText::new("No finding is of that state and that rule.").color(theme::DIM));
            return;
        }
        let top_score = findings.iter().filter(|f| f.score != NO_SCORE).map(|f| f.score).max().unwrap_or(100).max(1);
        egui::ScrollArea::vertical().id_salt("findings").auto_shrink([false, false]).show_rows(ui, LINE_H, shown.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in range {
                let i = shown[k];
                let f = &findings[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_H), Sense::click());
                let p = ui.painter().with_clip_rect(rect);
                let c = theme::hunt_color(&f.state).unwrap_or(theme::DIM);
                let on = app.finding_picked == Some(i);
                let card = rect.shrink2(vec2(0.0, 2.0));
                p.rect_filled(card, 6.0, if on { theme::ACCENT_DEEP } else if resp.hovered() { theme::CARD } else { theme::PANEL });
                p.rect_filled(Rect::from_min_size(card.min, vec2(4.0, card.height())), egui::CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, c);
                if on {
                    p.rect_stroke(card, 6.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let (y1, y2) = (card.top() + 13.0, card.bottom() - 11.0);
                // rank, then how rare, as a length
                p.text(pos2(card.left() + 46.0, y1), Align2::RIGHT_CENTER, format!("#{}", i + 1), theme::mono(12.0), theme::DIM);
                if f.score != NO_SCORE {
                    let bar = Rect::from_min_size(pos2(card.left() + 14.0, y2 - 2.0), vec2(34.0, 4.0));
                    p.rect_filled(bar, 2.0, theme::INK);
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f.score as f32 / top_score as f32, 4.0)), 2.0, c);
                }
                let x0 = card.left() + 58.0;
                let right = card.right() - 12.0;
                // the state and the score, at the right
                let state = if f.score != NO_SCORE { format!("{}  {}", f.state, f.score) } else { f.state.clone() };
                let g = p.layout_no_wrap(state, theme::strong(11.5), c);
                let state_w = g.size().x;
                p.galley(pos2(right - state_w, y1 - g.size().y * 0.5), g, c);
                let when = if f.first == table::NO_TIME { String::new() } else { table::fmt_time(f.first, 0, 0) };
                let g = p.layout_no_wrap(format!("{}   {} row{}", when, f.rows, if f.rows == 1 { "" } else { "s" }), theme::mono(11.0), theme::FAINT);
                let when_w = g.size().x;
                p.galley(pos2(right - when_w, y2 - g.size().y * 0.5), g, theme::FAINT);
                // the file, then why
                let cut = f.name.rfind(['\\', '/']).map_or(0, |i| i + 1);
                let (dir, file) = f.name.split_at(cut);
                let room = right - state_w - 16.0 - x0;
                let file_w = p.layout_no_wrap(file.to_string(), theme::mono(12.5), theme::WOOL).size().x;
                let x = cell_text(&p, pos2(x0, y1), (room - file_w.min(room * 0.7)).max(40.0), dir, theme::mono(12.5), theme::FAINT);
                cell_text(&p, pos2(x, y1), x0 + room - x, file, theme::mono(12.5), theme::WOOL);
                let host = if f.host.is_empty() { String::new() } else { format!("{}  \u{b7}  ", f.host) };
                cell_text(&p, pos2(x0, y2), right - when_w - 16.0 - x0, &format!("{}{}", host, f.why), theme::sans(11.5), theme::DIM);
                if resp.clicked() {
                    app.finding_picked = Some(i);
                }
                if resp.double_clicked() {
                    actions.push(Action::Finding(i));
                }
                resp.on_hover_text(short(&f.name, 200));
            }
        });
    });
}
