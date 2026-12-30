use crate::ui::theme::{
    brand_gradient_color, display_font, DS_CYAN, DS_MAGENTA, DS_ORANGE, MA_BORDER,
    MA_BORDER_STRONG, MA_DIM, MA_KEY, MA_MUTED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};
use std::f32::consts::{FRAC_PI_2, PI};

/// Hardware-style vertical fader with luminous glowing level fill, calibration ticks,
/// metallic horizontal cap, Shift-drag fine precision, and double-click reset.
pub fn ma3_vslider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    height: f32,
    width: f32,
    accent: Color32,
    label: &str,
    value_text: &str,
    reset_val: f32,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    let total_size = Vec2::new(width.max(36.0), height + 36.0);
    let (full_rect, mut response) = ui.allocate_exact_size(total_size, Sense::click_and_drag());

    let track_top = full_rect.top() + 18.0;
    let track_bottom = full_rect.bottom() - 18.0;
    let track_h = (track_bottom - track_top).max(20.0);
    let cx = full_rect.center().x;

    let mut changed = false;
    if response.double_clicked() {
        *value = reset_val.clamp(min, max);
        changed = true;
    } else if response.dragged() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let fine = ui.input(|i| i.modifiers.shift);
            if fine && response.dragged() {
                let delta_y = -response.drag_delta().y;
                let step = (delta_y / (track_h * 4.0)) * span;
                *value = (*value + step).clamp(min, max);
            } else {
                let t = ((track_bottom - pointer.y) / track_h).clamp(0.0, 1.0);
                *value = min + t * span;
            }
            changed = true;
        }
    }

    if changed {
        response.mark_changed();
    }

    if ui.is_rect_visible(full_rect) {
        let painter = ui.painter();
        let norm = ((*value - min) / span).clamp(0.0, 1.0);

        // Top numeric readout
        if !value_text.is_empty() {
            painter.text(
                Pos2::new(cx, full_rect.top() + 7.5),
                Align2::CENTER_CENTER,
                value_text,
                FontId::monospace(10.5),
                if norm > 0.01 { accent } else { MA_MUTED },
            );
        }

        // Recessed groove track
        let groove = Rect::from_center_size(
            Pos2::new(cx, (track_top + track_bottom) * 0.5),
            Vec2::new(6.5, track_h),
        );
        painter.rect(
            groove,
            CornerRadius::same(3),
            MA_VOID,
            Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x31, 0x40)),
            StrokeKind::Inside,
        );

        // Calibration ticks on both sides
        for step in 0..=8 {
            let ty = track_bottom - (step as f32 / 8.0) * track_h;
            let major = step % 2 == 0;
            let tick_w = if major { 6.5 } else { 3.5 };
            let tick_col = if major {
                Color32::from_rgb(0x4F, 0x5E, 0x74)
            } else {
                Color32::from_rgb(0x32, 0x3C, 0x4C)
            };
            painter.line_segment(
                [Pos2::new(cx - 7.5 - tick_w, ty), Pos2::new(cx - 6.5, ty)],
                Stroke::new(1.0_f32, tick_col),
            );
            painter.line_segment(
                [Pos2::new(cx + 6.5, ty), Pos2::new(cx + 7.5 + tick_w, ty)],
                Stroke::new(1.0_f32, tick_col),
            );
        }

        // Luminous active fill + subtle outer glow
        if norm > 0.008 {
            let fill_h = (track_h - 2.0) * norm;
            let fill_rect = Rect::from_min_max(
                Pos2::new(groove.left() + 1.0, track_bottom - 1.0 - fill_h),
                Pos2::new(groove.right() - 1.0, track_bottom - 1.0),
            );
            let glow_rect = fill_rect.expand2(Vec2::new(2.0, 0.5));
            painter.rect_filled(
                glow_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 42),
            );
            painter.rect_filled(fill_rect, CornerRadius::same(2), accent);
        }

        // Crisp dark-slate metallic fader cap with colored accent bevel
        let cap_y = track_bottom - norm * track_h;
        let cap_rect = Rect::from_center_size(Pos2::new(cx, cap_y), Vec2::new(26.0, 12.0));
        let cap_fill = if response.dragged() {
            Color32::from_rgb(0x5B, 0x67, 0x7A)
        } else if response.hovered() {
            Color32::from_rgb(0x49, 0x55, 0x68)
        } else {
            Color32::from_rgb(0x36, 0x41, 0x52)
        };
        let cap_border = if response.hovered() || response.dragged() || norm > 0.01 {
            accent
        } else {
            MA_BORDER_STRONG
        };
        painter.rect(
            cap_rect,
            CornerRadius::same(3),
            cap_fill,
            Stroke::new(1.2_f32, cap_border),
            StrokeKind::Inside,
        );
        // Center indicator stripe
        painter.line_segment(
            [
                Pos2::new(cap_rect.left() + 3.0, cap_y),
                Pos2::new(cap_rect.right() - 3.0, cap_y),
            ],
            Stroke::new(1.5_f32, if norm > 0.01 { Color32::WHITE } else { Color32::from_rgb(0x94, 0xA3, 0xB8) }),
        );

        // Bottom label
        if !label.is_empty() {
            painter.text(
                Pos2::new(cx, full_rect.bottom() - 6.5),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(10.0),
                MA_TEXT,
            );
        }
    }

    response
}

