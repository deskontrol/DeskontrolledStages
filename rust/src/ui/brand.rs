use crate::ui::theme::{
    brand_gradient_color, display_font, stages_font, DS_BLUE, DS_CORAL, DS_CYAN, DS_MAGENTA,
    DS_ORANGE, DS_WHITE,
};
use eframe::egui::{self, Align2, Color32, ColorImage, IconData, Pos2, Rect, TextureHandle, TextureOptions, Vec2};

const LOGO_ICON_PNG: &[u8] = include_bytes!("../../assets/logo_icon.png");
const LOGO_HORIZONTAL_PNG: &[u8] = include_bytes!("../../assets/logo_horizontal.png");
const LOGO_WORDMARK_PNG: &[u8] = include_bytes!("../../assets/logo_wordmark.png");
const LOGO_STACKED_PNG: &[u8] = include_bytes!("../../assets/logo_stacked.png");
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../assets/window_icon.png");

fn decode_png_rgba(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn load_texture_from_png(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let (rgba, w, h) = decode_png_rgba(bytes)?;
    let color_img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture(name, color_img, TextureOptions::LINEAR))
}

/// Decodes the embedded square DESKONTROLLED STAGES icon for the native OS window/taskbar.
pub fn load_window_icon() -> Option<IconData> {
    let (rgba, width, height) = decode_png_rgba(WINDOW_ICON_PNG)?;
    Some(IconData {
        rgba,
        width,
        height,
    })
}

/// Lazy GPU texture cache for all embedded DESKONTROLLED STAGES logos.
#[derive(Default)]
pub struct BrandAssets {
    loaded: bool,
    pub icon: Option<TextureHandle>,
    pub horizontal: Option<TextureHandle>,
    pub wordmark: Option<TextureHandle>,
    pub stacked: Option<TextureHandle>,
}

impl BrandAssets {
    pub fn ensure_loaded(&mut self, ctx: &egui::Context) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.icon = load_texture_from_png(ctx, "ds_logo_icon", LOGO_ICON_PNG);
        self.horizontal = load_texture_from_png(ctx, "ds_logo_horizontal", LOGO_HORIZONTAL_PNG);
        self.wordmark = load_texture_from_png(ctx, "ds_logo_wordmark", LOGO_WORDMARK_PNG);
        self.stacked = load_texture_from_png(ctx, "ds_logo_stacked", LOGO_STACKED_PNG);
    }

    fn paint_tex(ui: &mut egui::Ui, tex: &TextureHandle, max_w: f32, max_h: f32) -> egui::Response {
        let raw = tex.size_vec2();
        let aspect = (raw.x / raw.y.max(1.0)).max(0.1);
        let mut h = max_h;
        let mut w = h * aspect;
        if w > max_w {
            w = max_w;
            h = w / aspect;
        }
        ui.add(egui::Image::from_texture((tex.id(), Vec2::new(w, h))))
    }

    pub fn show_horizontal(&self, ui: &mut egui::Ui, max_w: f32, max_h: f32) {
        if let Some(ref tex) = self.horizontal {
            Self::paint_tex(ui, tex, max_w, max_h);
        } else {
            draw_ds_inline_wordmark(ui, 12.0);
        }
    }

    pub fn show_icon(&self, ui: &mut egui::Ui, size: f32) {
        if let Some(ref tex) = self.icon {
            Self::paint_tex(ui, tex, size, size);
        } else {
            ui.label(egui::RichText::new("D").font(display_font(size * 0.72)).color(DS_ORANGE));
        }
    }

    pub fn show_wordmark(&self, ui: &mut egui::Ui, max_w: f32, max_h: f32) {
        if let Some(ref tex) = self.wordmark {
            Self::paint_tex(ui, tex, max_w, max_h);
        } else {
            draw_ds_inline_wordmark(ui, 12.0);
        }
    }

    pub fn show_stacked(&self, ui: &mut egui::Ui, max_w: f32, max_h: f32) {
        if let Some(ref tex) = self.stacked {
            Self::paint_tex(ui, tex, max_w, max_h);
        } else {
            draw_ds_hero_title(ui, 20.0);
        }
    }
}

