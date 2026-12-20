//! The look of the window: the family's night, in the ink of allymacb's own logo (a deep
//! plum), with the blue of its `A` for what the window answers with. The four letters of
//! MACB keep the colours the logo gives them, and the hunt keeps the two flowers every
//! window of the family uses: heather for what is significant, broom for a candidate.

use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Visuals};

/// The ink of the logo, as the night.
pub const INK: Color32 = Color32::from_rgb(18, 17, 34);
pub const INK_DEEP: Color32 = Color32::from_rgb(11, 10, 23);
pub const PANEL: Color32 = Color32::from_rgb(26, 24, 47);
pub const CARD: Color32 = Color32::from_rgb(36, 33, 63);
pub const LINE: Color32 = Color32::from_rgb(66, 61, 104);
pub const LINE_SOFT: Color32 = Color32::from_rgb(45, 41, 76);
/// The paper of the logo: what is read.
pub const WOOL: Color32 = Color32::from_rgb(244, 240, 232);
pub const DIM: Color32 = Color32::from_rgb(176, 174, 204);
pub const FAINT: Color32 = Color32::from_rgb(124, 121, 160);
/// allymacb's own colour: the blue of the `A` of its logo.
pub const ACCENT: Color32 = Color32::from_rgb(104, 156, 255);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(30, 44, 92);
/// The coral of the logo: its mark, and the `B`.
pub const CORAL: Color32 = Color32::from_rgb(255, 98, 126);
/// Heather: significant.
pub const HEATHER: Color32 = Color32::from_rgb(240, 107, 168);
/// Broom: candidate.
pub const BROOM: Color32 = Color32::from_rgb(242, 194, 48);
/// Snow: what is no longer on the volume (deleted, carved).
pub const SNOW: Color32 = Color32::from_rgb(127, 216, 245);
/// What went well.
pub const MOSS: Color32 = Color32::from_rgb(72, 208, 130);
/// The last light on the horizon: a warning.
pub const EMBER: Color32 = Color32::from_rgb(242, 166, 90);

/// The colours of m, a, c and b, as the logo has them.
pub const MACB: [Color32; 4] = [Color32::from_rgb(72, 208, 130), Color32::from_rgb(104, 156, 255), Color32::from_rgb(245, 172, 48), Color32::from_rgb(255, 98, 126)];

/// The colour of a hunt state; `None` for a row nothing flagged.
pub fn hunt_color(hunt: &str) -> Option<Color32> {
    match hunt {
        "significant" => Some(HEATHER),
        "candidate" => Some(BROOM),
        _ => None,
    }
}

pub fn verdict_color(v: &str) -> Color32 {
    match v {
        "confirmed" => HEATHER,
        "suspicious" => BROOM,
        "benign" => MOSS,
        _ => DIM,
    }
}

/// The colour of what happened to a file, when the evidence says it outright.
pub fn action_color(action: &str) -> Color32 {
    match action {
        "created" => MACB[0],
        "deleted" => SNOW,
        "renamed" => EMBER,
        "modified" => MACB[2],
        _ => DIM,
    }
}

/// `c` at `a` of its strength (0 to 1).
pub fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Between two colours.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The heavier cut of the letter: names, titles, what a button says.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

/// The letters of the window: Inter for what is said, JetBrains Mono for what the evidence
/// says (both under the SIL Open Font License, next to them in `resources/fonts`). What they
/// have no glyph for comes from the letters egui brings.
fn fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    };
    add("inter", include_bytes!("../../resources/fonts/Inter-Regular.ttf"));
    add("inter-strong", include_bytes!("../../resources/fonts/Inter-SemiBold.ttf"));
    add("jbmono", include_bytes!("../../resources/fonts/JetBrainsMono-Regular.ttf"));
    let rest = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".to_owned());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "jbmono".to_owned());
    let mut strong = vec!["inter-strong".to_owned()];
    strong.extend(rest);
    fonts.families.insert(FontFamily::Name("strong".into()), strong);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    let mut v = Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = INK;
    v.window_fill = PANEL;
    v.extreme_bg_color = INK_DEEP;
    v.faint_bg_color = PANEL;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.selection.bg_fill = tint(ACCENT, 0.35);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE_SOFT);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.hovered.bg_fill = mix(CARD, ACCENT, 0.2);
    v.widgets.hovered.weak_bg_fill = mix(CARD, ACCENT, 0.2);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.active.bg_fill = ACCENT_DEEP;
    v.widgets.active.weak_bg_fill = ACCENT_DEEP;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, WOOL);
    v.widgets.open.bg_fill = ACCENT_DEEP;
    v.widgets.open.weak_bg_fill = ACCENT_DEEP;
    let round = egui::CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = round;
    }
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(140) };
    ctx.set_visuals(v);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(19.0, FontFamily::Name("strong".into()))),
            (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
    });
}
