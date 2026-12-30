use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Visuals,
};
use std::sync::Arc;

// Unified dark obsidian-slate pro hardware console palette
pub const MA_VOID: Color32 = Color32::from_rgb(0x0D, 0x11, 0x17);
pub const MA_SCREEN: Color32 = Color32::from_rgb(0x12, 0x17, 0x1F);
pub const MA_PANEL: Color32 = Color32::from_rgb(0x19, 0x20, 0x2B);
pub const MA_BAR: Color32 = Color32::from_rgb(0x17, 0x1D, 0x27);
pub const MA_KEY: Color32 = Color32::from_rgb(0x21, 0x29, 0x36);
pub const MA_KEY_HOVER: Color32 = Color32::from_rgb(0x2B, 0x35, 0x45);
pub const MA_BORDER: Color32 = Color32::from_rgb(0x2D, 0x37, 0x48);
pub const MA_BORDER_STRONG: Color32 = Color32::from_rgb(0x41, 0x4F, 0x65);
pub const MA_TEXT: Color32 = Color32::from_rgb(0xEE, 0xF2, 0xF7);
pub const MA_MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const MA_DIM: Color32 = Color32::from_rgb(0x61, 0x70, 0x86);

// Semantic hardware accents (matched to reference console views)
pub const MA_YELLOW: Color32 = Color32::from_rgb(0xF5, 0xB7, 0x27);
pub const MA_AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const MA_GREEN: Color32 = Color32::from_rgb(0x2B, 0xD5, 0x6F);
pub const MA_CYAN: Color32 = Color32::from_rgb(0x2A, 0xC4, 0xF5);
pub const MA_BLUE: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const MA_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const MA_PURPLE: Color32 = Color32::from_rgb(0x9D, 0x5C, 0xFF);
pub const MA_PINK: Color32 = Color32::from_rgb(0xEC, 0x48, 0x99);

// DESKONTROLLED STAGES brand identity accents (sampled directly from attached logos)
pub const DS_ORANGE: Color32 = Color32::from_rgb(0xFF, 0x5A, 0x00);
pub const DS_CORAL: Color32 = Color32::from_rgb(0xFF, 0x2E, 0x54);
pub const DS_MAGENTA: Color32 = Color32::from_rgb(0xFF, 0x00, 0x99);
pub const DS_BLUE: Color32 = Color32::from_rgb(0x00, 0x7A, 0xFF);
pub const DS_CYAN: Color32 = Color32::from_rgb(0x2A, 0xC4, 0xF5);
pub const DS_WHITE: Color32 = Color32::from_rgb(0xF4, 0xFA, 0xFF);

const FONT_DISPLAY_ITALIC: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-ExtraBoldItalic.ttf");
const FONT_STAGES_BOLD: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf");

/// Bold slanted display font matching the DESKONTROLLED wordmark energy.
pub fn display_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Crisp geometric wide-ready bold font matching the STAGES wordmark.
pub fn stages_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("stages".into()))
}

/// Smooth horizontal brand gradient: Orange (#FF5A00) -> Coral (#FF2E54) -> Magenta (#FF0099).
pub fn brand_gradient_color(t: f32) -> Color32 {
    let tc = t.clamp(0.0, 1.0);
    if tc < 0.5 {
        let u = tc * 2.0;
        Color32::from_rgb(
            (DS_ORANGE.r() as f32 + (DS_CORAL.r() as f32 - DS_ORANGE.r() as f32) * u) as u8,
            (DS_ORANGE.g() as f32 + (DS_CORAL.g() as f32 - DS_ORANGE.g() as f32) * u) as u8,
            (DS_ORANGE.b() as f32 + (DS_CORAL.b() as f32 - DS_ORANGE.b() as f32) * u) as u8,
        )
    } else {
        let u = (tc - 0.5) * 2.0;
        Color32::from_rgb(
            (DS_CORAL.r() as f32 + (DS_MAGENTA.r() as f32 - DS_CORAL.r() as f32) * u) as u8,
            (DS_CORAL.g() as f32 + (DS_MAGENTA.g() as f32 - DS_CORAL.g() as f32) * u) as u8,
            (DS_CORAL.b() as f32 + (DS_MAGENTA.b() as f32 - DS_CORAL.b() as f32) * u) as u8,
        )
    }
}