/// Paints a sleek multi-stop neon energy line matching the DESKONTROLLED STAGES palette:
/// Orange -> Coral Red -> Electric Magenta -> Royal Blue -> Neon Cyan.
pub fn draw_neon_brand_line(painter: &egui::Painter, x0: f32, x1: f32, y: f32, height: f32) {
    let stops: [Color32; 5] = [DS_ORANGE, DS_CORAL, DS_MAGENTA, DS_BLUE, DS_CYAN];
    let total_w = (x1 - x0).max(1.0);
    let segs = 24usize;
    let seg_w = total_w / segs as f32;

    for i in 0..segs {
        let t = i as f32 / (segs.saturating_sub(1) as f32).max(1.0);
        let scaled = t * (stops.len() - 1) as f32;
        let idx = (scaled.floor() as usize).min(stops.len() - 2);
        let local_t = scaled - idx as f32;
        let a = stops[idx];
        let b = stops[idx + 1];
        let col = Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * local_t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * local_t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * local_t) as u8,
        );
        let rx0 = x0 + i as f32 * seg_w;
        let r = Rect::from_min_size(Pos2::new(rx0, y), Vec2::new(seg_w + 0.6, height));
        painter.rect_filled(r, egui::CornerRadius::ZERO, col);
        // Subtle glow halo underneath
        let glow = Rect::from_min_size(
            Pos2::new(rx0, y + height),
            Vec2::new(seg_w + 0.6, (height * 1.4).max(1.8)),
        );
        painter.rect_filled(
            glow,
            egui::CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38),
        );
    }
}

/// Renders compact inline text in the brand typography style:
/// slanted orange->magenta "DESKONTROLLED" + crisp cyan-edged "STAGES".
pub fn draw_ds_inline_wordmark(ui: &mut egui::Ui, size: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let mut job = egui::text::LayoutJob::default();
        let word = "DESKONTROLLED";
        let chars: Vec<char> = word.chars().collect();
        let denom = (chars.len().saturating_sub(1) as f32).max(1.0);
        for (i, ch) in chars.iter().enumerate() {
            let t = i as f32 / denom;
            let col = brand_gradient_color(t);
            job.append(
                &ch.to_string(),
                0.0,
                egui::TextFormat {
                    font_id: display_font(size),
                    color: col,
                    ..Default::default()
                },
            );
        }
        ui.label(job);
        ui.label(
            egui::RichText::new("STAGES")
                .font(stages_font(size * 0.94))
                .color(DS_WHITE),
        );
    });
}

/// Renders a section heading styled in the bold slanted DESKONTROLLED display font
/// with a subtle cyan rim shadow & orange->magenta gradient fill.
#[allow(dead_code)]
pub fn draw_ds_gradient_heading(ui: &mut egui::Ui, text: &str, size: f32) {
    let upper = text.to_uppercase();
    let chars: Vec<char> = upper.chars().collect();
    if chars.is_empty() {
        return;
    }
    let font = display_font(size);
    let est_w = (chars.len() as f32 * size * 0.64).max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(est_w, size + 6.0), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    let mut x = rect.left();
    let cy = rect.center().y;
    let denom = (chars.len().saturating_sub(1) as f32).max(1.0);
    for (i, ch) in chars.iter().enumerate() {
        let s = ch.to_string();
        let t = i as f32 / denom;
        let col = brand_gradient_color(t);
        // Subtle cyan outline glow offset
        p.text(
            Pos2::new(x + 0.8, cy + 0.8),
            Align2::LEFT_CENTER,
            &s,
            font.clone(),
            Color32::from_rgba_unmultiplied(DS_CYAN.r(), DS_CYAN.g(), DS_CYAN.b(), 120),
        );
        let g = p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            &s,
            font.clone(),
            col,
        );
        x += (g.width() + 0.5).max(size * 0.42);
    }
}

/// Stacked hero brand title for Settings / About / Modal headers:
/// "DESKONTROLLED" (slanted neon gradient + cyan edge) above "STAGES" (wide white + cyan glow).
pub fn draw_ds_hero_title(ui: &mut egui::Ui, size: f32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        draw_ds_gradient_heading(ui, "DESKONTROLLED", size);
        let spaced = "S T A G E S";
        let font = stages_font(size * 0.78);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new((spaced.len() as f32 * size * 0.48).max(90.0), size * 0.96), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let pos = Pos2::new(rect.left(), rect.center().y);
            // Soft cyan halo behind STAGES
            for (ox, oy) in [(-1.2_f32, 0.0_f32), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2)] {
                p.text(
                    Pos2::new(pos.x + ox, pos.y + oy),
                    Align2::LEFT_CENTER,
                    spaced,
                    font.clone(),
                    Color32::from_rgba_unmultiplied(DS_CYAN.r(), DS_CYAN.g(), DS_CYAN.b(), 135),
                );
            }
            p.text(pos, Align2::LEFT_CENTER, spaced, font, DS_WHITE);
        }
    });
}
