//! The strip of activity: the rows that pass the filters, over time. A burst of writes is a
//! tall bar; what the hunt flagged is the part of the bar in its colour. A drag over it
//! sets the time range; a double click takes the range off.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use super::theme::{self, tint};
use super::{Action, App, SpanMode};
use crate::sheet::table::{self, thousands};

/// The height of the strip: a line of words, a gap, the bars, the line of the two ends.
pub(super) const HEIGHT: f32 = 106.0;
/// The room of the words above the bars, and the gap under them: nothing drawn for the
/// bars (the tallest one, the range, the line of the row picked, what is under the pointer)
/// goes into it.
pub(super) const WORDS: f32 = 22.0;
pub(super) const GAP: f32 = 8.0;

/// The time a place across the strip is.
fn time_at(app: &App, area: Rect, x: f32) -> i64 {
    let d = &app.density;
    let share = ((x - area.left()) / area.width().max(1.0)).clamp(0.0, 1.0) as f64;
    d.from + (share * (d.to - d.from) as f64).round() as i64
}

fn x_of(app: &App, area: Rect, secs: i64) -> f32 {
    let d = &app.density;
    area.left() + area.width() * ((secs - d.from) as f64 / ((d.to - d.from).max(1)) as f64).clamp(0.0, 1.0) as f32
}

