use bevy_egui::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};
use std::sync::Arc;

pub const GOLD: Color32 = Color32::from_rgb(212, 175, 55);
pub const GOLD_SOFT: Color32 = Color32::from_rgb(232, 206, 122);
pub const INK: Color32 = Color32::from_rgb(14, 12, 18);
pub const PANEL: Color32 = Color32::from_rgb(24, 20, 28);
pub const PANEL_RAISED: Color32 = Color32::from_rgb(34, 28, 38);
pub const PARCHMENT: Color32 = Color32::from_rgb(236, 224, 198);
pub const MUTED: Color32 = Color32::from_rgb(168, 156, 138);
pub const DANGER: Color32 = Color32::from_rgb(196, 84, 74);
pub const LINE: Color32 = Color32::from_rgb(92, 74, 42);

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_visuals(tabletop_visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.indent = 16.0;
        style.visuals.window_corner_radius = CornerRadius::same(10);
        style.visuals.menu_corner_radius = CornerRadius::same(8);
        let mut text_styles = style.text_styles.clone();
        text_styles.insert(TextStyle::Heading, FontId::new(26.0, FontFamily::Name("title".into())));
        text_styles.insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
        text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
        style.text_styles = text_styles;
    });
}

fn tabletop_visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(PARCHMENT);
    visuals.weak_text_color = Some(MUTED);
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL_RAISED;
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.extreme_bg_color = INK;
    visuals.faint_bg_color = Color32::from_rgb(30, 26, 34);
    visuals.text_edit_bg_color = Some(Color32::from_rgb(18, 16, 22));
    visuals.code_bg_color = Color32::from_rgb(18, 16, 22);
    visuals.hyperlink_color = GOLD_SOFT;
    visuals.warn_fg_color = GOLD;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = Color32::from_rgb(92, 70, 28);
    visuals.selection.stroke = Stroke::new(1.0, GOLD_SOFT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, PARCHMENT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(48, 40, 32);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 36, 30);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, PARCHMENT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(78, 60, 28);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(68, 52, 26);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, GOLD);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, GOLD_SOFT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.bg_fill = Color32::from_rgb(112, 84, 32);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(96, 72, 28);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, GOLD_SOFT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.open.bg_fill = Color32::from_rgb(58, 46, 28);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(48, 40, 28);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, GOLD);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, GOLD_SOFT);
    visuals
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut title_family = Vec::new();
    if let Some(bytes) = first_existing(&[
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
    ]) {
        fonts
            .font_data
            .insert("ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "ui".into());
        }
        title_family.push("ui".into());
    }
    if let Some(bytes) = first_existing(&[
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
        "/usr/share/fonts/truetype/baskerville/GFSBaskerville.otf",
    ]) {
        fonts
            .font_data
            .insert("title".into(), Arc::new(FontData::from_owned(bytes)));
        title_family.insert(0, "title".into());
    }
    if title_family.is_empty() {
        title_family = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
    }
    fonts
        .families
        .insert(FontFamily::Name("title".into()), title_family);
    ctx.set_fonts(fonts);
}

fn first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

pub fn title_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}