/// Wolfmix W1 style rotary encoder knob with glowing arc sweep.
/// Drag vertically to adjust, hold Shift for fine control, double-click to reset.
pub fn rotary_knob(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    diameter: f32,
    accent: Color32,
    label: &str,
    display_text: &str,
    reset_val: f32,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    let size = Vec2::new(diameter.max(46.0), diameter.max(46.0) + 22.0);
    let (full_rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());

    let mut changed = false;
    if response.double_clicked() {
        *value = reset_val.clamp(min, max);
        changed = true;
    } else if response.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let speed = if fine { 0.002 } else { 0.0075 };
        let dy = -response.drag_delta().y;
        *value = (*value + dy * speed * span).clamp(min, max);
        changed = true;
    }

    if changed {
        response.mark_changed();
    }

    if ui.is_rect_visible(full_rect) {
        let painter = ui.painter();
        let norm = ((*value - min) / span).clamp(0.0, 1.0);
        let center = Pos2::new(full_rect.center().x, full_rect.top() + diameter * 0.5 + 1.5);
        let radius = diameter * 0.39;

        let start_ang = PI * 0.75;
        let sweep = PI * 1.5;

        let arc_points = |end_t: f32| -> Vec<Pos2> {
            let steps = 28;
            (0..=steps)
                .map(|i| {
                    let frac = (i as f32 / steps as f32) * end_t;
                    let ang = start_ang + frac * sweep;
                    Pos2::new(
                        center.x + ang.cos() * (radius + 4.5),
                        center.y + ang.sin() * (radius + 4.5),
                    )
                })
                .collect()
        };

        painter.add(Shape::line(
            arc_points(1.0),
            Stroke::new(3.5_f32, Color32::from_rgb(0x28, 0x31, 0x40)),
        ));
        if norm > 0.005 {
            painter.add(Shape::line(
                arc_points(norm),
                Stroke::new(
                    6.0_f32,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 45),
                ),
            ));
            painter.add(Shape::line(arc_points(norm), Stroke::new(3.5_f32, accent)));
        }

        let body_fill = if response.dragged() {
            Color32::from_rgb(0x32, 0x3D, 0x4F)
        } else if response.hovered() {
            Color32::from_rgb(0x2A, 0x33, 0x43)
        } else {
            Color32::from_rgb(0x1E, 0x25, 0x31)
        };
        painter.circle_filled(center, radius - 0.5, body_fill);
        painter.circle_stroke(
            center,
            radius - 0.5,
            Stroke::new(
                1.0_f32,
                if response.hovered() || response.dragged() {
                    accent
                } else {
                    MA_BORDER_STRONG
                },
            ),
        );

        // Indicator tick line from inner ring toward rim
        let ang = start_ang + norm * sweep;
        let inner_p = Pos2::new(
            center.x + ang.cos() * (radius * 0.42),
            center.y + ang.sin() * (radius * 0.42),
        );
        let outer_p = Pos2::new(
            center.x + ang.cos() * (radius - 2.5),
            center.y + ang.sin() * (radius - 2.5),
        );
        painter.line_segment([inner_p, outer_p], Stroke::new(2.0_f32, accent));

        // Label below knob
        painter.text(
            Pos2::new(full_rect.center().x, full_rect.bottom() - 12.5),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.5),
            if response.hovered() || response.dragged() {
                accent
            } else {
                MA_MUTED
            },
        );
        // Numeric readout underneath label
        painter.text(
            Pos2::new(full_rect.center().x, full_rect.bottom() - 2.5),
            Align2::CENTER_CENTER,
            display_text,
            FontId::monospace(9.5),
            MA_TEXT,
        );
    }

    response
}

