use crate::types::{FixtureConfig, FixtureValues, GdtfFixtureDefinition, StagePosition};
use crate::ui::theme::{MA_BORDER, MA_CYAN, MA_DIM, MA_MUTED, MA_TEXT, MA_VOID, MA_YELLOW};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Vec2,
};
use std::collections::HashMap;

pub const STAGE_W: f32 = 720.0;
pub const STAGE_H: f32 = 316.0;

pub fn default_stage_pos(position: &str) -> StagePosition {
    match position {
        "left-lateral" => StagePosition { x: 112.0, y: 118.0, aim_x: 260.0, aim_y: 252.0 },
        "left-inner" => StagePosition { x: 268.0, y: 74.0, aim_x: 315.0, aim_y: 258.0 },
        "right-inner" => StagePosition { x: 452.0, y: 74.0, aim_x: 405.0, aim_y: 258.0 },
        "right-lateral" => StagePosition { x: 608.0, y: 118.0, aim_x: 460.0, aim_y: 252.0 },
        _ => StagePosition { x: 360.0, y: 70.0, aim_x: 360.0, aim_y: 258.0 },
    }
}

pub fn fixture_stage_pos(f: &FixtureConfig) -> StagePosition {
    f.stage_pos.clone().unwrap_or_else(|| default_stage_pos(&f.position))
}

fn visual_color(v: &FixtureValues, master_dimmer: u8, blackout: bool) -> (Color32, f32) {
    let eff_master = if blackout { 0.0 } else { (master_dimmer as f32 / 100.0).clamp(0.0, 1.0) };
    let intensity = (v.dim as f32 / 255.0) * eff_master;
    let r = (v.r as f32 + v.uv as f32 * 0.42).min(255.0) as u8;
    let g = (v.g as f32 + v.uv as f32 * 0.08).min(255.0) as u8;
    let b = (v.b as f32 + v.uv as f32 * 0.92).min(255.0) as u8;
    if r == 0 && g == 0 && b == 0 && intensity > 0.01 {
        (Color32::from_rgb(255, 232, 196), intensity)
    } else if r == 0 && g == 0 && b == 0 {
        (Color32::from_rgb(44, 52, 66), 0.0)
    } else {
        (Color32::from_rgb(r, g, b), intensity)
    }
}

fn read_pan_tilt_offset(f: &FixtureConfig, v: &FixtureValues, library: &[GdtfFixtureDefinition]) -> (f32, f32) {
    let Some(ref raw) = v.raw else {
        return (0.0, 0.0);
    };
    let Some(def) = f
        .fixture_def_id
        .as_deref()
        .and_then(|id| library.iter().find(|d| d.id == id))
    else {
        return (0.0, 0.0);
    };
    let Some(mode) = f
        .mode_id
        .as_deref()
        .and_then(|id| def.modes.iter().find(|m| m.id == id))
        .or_else(|| def.modes.first())
    else {
        return (0.0, 0.0);
    };
    let mut dx = 0.0;
    let mut dy = 0.0;
    for ch in &mode.channels {
        let attr = ch.primary_attribute();
        if attr == "Pan" {
            if let Some(&val) = raw.get(&ch.offset) {
                dx = ((val as f32 - 128.0) / 127.0) * 145.0;
            }
        } else if attr == "Tilt" {
            if let Some(&val) = raw.get(&ch.offset) {
                dy = ((val as f32 - 128.0) / 127.0) * 80.0;
            }
        }
    }
    (dx, dy)
}

pub enum StagePlotAction {
    SelectFixture(String),
    MoveFixture { id: String, pos: StagePosition },
}

#[derive(Default)]
pub struct StageDragState {
    pub fixture_id: Option<String>,
    pub dragging_aim: bool,
}