fn install_brand_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "ds_display".to_owned(),
        Arc::new(FontData::from_static(FONT_DISPLAY_ITALIC)),
    );
    fonts.font_data.insert(
        "ds_stages".to_owned(),
        Arc::new(FontData::from_static(FONT_STAGES_BOLD)),
    );

    let prop_fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut display_chain = vec!["ds_display".to_owned()];
    display_chain.extend(prop_fallback.clone());
    fonts
        .families
        .insert(FontFamily::Name("display".into()), display_chain);

    let mut stages_chain = vec!["ds_stages".to_owned()];
    stages_chain.extend(prop_fallback);
    fonts
        .families
        .insert(FontFamily::Name("stages".into()), stages_chain);

    // Upgrade monospace readouts (BPM, DMX values, F-keys) with crisp JetBrainsMono Bold
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "ds_stages".to_owned());

    ctx.set_fonts(fonts);
}

pub fn apply_console_theme(ctx: &egui::Context) {
    install_brand_fonts(ctx);
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = MA_SCREEN;
    visuals.window_fill = MA_PANEL;
    visuals.extreme_bg_color = MA_VOID;
    visuals.faint_bg_color = Color32::from_rgb(0x16, 0x1C, 0x25);
    visuals.code_bg_color = MA_VOID;
    visuals.override_text_color = Some(MA_TEXT);

    visuals.widgets.noninteractive.bg_fill = MA_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, MA_BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MA_MUTED);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = MA_KEY;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, MA_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, MA_TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = MA_KEY_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, MA_BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0x33, 0x3F, 0x52);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, MA_YELLOW);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.widgets.open.bg_fill = MA_KEY_HOVER;
    visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, MA_YELLOW);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xF5, 0xB7, 0x27, 52);
    visuals.selection.stroke = Stroke::new(1.0_f32, MA_YELLOW);
    visuals.window_stroke = Stroke::new(1.0_f32, MA_BORDER_STRONG);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(7.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.window_margin = Margin::same(10);
        style.spacing.interact_size = egui::vec2(38.0, 24.0);
        style.spacing.slider_width = 130.0;

        style.text_styles.insert(TextStyle::Heading, display_font(15.5));
        style.text_styles.insert(TextStyle::Body, FontId::proportional(12.5));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(12.0));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(10.5));
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(11.2));
    });
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(MA_PANEL)
        .stroke(Stroke::new(1.0_f32, MA_BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
}

pub fn card_frame(active: bool, accent: Color32) -> egui::Frame {
    let border = if active { accent } else { MA_BORDER };
    let fill = if active {
        Color32::from_rgb(
            (0x1A_u16 + (accent.r() as u16) / 22).min(0x30) as u8,
            (0x20_u16 + (accent.g() as u16) / 22).min(0x36) as u8,
            (0x2A_u16 + (accent.b() as u16) / 22).min(0x42) as u8,
        )
    } else {
        Color32::from_rgb(0x1C, 0x23, 0x2E)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if active { 1.6_f32 } else { 1.0_f32 }, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(9))
}

pub fn tinted_frame(accent: Color32, active: bool) -> egui::Frame {
    let fill = if active {
        Color32::from_rgb(
            (0x17_u16 + (accent.r() as u16) / 14).min(0x36) as u8,
            (0x1C_u16 + (accent.g() as u16) / 14).min(0x3C) as u8,
            (0x24_u16 + (accent.b() as u16) / 14).min(0x46) as u8,
        )
    } else {
        Color32::from_rgb(0x17, 0x1D, 0x26)
    };
    let border = if active {
        accent
    } else {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(7))
}

pub fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return fallback;
    }
    let (Ok(r), Ok(g), Ok(b)) = (
        u8::from_str_radix(&clean[0..2], 16),
        u8::from_str_radix(&clean[2..4], 16),
        u8::from_str_radix(&clean[4..6], 16),
    ) else {
        return fallback;
    };
    Color32::from_rgb(r, g, b)
}

pub fn color_to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn tone_color(tone: &str) -> Color32 {
    match tone {
        "amber" => MA_AMBER,
        "blue" => MA_CYAN,
        "uv" => MA_PURPLE,
        "mixed" => MA_YELLOW,
        "red" => MA_RED,
        "green" => MA_GREEN,
        "pink" => MA_PINK,
        _ => Color32::from_rgb(0xF5, 0xE7, 0xC8),
    }
}