/// Interactive circular HSV hue/saturation color wheel painted on GPU.
pub fn color_wheel_picker(
    ui: &mut egui::Ui,
    r: &mut u8,
    g: &mut u8,
    b: &mut u8,
    diameter: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click_and_drag());
    let center = rect.center();
    let radius = diameter * 0.46;
    let mut changed = false;

    let (cur_h, cur_s, _cur_v) = rgb_to_hsv(*r, *g, *b);

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let v = pos - center;
            let dist = (v.length() / radius).clamp(0.0, 1.0);
            let mut ang = v.y.atan2(v.x);
            if ang < 0.0 {
                ang += 2.0 * PI;
            }
            let hue = (ang / (2.0 * PI)) * 360.0;
            let (nr, ng, nb) = hsv_to_rgb(hue, dist, 1.0);
            *r = nr;
            *g = ng;
            *b = nb;
            changed = true;
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        // Hue ring segments
        let segs = 72;
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * 2.0 * PI;
            let a1 = ((i + 1) as f32 / segs as f32) * 2.0 * PI;
            let hue = (i as f32 / segs as f32) * 360.0;
            let (cr, cg, cb) = hsv_to_rgb(hue, 0.95, 0.95);
            let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
            let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
            let p2 = Pos2::new(center.x + a1.cos() * (radius * 0.72), center.y + a1.sin() * (radius * 0.72));
            let p3 = Pos2::new(center.x + a0.cos() * (radius * 0.72), center.y + a0.sin() * (radius * 0.72));
            painter.add(Shape::convex_polygon(
                vec![p0, p1, p2, p3],
                Color32::from_rgb(cr, cg, cb),
                Stroke::NONE,
            ));
        }

        // Inner color preview disc
        let preview = Color32::from_rgb(*r, *g, *b);
        painter.circle_filled(center, radius * 0.64, preview);
        painter.circle_stroke(center, radius * 0.64, Stroke::new(1.5_f32, Color32::from_rgb(0x10, 0x15, 0x1C)));

        // Subtle outer border
        painter.circle_stroke(center, radius, Stroke::new(1.0_f32, MA_BORDER_STRONG));

        // Handle dot on wheel
        let h_ang = (cur_h / 360.0) * 2.0 * PI;
        let h_rad = radius * (0.72 + cur_s.clamp(0.0, 1.0) * 0.24);
        let hp = Pos2::new(center.x + h_ang.cos() * h_rad, center.y + h_ang.sin() * h_rad);
        painter.circle_filled(hp, 5.5, Color32::WHITE);
        painter.circle_stroke(hp, 5.5, Stroke::new(1.5_f32, Color32::BLACK));
    }

    changed
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta < f32::EPSILON {
        0.0
    } else if (max - rf).abs() < f32::EPSILON {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < f32::EPSILON {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let s = if max < f32::EPSILON { 0.0 } else { delta / max };
    (h, s, max)
}

/// Momentary hold-to-flash console button (returns true while pointer button is held down).
pub fn flash_button(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    accent: Color32,
    is_flashing: bool,
) -> (bool, Response) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let held = response.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let active = held || is_flashing;
        let fill = if active {
            accent
        } else if response.hovered() {
            Color32::from_rgb(0x31, 0x3C, 0x4E)
        } else {
            MA_KEY
        };
        let stroke_col = if active { accent } else { MA_BORDER_STRONG };
        let fg = if active { Color32::BLACK } else { MA_TEXT };
        ui.painter().rect(
            rect,
            CornerRadius::same(5),
            fill,
            Stroke::new(1.0_f32, stroke_col),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(10.5),
            fg,
        );
    }
    (held, response)
}