/// Draw a metallic truss bar with diagonal cross-bracing between two points.
fn draw_truss_segment(painter: &egui::Painter, a: Pos2, b: Pos2, thickness: f32, col: Color32) {
    let dir = b - a;
    let len = dir.length().max(1.0);
    let perp = Vec2::new(-dir.y / len, dir.x / len) * (thickness * 0.5);
    let a1 = a + perp;
    let a2 = a - perp;
    let b1 = b + perp;
    let b2 = b - perp;
    let stroke = Stroke::new(1.2_f32, col);
    painter.line_segment([a1, b1], stroke);
    painter.line_segment([a2, b2], stroke);

    let struts = (len / (thickness * 1.15)).round().max(2.0) as usize;
    let thin = Stroke::new(0.85_f32, col.gamma_multiply(0.7));
    for i in 0..struts {
        let t0 = i as f32 / struts as f32;
        let t1 = (i + 1) as f32 / struts as f32;
        let p0 = a1 + (b1 - a1) * t0;
        let p1 = a2 + (b2 - a2) * t0;
        let q0 = a1 + (b1 - a1) * t1;
        let q1 = a2 + (b2 - a2) * t1;
        painter.line_segment([p0, p1], thin);
        if i % 2 == 0 {
            painter.line_segment([p0, q1], thin);
        } else {
            painter.line_segment([p1, q0], thin);
        }
    }
    painter.line_segment([b1, b2], thin);
}