/// A length of time, in the words it is said in.
pub fn span_words(secs: f64) -> String {
    let s = secs.max(1.0);
    if s < 90.0 {
        format!("{:.0} s", s)
    } else if s < 5400.0 {
        format!("{:.0} min", s / 60.0)
    } else if s < 129_600.0 {
        format!("{:.1} h", s / 3600.0)
    } else if s < 86_400.0 * 60.0 {
        format!("{:.1} days", s / 86_400.0)
    } else {
        format!("{:.1} years", s / (86_400.0 * 365.25))
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::Panel::top("strip").exact_size(HEIGHT).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 14, top: 2, bottom: 4 })).show(ui, |ui| {
        let full = ui.available_rect_before_wrap();
        ui.painter().rect_filled(full, 8.0, theme::PANEL);
        let d = app.density.clone();
        // the words above the bars
        let top = Rect::from_min_max(full.min + vec2(10.0, 3.0), pos2(full.right() - 8.0, full.top() + WORDS));
        let area = Rect::from_min_max(pos2(full.left() + 10.0, full.top() + WORDS + GAP), pos2(full.right() - 10.0, full.bottom() - 16.0));
        #[cfg(test)]
        {
            app.strip_rect = area;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center)));
        {
            let ui = &mut child;
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(super::caption("ROWS OVER TIME"));
            if d.bins.is_empty() || d.most() == 0 {
                ui.label(egui::RichText::new(if d.no_time > 0 { format!("none of the {} rows shown has a time", thousands(d.no_time)) } else { "no rows to draw".to_string() }).font(theme::sans(11.5)).color(theme::FAINT));
            } else {
                ui.label(egui::RichText::new(format!("each bar {}  \u{b7}  tallest {} rows  \u{b7}  drag to set the range, double click to take it off", span_words(d.step()), thousands(d.most() as u64))).font(theme::sans(11.5)).color(theme::FAINT));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let small = |s: &str, on: bool| egui::Button::new(egui::RichText::new(s.to_string()).font(theme::sans(11.0)).color(if on { theme::ACCENT } else { theme::DIM })).frame(false);
                if ui.add(small("whole span", app.span_mode == SpanMode::Whole)).on_hover_text("From the first row to the last, however far apart: a file dated 1601 or 2099 is in it").clicked() {
                    actions.push(Action::Span(SpanMode::Whole));
                }
                if ui.add(small("usual span", app.span_mode == SpanMode::Usual)).on_hover_text("Where nearly all the rows are: the few rows far from the rest (one in 200 at each end) are counted at the sides, not drawn").clicked() {
                    actions.push(Action::Span(SpanMode::Usual));
                }
                if (app.from.is_some() || app.to.is_some()) && ui.add(small("zoom to the range", matches!(app.span_mode, SpanMode::Custom(..)))).on_hover_text("The strip spans the time range chosen, so a narrower one can be dragged in it").clicked() {
                    let (a, b) = (app.from.unwrap_or(d.from), app.to.unwrap_or(d.to));
                    actions.push(Action::Span(SpanMode::Custom(a.min(b), a.max(b))));
                }
            });
        }
        if d.bins.is_empty() || d.most() == 0 {
            return;
        }
        let resp = ui.interact(area.expand2(vec2(0.0, 3.0)), egui::Id::unique("strip_drag"), Sense::click_and_drag());
        // (nothing of the bars is drawn above their own room: the words keep theirs)
        let p = ui.painter().with_clip_rect(Rect::from_min_max(pos2(full.left(), area.top() - 1.0), full.max));
        p.line_segment([area.left_bottom(), area.right_bottom()], Stroke::new(1.0, theme::LINE_SOFT));
        // the bars: by the square root of their rows, so a quiet hour is still seen beside a burst
        let n = d.bins.len();
        let w = area.width() / n as f32;
        let most = (d.most() as f32).sqrt().max(1.0);
        let (lo_t, hi_t) = (app.from.unwrap_or(i64::MIN), app.to.unwrap_or(i64::MAX));
        let ranged = app.from.is_some() || app.to.is_some();
        for (k, (&rows, &flagged)) in d.bins.iter().zip(&d.flagged).enumerate() {
            if rows == 0 {
                continue;
            }
            let h = ((rows as f32).sqrt() / most * area.height()).max(2.0);
            let x = area.left() + k as f32 * w;
            let start = d.from + (k as f64 * d.step()) as i64;
            let end = d.from + ((k + 1) as f64 * d.step()) as i64 - 1;
            let inside = !ranged || (end >= lo_t && start <= hi_t);
            let bar = Rect::from_min_max(pos2(x + 0.5, area.bottom() - h), pos2(x + (w - 0.5).max(1.0), area.bottom()));
            p.rect_filled(bar, 1.0, if inside { tint(theme::ACCENT, 0.78) } else { tint(theme::FAINT, 0.35) });
            if flagged > 0 {
                let fh = (h * (flagged as f32 / rows as f32).sqrt()).max(3.0).min(h);
                p.rect_filled(Rect::from_min_max(pos2(bar.left(), area.bottom() - fh), bar.right_bottom()), 1.0, if inside { theme::HEATHER } else { tint(theme::HEATHER, 0.45) });
            }
        }
        // the range chosen
        if ranged {
            let (a, b) = (x_of(app, area, lo_t.max(d.from)), x_of(app, area, hi_t.min(d.to)));
            if hi_t >= d.from && lo_t <= d.to {
                let r = Rect::from_min_max(pos2(a, area.top()), pos2(b.max(a + 2.0), area.bottom()));
                p.rect_filled(r, 2.0, tint(theme::ACCENT, 0.10));
                p.rect_stroke(r, 2.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
            }
        }
        // the row in the detail
        if let Some(r) = app.cursor.and_then(|c| app.t.rows.get(c as usize)).filter(|r| r.has_time() && r.secs >= d.from && r.secs <= d.to) {
            let x = x_of(app, area, r.secs);
            p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.5, theme::WOOL));
        }
        // the two ends, and what lies beyond them
        let foot = area.bottom() + 8.0;
        let before = if d.before > 0 { format!("   \u{25c0} {} earlier", thousands(d.before)) } else { String::new() };
        let after = if d.after > 0 { format!("{} later \u{25b6}   ", thousands(d.after)) } else { String::new() };
        p.text(pos2(area.left(), foot), Align2::LEFT_CENTER, format!("{}{}", table::fmt_time(d.from, 0, 0), before), theme::mono(10.5), theme::DIM);
        p.text(pos2(area.right(), foot), Align2::RIGHT_CENTER, format!("{}{}", after, table::fmt_time(d.to, 0, 0)), theme::mono(10.5), theme::DIM);
        if d.no_time > 0 {
            p.text(pos2(area.center().x, foot), Align2::CENTER_CENTER, format!("{} rows with no time are not drawn", thousands(d.no_time)), theme::sans(10.5), theme::FAINT);
        }

        // under the pointer: the time, and the rows of the bar
        if let Some(pos) = resp.hover_pos() {
            let k = (((pos.x - area.left()) / w) as usize).min(n - 1);
            let t = time_at(app, area, pos.x);
            p.line_segment([pos2(pos.x, area.top()), pos2(pos.x, area.bottom())], Stroke::new(1.0, tint(theme::WOOL, 0.5)));
            let said = format!("{}   {} rows{}", table::fmt_time(t, 0, 0), thousands(d.bins[k] as u64), if d.flagged[k] > 0 { format!(", {} flagged", thousands(d.flagged[k] as u64)) } else { String::new() });
            let g = p.layout_no_wrap(said, theme::mono(11.0), theme::WOOL);
            let x = (pos.x + 8.0).min(area.right() - g.size().x - 6.0).max(area.left());
            let plate = Rect::from_min_size(pos2(x - 4.0, area.top()), g.size() + vec2(8.0, 4.0));
            p.rect_filled(plate, 4.0, theme::INK_DEEP);
            p.galley(plate.min + vec2(4.0, 2.0), g, theme::WOOL);
        }
        let grab = egui::Id::unique("strip_from");
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            ui.data_mut(|m| m.insert_temp(grab, pos.x));
        }
        if resp.dragged()
            && let (Some(x0), Some(pos)) = (ui.data(|m| m.get_temp::<f32>(grab)), resp.interact_pointer_pos())
        {
            let r = Rect::from_min_max(pos2(x0.min(pos.x).max(area.left()), area.top()), pos2(x0.max(pos.x).min(area.right()), area.bottom()));
            p.rect_filled(r, 2.0, tint(theme::WOOL, 0.14));
            p.rect_stroke(r, 2.0, Stroke::new(1.0, theme::WOOL), egui::StrokeKind::Inside);
        }
        if resp.drag_stopped()
            && let (Some(x0), Some(pos)) = (ui.data(|m| m.get_temp::<f32>(grab)), ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos())))
        {
            ui.data_mut(|m| m.remove::<f32>(grab));
            if (pos.x - x0).abs() >= 3.0 {
                let (a, b) = (time_at(app, area, x0.min(pos.x)), time_at(app, area, x0.max(pos.x)));
                actions.push(Action::Range(Some(a), Some(b)));
            }
        }
        if resp.double_clicked() {
            actions.push(Action::Range(None, None));
        }
    });
}