/// Pill-style ON / OFF switch button modeled after Wolfmix W1 rack switches.
pub fn on_off_toggle(ui: &mut egui::Ui, on: bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if on {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65)
        } else {
            MA_VOID
        };
        let stroke_col = if on { accent } else { MA_BORDER_STRONG };
        p.rect(
            rect,
            CornerRadius::same(10),
            bg,
            Stroke::new(1.0_f32, stroke_col),
            StrokeKind::Inside,
        );
        let knob_x = if on {
            rect.right() - 10.0
        } else {
            rect.left() + 10.0
        };
        p.circle_filled(
            Pos2::new(knob_x, rect.center().y),
            6.5,
            if on { accent } else { MA_MUTED },
        );
        p.text(
            Pos2::new(
                if on { rect.left() + 15.0 } else { rect.right() - 16.0 },
                rect.center().y,
            ),
            Align2::CENTER_CENTER,
            if on { "ON" } else { "OFF" },
            FontId::monospace(8.5),
            if on { Color32::WHITE } else { MA_DIM },
        );
    }
    resp
}

/// Compact hardware LED dot + label badge.
pub fn status_led(ui: &mut egui::Ui, on: bool, color: Color32, text: &str) {
    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        let c = dot_rect.center();
        if on {
            ui.painter().circle_filled(
                c,
                5.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 72),
            );
            ui.painter().circle_filled(c, 3.0, color);
        } else {
            ui.painter().circle_filled(c, 3.0, MA_DIM);
        }
        ui.label(
            egui::RichText::new(text)
                .size(10.5)
                .strong()
                .color(if on { color } else { MA_MUTED }),
        );
    });
}

/// Draws a crisp tinted pill badge matching the reference UI.
pub fn tiny_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34);
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 120),
        ))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(9.5).color(color).strong());
        });
}

/// Active keycap navigation button matching the header in the Workspace reference.
pub fn keycap_nav(ui: &mut egui::Ui, key_hint: &str, label: &str, active: bool) -> Response {
    let size = Vec2::new(76.0, 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active {
            Color32::from_rgb(0x2B, 0x26, 0x1A)
        } else if resp.hovered() {
            Color32::from_rgb(0x25, 0x2E, 0x3C)
        } else {
            Color32::from_rgb(0x1D, 0x24, 0x30)
        };
        let border = if active {
            DS_CYAN
        } else if resp.hovered() {
            MA_BORDER_STRONG
        } else {
            MA_BORDER
        };
        if active {
            p.rect_filled(
                rect.expand(1.5),
                CornerRadius::same(7),
                Color32::from_rgba_unmultiplied(DS_CYAN.r(), DS_CYAN.g(), DS_CYAN.b(), 34),
            );
        }
        p.rect(
            rect,
            CornerRadius::same(6),
            fill,
            Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, border),
            StrokeKind::Inside,
        );
        if active {
            let half = (rect.width() - 8.0) * 0.5;
            p.rect_filled(
                Rect::from_min_size(Pos2::new(rect.left() + 4.0, rect.top() + 1.2), Vec2::new(half, 2.0)),
                CornerRadius::same(1),
                DS_ORANGE,
            );
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0 + half, rect.top() + 1.2),
                    Vec2::new(half, 2.0),
                ),
                CornerRadius::same(1),
                DS_MAGENTA,
            );
        }
        // Keycap shortcut tag
        p.text(
            Pos2::new(rect.center().x, rect.top() + 12.0),
            Align2::CENTER_CENTER,
            key_hint,
            FontId::monospace(9.0),
            if active { MA_YELLOW } else { MA_DIM },
        );
        // Slanted brand display typography inside every menu keycap
        let font = display_font(8.8);
        if active {
            let mut job = egui::text::LayoutJob::default();
            let chars: Vec<char> = label.chars().collect();
            let denom = (chars.len().saturating_sub(1) as f32).max(1.0);
            for (i, ch) in chars.iter().enumerate() {
                let col = brand_gradient_color(i as f32 / denom);
                job.append(
                    &ch.to_string(),
                    0.0,
                    egui::TextFormat {
                        font_id: font.clone(),
                        color: col,
                        ..Default::default()
                    },
                );
            }
            let galley = p.layout_job(job);
            let pos = Pos2::new(
                rect.center().x - galley.size().x * 0.5,
                rect.bottom() - 11.0 - galley.size().y * 0.5,
            );
            p.galley(pos, galley, Color32::WHITE);
        } else {
            p.text(
                Pos2::new(rect.center().x, rect.bottom() - 11.0),
                Align2::CENTER_CENTER,
                label,
                font,
                MA_TEXT,
            );
        }
    }
    resp
}

#[allow(dead_code)]
pub fn angle_from_norm(n: f32) -> f32 {
    n * PI * 2.0 - FRAC_PI_2
}