/// Interactive architectural 2D Stage Plot painted on GPU with truss rig, volumetric
/// layered light cones, glowing elliptical floor pools, and draggable fixtures/aim points.
pub fn show_stage_plot(
    ui: &mut egui::Ui,
    fixtures: &[FixtureConfig],
    values: &HashMap<String, FixtureValues>,
    library: &[GdtfFixtureDefinition],
    master_dimmer: u8,
    blackout: bool,
    selected_id: Option<&str>,
    edit_mode: bool,
    drag_state: &mut StageDragState,
    height_hint: f32,
) -> Option<StagePlotAction> {
    let avail_w = ui.available_width().max(220.0);
    let aspect = STAGE_H / STAGE_W;
    let plot_h = (avail_w * aspect).clamp(155.0, height_hint.max(175.0));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(avail_w, plot_h), Sense::click_and_drag());

    let scale_x = rect.width() / STAGE_W;
    let scale_y = rect.height() / STAGE_H;
    let to_screen = |x: f64, y: f64| -> Pos2 {
        Pos2::new(rect.left() + x as f32 * scale_x, rect.top() + y as f32 * scale_y)
    };
    let to_stage = |p: Pos2| -> (f64, f64) {
        (
            ((p.x - rect.left()) / scale_x).clamp(26.0, STAGE_W - 26.0) as f64,
            ((p.y - rect.top()) / scale_y).clamp(24.0, STAGE_H - 22.0) as f64,
        )
    };

    let mut action: Option<StagePlotAction> = None;

    if response.drag_started() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let mut hit_aim: Option<String> = None;
            let mut hit_fix: Option<String> = None;
            for f in fixtures {
                let sp = fixture_stage_pos(f);
                let aim_p = to_screen(sp.aim_x, sp.aim_y);
                let fix_p = to_screen(sp.x, sp.y);
                if edit_mode && pointer.distance(aim_p) <= 15.0 {
                    hit_aim = Some(f.id.clone());
                    break;
                }
                if pointer.distance(fix_p) <= 22.0 {
                    hit_fix = Some(f.id.clone());
                    break;
                }
            }
            if let Some(id) = hit_aim {
                drag_state.fixture_id = Some(id.clone());
                drag_state.dragging_aim = true;
                action = Some(StagePlotAction::SelectFixture(id));
            } else if let Some(id) = hit_fix {
                drag_state.fixture_id = Some(id.clone());
                drag_state.dragging_aim = false;
                action = Some(StagePlotAction::SelectFixture(id));
            }
        }
    }

    if edit_mode && response.dragged() {
        if let (Some(ref drag_id), Some(pointer)) = (&drag_state.fixture_id, response.interact_pointer_pos()) {
            if let Some(f) = fixtures.iter().find(|fx| &fx.id == drag_id) {
                let mut sp = fixture_stage_pos(f);
                let (sx, sy) = to_stage(pointer);
                if drag_state.dragging_aim {
                    sp.aim_x = sx;
                    sp.aim_y = sy;
                } else {
                    let dx = sx - sp.x;
                    let dy = sy - sp.y;
                    sp.x = sx;
                    sp.y = sy;
                    sp.aim_x = (sp.aim_x + dx).clamp(26.0, (STAGE_W - 26.0) as f64);
                    sp.aim_y = (sp.aim_y + dy).clamp(26.0, (STAGE_H - 22.0) as f64);
                }
                action = Some(StagePlotAction::MoveFixture {
                    id: drag_id.clone(),
                    pos: sp,
                });
            }
        }
    }

    if response.drag_stopped() {
        drag_state.fixture_id = None;
        drag_state.dragging_aim = false;
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);

        // Deep obsidian stage background
        painter.rect(rect, CornerRadius::same(8), MA_VOID, Stroke::new(1.0_f32, MA_BORDER), StrokeKind::Inside);

        // Subtle perspective back-wall grid
        let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 16);
        for gx in (72..720).step_by(72) {
            painter.line_segment(
                [to_screen(gx as f64, 16.0), to_screen(gx as f64, 294.0)],
                Stroke::new(1.0_f32, grid_col),
            );
        }
        for gy in (48..296).step_by(48) {
            painter.line_segment(
                [to_screen(20.0, gy as f64), to_screen(700.0, gy as f64)],
                Stroke::new(1.0_f32, grid_col),
            );
        }

        // Perspective dark stage deck
        let floor_pts = vec![
            to_screen(86.0, 212.0),
            to_screen(634.0, 212.0),
            to_screen(696.0, 290.0),
            to_screen(24.0, 290.0),
        ];
        painter.add(Shape::convex_polygon(
            floor_pts,
            Color32::from_rgb(0x13, 0x18, 0x22),
            Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x33, 0x45)),
        ));

        // Architectural truss towers & curved overhead arch rig
        let truss_col = Color32::from_rgb(0x47, 0x55, 0x69);
        let truss_w = (15.0 * scale_x.max(0.55)).clamp(8.0, 16.0);
        // Left & right vertical towers
        draw_truss_segment(&painter, to_screen(54.0, 282.0), to_screen(54.0, 86.0), truss_w, truss_col);
        draw_truss_segment(&painter, to_screen(666.0, 282.0), to_screen(666.0, 86.0), truss_w, truss_col);
        // Arching overhead truss segments
        draw_truss_segment(&painter, to_screen(54.0, 88.0), to_screen(170.0, 48.0), truss_w * 0.9, truss_col);
        draw_truss_segment(&painter, to_screen(170.0, 48.0), to_screen(550.0, 48.0), truss_w * 0.9, truss_col);
        draw_truss_segment(&painter, to_screen(550.0, 48.0), to_screen(666.0, 88.0), truss_w * 0.9, truss_col);

        let off = FixtureValues::off();

        // Layer 1: Volumetric multi-stop light cones & glowing elliptical floor pools
        for f in fixtures {
            let sp = fixture_stage_pos(f);
            let v = values.get(&f.id).unwrap_or(&off);
            let (color, intensity) = visual_color(v, master_dimmer, blackout);
            if intensity <= 0.015 {
                continue;
            }
            let (pdx, pdy) = read_pan_tilt_offset(f, v, library);
            let src = to_screen(sp.x, sp.y);
            let aim = to_screen(
                (sp.aim_x + pdx as f64).clamp(32.0, (STAGE_W - 32.0) as f64),
                (sp.aim_y + pdy as f64).clamp(90.0, (STAGE_H - 22.0) as f64),
            );

            let dir = aim - src;
            let len = dir.length().max(1.0);
            let perp = Vec2::new(-dir.y / len, dir.x / len);
            let outer_spread = (54.0 * scale_x.max(0.5)).clamp(20.0, 68.0);
            let inner_spread = outer_spread * 0.48;

            // Soft wide volumetric haze cone
            let haze_a = (intensity * 42.0).clamp(4.0, 52.0) as u8;
            painter.add(Shape::convex_polygon(
                vec![src, aim + perp * outer_spread, aim - perp * outer_spread],
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), haze_a),
                Stroke::NONE,
            ));

            // Bright core beam cone
            let core_a = (intensity * 92.0).clamp(10.0, 118.0) as u8;
            painter.add(Shape::convex_polygon(
                vec![src, aim + perp * inner_spread, aim - perp * inner_spread],
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), core_a),
                Stroke::NONE,
            ));

            // Floor elliptical halo (squashed vertically for perspective)
            let pool_rx = outer_spread * 1.1;
            let pool_ry = (outer_spread * 0.34).max(7.0);
            let outer_pts: Vec<Pos2> = (0..28)
                .map(|i| {
                    let a = (i as f32 / 28.0) * std::f32::consts::TAU;
                    Pos2::new(aim.x + a.cos() * pool_rx, aim.y + a.sin() * pool_ry)
                })
                .collect();
            let inner_pts: Vec<Pos2> = (0..24)
                .map(|i| {
                    let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                    Pos2::new(aim.x + a.cos() * pool_rx * 0.56, aim.y + a.sin() * pool_ry * 0.56)
                })
                .collect();
            painter.add(Shape::convex_polygon(
                outer_pts,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (intensity * 55.0).clamp(6.0, 72.0) as u8),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (intensity * 105.0).min(140.0) as u8)),
            ));
            painter.add(Shape::convex_polygon(
                inner_pts,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (intensity * 135.0).clamp(12.0, 175.0) as u8),
                Stroke::NONE,
            ));
        }

        // Layer 2: Aim lines & Fixture housings
        for f in fixtures {
            let sp = fixture_stage_pos(f);
            let v = values.get(&f.id).unwrap_or(&off);
            let (color, intensity) = visual_color(v, master_dimmer, blackout);
            let src = to_screen(sp.x, sp.y);
            let aim = to_screen(sp.aim_x, sp.aim_y);
            let is_sel = selected_id == Some(f.id.as_str());

            if edit_mode {
                painter.line_segment(
                    [src, aim],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x2A, 0xC4, 0xF5, 130)),
                );
                painter.circle_filled(aim, 6.0, MA_CYAN);
                painter.circle_stroke(aim, 6.0, Stroke::new(1.2_f32, Color32::BLACK));
            }

            let ring_col = if is_sel {
                MA_CYAN
            } else if intensity > 0.04 {
                color
            } else {
                Color32::from_rgb(0x47, 0x55, 0x69)
            };
            let body_r = (13.5 * scale_x.max(0.65)).clamp(10.0, 15.0);

            if is_sel {
                painter.circle_filled(
                    src,
                    body_r + 5.0,
                    Color32::from_rgba_unmultiplied(0x2A, 0xC4, 0xF5, 48),
                );
            }

            // Fixture yoke housing
            painter.circle_filled(src, body_r, Color32::from_rgb(0x18, 0x1F, 0x29));
            painter.circle_stroke(src, body_r, Stroke::new(if is_sel { 2.2_f32 } else { 1.4_f32 }, ring_col));

            // Glowing lens
            let lens_col = if intensity > 0.02 {
                Color32::from_rgba_unmultiplied(
                    color.r(),
                    color.g(),
                    color.b(),
                    (75.0 + intensity * 180.0).min(255.0) as u8,
                )
            } else {
                Color32::from_rgb(0x29, 0x33, 0x42)
            };
            painter.circle_filled(src, body_r * 0.56, lens_col);

            // Number label above fixture
            painter.text(
                Pos2::new(src.x, src.y - body_r - 8.0),
                Align2::CENTER_CENTER,
                format!("{}", f.number),
                FontId::monospace(9.5),
                if is_sel { MA_CYAN } else { MA_MUTED },
            );

            // Short label & dimmer % underneath with legible dark pill
            let pct = if blackout {
                0
            } else {
                ((v.dim as f32 / 255.0) * (master_dimmer as f32 / 100.0) * 100.0).round() as i32
            };
            let lbl_txt = format!("{} · {}%", f.short_name, pct);
            let lbl_pos = Pos2::new(src.x, src.y + body_r + 11.0);
            let lbl_rect = Rect::from_center_size(lbl_pos, Vec2::new((lbl_txt.len() as f32 * 5.6 + 8.0).max(46.0), 13.0));
            painter.rect_filled(lbl_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0x0D, 0x11, 0x17, 210));
            painter.text(
                lbl_pos,
                Align2::CENTER_CENTER,
                lbl_txt,
                FontId::proportional(8.8),
                if is_sel { MA_YELLOW } else { MA_TEXT },
            );
        }

        // Subtle stage deck label
        painter.text(
            to_screen(360.0, 299.0),
            Align2::CENTER_CENTER,
            "FRENTE / PÚBLICO",
            FontId::monospace(9.0),
            MA_DIM,
        );

        // Blackout overlay
        if blackout {
            let badge = Rect::from_center_size(rect.center(), Vec2::new(164.0, 30.0));
            painter.rect(
                badge,
                CornerRadius::same(6),
                Color32::from_rgba_unmultiplied(0xEF, 0x44, 0x44, 228),
                Stroke::new(1.0_f32, Color32::WHITE),
                StrokeKind::Inside,
            );
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "BLACKOUT ACTIVO",
                FontId::monospace(12.0),
                Color32::WHITE,
            );
        }
    }

    action
}

/// Compact GPU-painted miniature Stage Plot preview for Scene cards.
/// Reuses the exact stage rig geometry, truss arch, volumetric light cones,
/// elliptical floor pools, and Pan/Tilt offsets (animating in real time for FX scenes).
#[allow(clippy::too_many_arguments)]
pub fn draw_stage_preview_mini(
    ui: &mut egui::Ui,
    fixtures: &[FixtureConfig],
    values: &HashMap<String, FixtureValues>,
    library: &[GdtfFixtureDefinition],
    width: f32,
    height: f32,
    accent: Color32,
    is_fx_live: bool,
    has_fx_fallback: bool,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter_at(rect);
    let scale_x = rect.width() / STAGE_W;
    let scale_y = rect.height() / STAGE_H;
    let to_screen = |x: f64, y: f64| -> Pos2 {
        Pos2::new(
            rect.left() + x as f32 * scale_x,
            rect.top() + y as f32 * scale_y,
        )
    };

    // Deep obsidian stage frame, subtly tinted when animating FX live
    let border_col = if is_fx_live {
        accent.gamma_multiply(0.65)
    } else {
        Color32::from_rgb(0x28, 0x31, 0x40)
    };
    painter.rect(
        rect,
        CornerRadius::same(5),
        MA_VOID,
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Inside,
    );

    // Subtle back-wall grid
    let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 14);
    for gx in (120..720).step_by(120) {
        painter.line_segment(
            [to_screen(gx as f64, 18.0), to_screen(gx as f64, 290.0)],
            Stroke::new(0.75_f32, grid_col),
        );
    }
    for gy in (80..290).step_by(70) {
        painter.line_segment(
            [to_screen(24.0, gy as f64), to_screen(696.0, gy as f64)],
            Stroke::new(0.75_f32, grid_col),
        );
    }

    // Perspective dark stage deck
    let floor_pts = vec![
        to_screen(86.0, 212.0),
        to_screen(634.0, 212.0),
        to_screen(696.0, 292.0),
        to_screen(24.0, 292.0),
    ];
    painter.add(Shape::convex_polygon(
        floor_pts,
        Color32::from_rgb(0x13, 0x18, 0x22),
        Stroke::new(0.8_f32, Color32::from_rgb(0x28, 0x33, 0x45)),
    ));

    // Compact metallic truss towers & overhead arch rig
    let truss_col = Color32::from_rgb(0x47, 0x55, 0x69);
    let truss_w = (15.0 * scale_x).clamp(2.8, 5.5);
    draw_truss_segment(&painter, to_screen(54.0, 282.0), to_screen(54.0, 86.0), truss_w, truss_col);
    draw_truss_segment(&painter, to_screen(666.0, 282.0), to_screen(666.0, 86.0), truss_w, truss_col);
    draw_truss_segment(&painter, to_screen(54.0, 88.0), to_screen(170.0, 48.0), truss_w * 0.9, truss_col);
    draw_truss_segment(&painter, to_screen(170.0, 48.0), to_screen(550.0, 48.0), truss_w * 0.9, truss_col);
    draw_truss_segment(&painter, to_screen(550.0, 48.0), to_screen(666.0, 88.0), truss_w * 0.9, truss_col);

    let off = FixtureValues::off();

    // Layer 1: Volumetric light cones & glowing elliptical floor pools
    for f in fixtures {
        let sp = fixture_stage_pos(f);
        let v = values.get(&f.id).unwrap_or(&off);
        let (color, intensity) = visual_color(v, 100, false);
        if intensity <= 0.015 {
            continue;
        }
        let (pdx, pdy) = read_pan_tilt_offset(f, v, library);
        let src = to_screen(sp.x, sp.y);
        let aim = to_screen(
            (sp.aim_x + pdx as f64).clamp(32.0, (STAGE_W - 32.0) as f64),
            (sp.aim_y + pdy as f64).clamp(90.0, (STAGE_H - 22.0) as f64),
        );

        let dir = aim - src;
        let len = dir.length().max(1.0);
        let perp = Vec2::new(-dir.y / len, dir.x / len);
        let outer_spread = (56.0 * scale_x).clamp(9.0, 22.0);
        let inner_spread = outer_spread * 0.48;

        // Soft wide haze cone
        let haze_a = (intensity * 54.0).clamp(6.0, 64.0) as u8;
        painter.add(Shape::convex_polygon(
            vec![src, aim + perp * outer_spread, aim - perp * outer_spread],
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), haze_a),
            Stroke::NONE,
        ));

        // Bright core cone
        let core_a = (intensity * 116.0).clamp(14.0, 145.0) as u8;
        painter.add(Shape::convex_polygon(
            vec![src, aim + perp * inner_spread, aim - perp * inner_spread],
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), core_a),
            Stroke::NONE,
        ));

        // Elliptical floor pool
        let pool_rx = outer_spread * 1.12;
        let pool_ry = (outer_spread * 0.34).max(2.6);
        let outer_pts: Vec<Pos2> = (0..18)
            .map(|i| {
                let a = (i as f32 / 18.0) * std::f32::consts::TAU;
                Pos2::new(aim.x + a.cos() * pool_rx, aim.y + a.sin() * pool_ry)
            })
            .collect();
        let inner_pts: Vec<Pos2> = (0..14)
            .map(|i| {
                let a = (i as f32 / 14.0) * std::f32::consts::TAU;
                Pos2::new(
                    aim.x + a.cos() * pool_rx * 0.56,
                    aim.y + a.sin() * pool_ry * 0.56,
                )
            })
            .collect();
        painter.add(Shape::convex_polygon(
            outer_pts,
            Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (intensity * 68.0).clamp(8.0, 88.0) as u8,
            ),
            Stroke::NONE,
        ));
        painter.add(Shape::convex_polygon(
            inner_pts,
            Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (intensity * 155.0).clamp(16.0, 198.0) as u8,
            ),
            Stroke::NONE,
        ));
    }

    // Layer 2: Compact fixture housings & glowing lenses
    let body_r = (13.5 * scale_x).clamp(2.8, 5.0);
    for f in fixtures {
        let sp = fixture_stage_pos(f);
        let v = values.get(&f.id).unwrap_or(&off);
        let (color, intensity) = visual_color(v, 100, false);
        let src = to_screen(sp.x, sp.y);

        let ring_col = if intensity > 0.04 {
            color
        } else {
            Color32::from_rgb(0x47, 0x55, 0x69)
        };
        painter.circle_filled(src, body_r, Color32::from_rgb(0x18, 0x1F, 0x29));
        painter.circle_stroke(src, body_r, Stroke::new(0.85_f32, ring_col));

        let lens_col = if intensity > 0.02 {
            Color32::from_rgba_unmultiplied(
                color.r(),
                color.g(),
                color.b(),
                (90.0 + intensity * 165.0).min(255.0) as u8,
            )
        } else {
            Color32::from_rgb(0x29, 0x33, 0x42)
        };
        painter.circle_filled(src, body_r * 0.62, lens_col);
    }

    // Live FX badge in top-right corner when preview evaluates real-time FX
    if is_fx_live {
        let badge_w = 40.0_f32;
        let badge_h = 12.0_f32;
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.right() - badge_w - 4.0, rect.top() + 3.0),
            Vec2::new(badge_w, badge_h),
        );
        painter.rect(
            badge_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(0x0D, 0x11, 0x17, 215),
            Stroke::new(0.8_f32, accent.gamma_multiply(0.85)),
            StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "LIVE FX",
            FontId::monospace(7.5),
            accent,
        );
    } else if has_fx_fallback {
        let badge_rect = Rect::from_center_size(rect.center(), Vec2::new(56.0, 16.0));
        painter.rect(
            badge_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0x1E, 0x16, 0x2E, 215),
            Stroke::new(0.8_f32, accent.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "SIN FX",
            FontId::monospace(8.5),
            MA_MUTED,
        );
    }
}

