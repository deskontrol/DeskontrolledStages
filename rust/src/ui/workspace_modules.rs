use crate::dmx::DMX_UNIVERSE_SIZE;
use crate::fx_engine::{
    compute_fx_cycle_position, infer_wolfmix_rack, sample_wolfmix_beam_envelope,
    sample_wolfmix_color_rgb, sample_wolfmix_move_point, FxClockOptions,
};
use crate::midi_map::{MidiAction, WorkspaceMidiLearn};
use crate::types::{
    infer_scene_kind, infer_scene_scope, now_ms, CueList, FixtureConfig, FixtureValues, FxInstance,
    FxPreset, GdtfFixtureDefinition, Ma3FaderSlot, ScenePreset,
};
use crate::ui::fx_view::FxAction;
use crate::ui::scenes_view::{SceneFilter, SceneViewAction};
use crate::ui::stage_plot::{show_stage_plot, StageDragState, StagePlotAction};
use crate::ui::theme::{
    parse_hex_color, tone_color, MA_AMBER, MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_GREEN,
    MA_KEY, MA_KEY_HOVER, MA_MUTED, MA_PINK, MA_PURPLE, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{ma3_vslider, rotary_knob, tiny_badge};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use std::collections::HashMap;

pub enum WorkspaceAction {
    SelectWorkspace(String),
    CreateWorkspace(String),
    DuplicateWorkspace(String),
    DeleteWorkspace(String),
    UpdateWidgets {
        workspace_id: String,
        widgets: Vec<crate::types::WorkspaceWidget>,
    },
    SetMasterDimmer(u8),
    ToggleBlackout,
    FullOnAll,
    SetFadeMs(u32),
    SetMixMode(String),
    SetFixtureDim {
        fixture_id: String,
        dim: u8,
    },
    ApplySwatchAll {
        r: u8,
        g: u8,
        b: u8,
        uv: u8,
    },
    UpdateFixture(FixtureConfig),
    DeleteFixture(String),
    Scene(SceneViewAction),
    Fx(FxAction),
    Stage(StagePlotAction),
    CueTransport {
        cue_list_id: String,
        action: String,
        index: Option<usize>,
    },
    SelectCueList(String),
    SelectFixtures(Vec<String>),
    PatchFixtureValues {
        fixture_ids: Vec<String>,
        dim: Option<u8>,
        rgb: Option<(u8, u8, u8, u8)>,
        shutter: Option<u8>,
        raw_updates: Vec<(u16, u8)>,
    },
    SetFixtureDimMap(Vec<(String, u8)>),
    SetFixtureColorMap(Vec<(String, u8, u8, u8, u8)>),
    ApplyAimBatch {
        fixture_ids: Vec<String>,
        aim_x: f32,
        aim_y: f32,
        fan: f32,
    },
    RunMacro(String),
    ExecuteCli(String),
    SetRackRate {
        rack: String,
        rate: f32,
    },
    ToggleFreeze,
    TriggerBump {
        id: String,
        label: String,
        dim: Option<u8>,
        rgb: Option<(u8, u8, u8, u8)>,
        shutter: Option<u8>,
    },
    ReleaseBump,
    StopAllFx,
    CueActiveTransport(String),
    ToggleMidiLearn,
    CancelMidiLearn,
    ArmMidiLearn {
        action: MidiAction,
        label: String,
    },
    UnbindMidiAction(MidiAction),
    OpenMidiTab,
}

pub struct WorkspaceCtx<'a> {
    pub workspaces: &'a [crate::types::WorkspaceLayout],
    pub active_workspace_id: &'a mut String,
    pub fixtures: &'a [FixtureConfig],
    pub library: &'a [GdtfFixtureDefinition],
    pub scenes: &'a [ScenePreset],
    pub fx_presets: &'a [FxPreset],
    pub fx_instances: &'a [FxInstance],
    pub cue_lists: &'a [CueList],
    pub active_cuelist_id: &'a mut String,
    pub ma3_faders: &'a [Ma3FaderSlot],
    pub blended_values: &'a HashMap<String, FixtureValues>,
    pub dmx_buffer: &'a [u8; DMX_UNIVERSE_SIZE],
    pub scene_faders: &'a HashMap<String, (u8, bool, i64)>,
    pub active_scene_id: Option<&'a str>,
    pub selected_fixture_id: &'a mut Option<String>,
    pub selected_fixture_ids: &'a mut Vec<String>,
    pub ma3_tools: &'a mut crate::ui::ma3_tools::Ma3ToolsState,
    pub fx_rack_tab: &'a mut String,
    pub stage_edit_mode: bool,
    pub stage_drag: &'a mut StageDragState,
    pub master_dimmer: u8,
    pub blackout: bool,
    pub fade_ms: u32,
    pub mix_mode: &'a str,
    pub global_bpm: f64,
    pub bpm_epoch_ms: i64,
    pub audio_beats: u64,
    pub audio_last: i64,
    pub default_palette: &'a [String],
    pub midi_learn: WorkspaceMidiLearn,
}

/// Paints subtle cyan highlight (or thick pulsing yellow armed border) and bound MIDI badge
/// over any Workspace or Fader Wing control while MIDI Learn is active.
pub fn paint_midi_learn_overlay(
    p: &egui::Painter,
    rect: Rect,
    ml: &WorkspaceMidiLearn,
    action: &MidiAction,
) {
    if !ml.active {
        return;
    }
    let armed = ml.is_armed(action);
    let badge = ml.badge_for(action);
    let (stroke_col, stroke_w, fill_alpha) = if armed {
        (MA_YELLOW, 2.0_f32, 46u8)
    } else if badge.is_some() {
        (Color32::from_rgb(0x22, 0xD3, 0xEE), 1.3_f32, 20u8)
    } else {
        (Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 155), 1.0_f32, 12u8)
    };
    p.rect_filled(
        rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), fill_alpha),
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(stroke_w, stroke_col),
        StrokeKind::Inside,
    );
    if let Some(code) = badge {
        let bw = (code.len() as f32 * 5.8 + 6.0).max(20.0).min(rect.width() - 2.0);
        let bh = 11.5_f32.min(rect.height() - 2.0);
        if bw >= 16.0 && bh >= 9.0 {
            let br = Rect::from_min_size(
                Pos2::new(rect.right() - bw - 1.5, rect.top() + 1.5),
                Vec2::new(bw, bh),
            );
            p.rect(
                br,
                CornerRadius::same(3),
                Color32::from_rgb(0x0B, 0x12, 0x1D),
                Stroke::new(1.0_f32, if armed { MA_YELLOW } else { MA_CYAN }),
                StrokeKind::Inside,
            );
            p.text(
                br.center(),
                Align2::CENTER_CENTER,
                code,
                FontId::monospace(7.5),
                if armed { MA_YELLOW } else { MA_CYAN },
            );
        }
    } else if armed && rect.width() >= 26.0 && rect.height() >= 14.0 {
        let br = Rect::from_min_size(
            Pos2::new(rect.right() - 28.0, rect.top() + 1.5),
            Vec2::new(26.5, 11.5),
        );
        p.rect(
            br,
            CornerRadius::same(3),
            Color32::from_rgb(0x2B, 0x22, 0x0B),
            Stroke::new(1.0_f32, MA_YELLOW),
            StrokeKind::Inside,
        );
        p.text(
            br.center(),
            Align2::CENTER_CENTER,
            "LRN",
            FontId::monospace(7.5),
            MA_YELLOW,
        );
    }
}

const SWATCHES: [(&str, Color32, u8); 8] = [
    ("Neutro", Color32::from_rgb(255, 246, 234), 0),
    ("Cálido", Color32::from_rgb(255, 196, 120), 0),
    ("Ámbar", Color32::from_rgb(255, 152, 36), 0),
    ("Hielo", Color32::from_rgb(105, 185, 255), 20),
    ("Azul", Color32::from_rgb(28, 112, 255), 55),
    ("UV", Color32::from_rgb(95, 42, 255), 180),
    ("Magenta", Color32::from_rgb(236, 72, 153), 40),
    ("Rojo", Color32::from_rgb(255, 38, 52), 0),
];

const QUICK_COLOR_CHIPS: [&str; 12] = [
    "#FF3B30", "#FF7A00", "#FFCC00", "#34C759", "#00E5FF", "#2A8BFF",
    "#7C4DFF", "#EC4899", "#FFFFFF", "#FFD08A", "#9D5CFF", "#64748B",
];

fn scene_preview_color_and_level(scene: &ScenePreset) -> (Color32, f32) {
    let mut sum_r = 0.0_f32;
    let mut sum_g = 0.0_f32;
    let mut sum_b = 0.0_f32;
    let mut max_dim = 0.0_f32;
    let mut weight = 0.0_f32;
    for v in scene.values.values() {
        let d = v.dim as f32 / 255.0;
        if d > max_dim {
            max_dim = d;
        }
        if d > 0.02 {
            sum_r += v.r as f32 * d;
            sum_g += v.g as f32 * d;
            sum_b += v.b as f32 * d;
            weight += d;
        }
    }
    if weight > 0.05 {
        (
            Color32::from_rgb(
                (sum_r / weight).clamp(0.0, 255.0) as u8,
                (sum_g / weight).clamp(0.0, 255.0) as u8,
                (sum_b / weight).clamp(0.0, 255.0) as u8,
            ),
            max_dim.clamp(0.0, 1.0),
        )
    } else {
        (tone_color(&scene.tone), if infer_scene_kind(scene) == "fx-only" { 0.72 } else { 0.25 })
    }
}

fn scene_matches_filter(scene: &ScenePreset, filter: SceneFilter) -> bool {
    let kind = infer_scene_kind(scene);
    let scope = infer_scene_scope(scene);
    match filter {
        SceneFilter::All => true,
        SceneFilter::Full => kind == "full",
        SceneFilter::Intensity => scope.intensity,
        SceneFilter::Color => scope.color,
        SceneFilter::Position => scope.position,
        SceneFilter::Optics => scope.optics,
        SceneFilter::FxOnly => kind == "fx-only" || scope.fx,
    }
}

/// Draws a sleek compact rainbow/envelope/XY visualizer bar matching the Wolfmix module.
fn draw_fx_preview_bar(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    rack: &str,
    active_fx: Option<&FxInstance>,
    clock: FxClockOptions,
    now: i64,
    default_palette: &[String],
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(80.0), height.max(26.0)), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        CornerRadius::same(5),
        MA_VOID,
        Stroke::new(1.0_f32, MA_BORDER),
        StrokeKind::Inside,
    );

    let inner = rect.shrink(2.0);
    let samples = 48usize;
    match rack {
        "color" => {
            let sw = inner.width() / samples as f32;
            for i in 0..samples {
                let u = i as f32 / (samples - 1) as f32;
                let col = if let Some(inst) = active_fx {
                    let algo = inst.algorithm.as_deref().unwrap_or("rainbow");
                    let pal = inst.palette.as_deref().unwrap_or(default_palette);
                    let base_cycle = compute_fx_cycle_position(inst, now, clock);
                    let spread01 = (inst.phase.unwrap_or(inst.phase_spread) / 360.0).clamp(0.0, 2.0);
                    let [r, g, b] = sample_wolfmix_color_rgb(
                        algo,
                        pal,
                        base_cycle + u as f64 * spread01.max(0.25),
                        inst.fade.unwrap_or(50.0),
                        inst.flick.unwrap_or(0.0),
                        i,
                        samples,
                        spread01,
                        base_cycle,
                        1.0,
                        [255, 255, 255],
                    );
                    Color32::from_rgb(r, g, b)
                } else {
                    hsv_rgb_quick(u * 360.0, 0.92, 0.95)
                };
                let sr = Rect::from_min_size(
                    Pos2::new(inner.left() + i as f32 * sw, inner.top()),
                    Vec2::new(sw + 0.6, inner.height()),
                );
                p.rect_filled(sr, CornerRadius::ZERO, col);
            }
        }
        "move" => {
            // Subtle center crosshairs
            p.line_segment(
                [Pos2::new(inner.left(), inner.center().y), Pos2::new(inner.right(), inner.center().y)],
                Stroke::new(1.0_f32, Color32::from_rgb(0x23, 0x2C, 0x3A)),
            );
            p.line_segment(
                [Pos2::new(inner.center().x, inner.top()), Pos2::new(inner.center().x, inner.bottom())],
                Stroke::new(1.0_f32, Color32::from_rgb(0x23, 0x2C, 0x3A)),
            );
            let mut pts = Vec::with_capacity(samples + 1);
            for i in 0..=samples {
                let phase = i as f64 / samples as f64;
                let (px, py) = if let Some(inst) = active_fx {
                    let algo = inst.algorithm.as_deref().unwrap_or("circle");
                    let (mx, my) = sample_wolfmix_move_point(algo, phase, inst.fade.unwrap_or(50.0), 1.0);
                    (0.5 + mx * 0.42, 0.5 + my * 0.38)
                } else {
                    let a = phase * std::f64::consts::TAU;
                    (0.5 + a.cos() * 0.36, 0.5 + (a * 2.0).sin() * 0.34)
                };
                pts.push(Pos2::new(
                    inner.left() + (px as f32).clamp(0.05, 0.95) * inner.width(),
                    inner.top() + (py as f32).clamp(0.08, 0.92) * inner.height(),
                ));
            }
            p.add(Shape::line(
                pts.clone(),
                Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 50)),
            ));
            p.add(Shape::line(pts, Stroke::new(1.8_f32, MA_CYAN)));
        }
        _ => {
            let accent = if rack == "optics" { MA_YELLOW } else { MA_GREEN };
            let mut pts = Vec::with_capacity(samples + 1);
            for i in 0..=samples {
                let u = i as f64 / samples as f64;
                let env = if let Some(inst) = active_fx {
                    let algo = inst.algorithm.as_deref().unwrap_or("wave");
                    sample_wolfmix_beam_envelope(
                        algo,
                        u,
                        inst.fade.unwrap_or(50.0),
                        inst.flick.unwrap_or(0.0),
                        &inst.waveform,
                        1.0,
                        inst.steps.as_deref(),
                    ) as f32
                } else {
                    0.5 + 0.42 * (u as f32 * std::f32::consts::TAU * 2.0).sin()
                };
                pts.push(Pos2::new(
                    inner.left() + u as f32 * inner.width(),
                    inner.bottom() - env.clamp(0.04, 0.96) * inner.height(),
                ));
            }
            p.add(Shape::line(
                pts.clone(),
                Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 45)),
            ));
            p.add(Shape::line(pts, Stroke::new(1.8_f32, accent)));
        }
    }
    p.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, MA_BORDER), StrokeKind::Inside);
}

fn hsv_rgb_quick(h: f32, s: f32, v: f32) -> Color32 {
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
    Color32::from_rgb(
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_compact_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    widget_type: &str,
    avail_w: f32,
    avail_h: f32,
    param_scene_filter: &mut SceneFilter,
    ctx: &mut WorkspaceCtx<'_>,
) -> Option<WorkspaceAction> {
    let mut action: Option<WorkspaceAction> = None;

    match widget_type {
        "master" => render_master_module(ui, avail_w, avail_h, ctx, &mut action),
        "wolfmix-fx" => render_wolfmix_fx_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "cue-editor" => render_cue_table_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "cuelists" => render_cuelists_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "scenes" => render_scenes_tiles_module(ui, widget_id, avail_w, avail_h, None, ctx, &mut action),
        "param-scenes" => {
            render_scenes_tiles_module(ui, widget_id, avail_w, avail_h, Some(param_scene_filter), ctx, &mut action)
        }
        "fx-scenes" => render_fx_scenes_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "executors" => render_executors_matrix_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "stage" => {
            if let Some(act) = show_stage_plot(
                ui,
                ctx.fixtures,
                ctx.blended_values,
                ctx.library,
                ctx.master_dimmer,
                ctx.blackout,
                ctx.selected_fixture_id.as_deref(),
                ctx.stage_edit_mode,
                ctx.stage_drag,
                avail_h.max(96.0),
            ) {
                action = Some(WorkspaceAction::Stage(act));
            }
        }
        "dimmers" => {
            let fader_h = (avail_h - 40.0).clamp(52.0, 210.0);
            egui::ScrollArea::horizontal()
                .id_salt(format!("ws_dim_{widget_id}"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for f in ctx.fixtures {
                            let cur_dim = ctx.blended_values.get(&f.id).map(|v| v.dim).unwrap_or(0);
                            let mut dv = cur_dim as f32;
                            let dv_txt = format!("{}%", (dv / 255.0 * 100.0).round() as u8);
                            if ma3_vslider(
                                ui,
                                &mut dv,
                                0.0..=255.0,
                                fader_h,
                                42.0,
                                MA_YELLOW,
                                &f.short_name,
                                &dv_txt,
                                0.0,
                            )
                            .changed()
                            {
                                action = Some(WorkspaceAction::SetFixtureDim {
                                    fixture_id: f.id.clone(),
                                    dim: dv.round() as u8,
                                });
                            }
                        }
                    });
                });
        }
        "swatches" => {
            let cols = (avail_w / 52.0).floor().max(2.0) as usize;
            let cell_w = ((avail_w - (cols as f32 - 1.0) * 4.0) / cols as f32).max(26.0);
            let rows = (SWATCHES.len() + cols - 1) / cols;
            let cell_h = ((avail_h - (rows as f32 - 1.0) * 4.0) / rows as f32).clamp(22.0, 44.0);
            egui::Grid::new(format!("ws_swatches_{widget_id}"))
                .spacing([4.0, 4.0])
                .show(ui, |ui| {
                    for (i, (label, color, uv)) in SWATCHES.iter().enumerate() {
                        let fg = if color.r() as u16 + color.g() as u16 + color.b() as u16 > 420 {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        };
                        let btn = egui::Button::new(egui::RichText::new(*label).size(9.5).strong().color(fg))
                            .fill(*color)
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)))
                            .min_size(Vec2::new(cell_w, cell_h));
                        let resp = ui.add(btn);
                        let m_act = MidiAction::ColorSwatch { index: i };
                        paint_midi_learn_overlay(ui.painter(), resp.rect, &ctx.midi_learn, &m_act);
                        if resp.clicked() {
                            if ctx.midi_learn.active {
                                action = Some(WorkspaceAction::ArmMidiLearn {
                                    action: m_act,
                                    label: format!("Color {label}"),
                                });
                            } else {
                                action = Some(WorkspaceAction::ApplySwatchAll {
                                    r: color.r(),
                                    g: color.g(),
                                    b: color.b(),
                                    uv: *uv,
                                });
                            }
                        }
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        }
        "fx" => render_fx_layers_module(ui, widget_id, avail_h, ctx, &mut action),
        "mix-control" => render_mix_control_module(ui, ctx, &mut action),
        "patch" => render_patch_module(ui, widget_id, avail_h, ctx, &mut action),
        "dmx" => render_dmx_heatmap_module(ui, avail_w, avail_h, ctx),
        // ── Extended grandMA3 modules ──
        "groups" => crate::ui::ma3_extra_modules::render_groups_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "fixture-sheet" => crate::ui::ma3_extra_modules::render_fixture_sheet_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "xkeys" => crate::ui::ma3_extra_modules::render_xkeys_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "position-xy" => crate::ui::ma3_extra_modules::render_position_xy_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "smart-view" => crate::ui::ma3_extra_modules::render_smart_view_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "matricks" => crate::ui::ma3_extra_modules::render_matricks_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "encoders" => crate::ui::ma3_extra_modules::render_encoders_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "macros" => crate::ui::ma3_extra_modules::render_macros_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "speed-masters" => crate::ui::ma3_extra_modules::render_speed_masters_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "clock" => crate::ui::ma3_extra_modules::render_clock_module(ui, widget_id, avail_w, avail_h, ctx),
        "cmdline" => crate::ui::ma3_extra_modules::render_cmdline_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "phaser" => crate::ui::ma3_extra_modules::render_phaser_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "layout-view" => crate::ui::ma3_extra_modules::render_layout_view_module(ui, widget_id, avail_w, avail_h, ctx, &mut action),
        "timecode" => crate::ui::ma3_extra_modules::render_timecode_module(ui, widget_id, avail_w, avail_h, ctx),
        _ => {
            ui.label(egui::RichText::new(format!("Módulo: {widget_type}")).size(11.0).color(MA_MUTED));
        }
    }

    action
}

fn render_master_module(
    ui: &mut egui::Ui,
    avail_w: f32,
    avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let bo_w = (avail_w * 0.36).clamp(64.0, 126.0);
    let bo_h = (avail_h - 6.0).clamp(58.0, 170.0);
    let fader_h = (avail_h - 44.0).clamp(48.0, 152.0);
    let right_w = (avail_w - bo_w - 68.0).clamp(62.0, 128.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Tactile Blackout pad (left)
        let (bo_rect, bo_resp) = ui.allocate_exact_size(Vec2::new(bo_w, bo_h), Sense::click());
        let bp = ui.painter();
        let bo_bg = if ctx.blackout {
            Color32::from_rgb(0x99, 0x1B, 0x1B)
        } else if bo_resp.hovered() {
            Color32::from_rgb(0x28, 0x31, 0x40)
        } else {
            Color32::from_rgb(0x1D, 0x24, 0x30)
        };
        let bo_border = if ctx.blackout {
            MA_RED
        } else if bo_resp.hovered() {
            MA_BORDER_STRONG
        } else {
            MA_BORDER
        };
        bp.rect(bo_rect, CornerRadius::same(7), bo_bg, Stroke::new(1.3_f32, bo_border), StrokeKind::Inside);
        let dot_c = Pos2::new(bo_rect.center().x, bo_rect.center().y - 10.0);
        if ctx.blackout {
            bp.circle_filled(dot_c, 13.0, Color32::from_rgba_unmultiplied(MA_RED.r(), MA_RED.g(), MA_RED.b(), 80));
        }
        bp.circle_filled(dot_c, 8.5, if ctx.blackout { MA_RED } else { Color32::from_rgb(0x52, 0x5E, 0x70) });
        bp.text(
            Pos2::new(bo_rect.center().x, bo_rect.center().y + 13.0),
            Align2::CENTER_CENTER,
            if ctx.blackout { "BO ACTIVO" } else { "BLACKOUT" },
            FontId::proportional(9.5),
            if ctx.blackout { Color32::WHITE } else { MA_TEXT },
        );
        let bo_mact = MidiAction::BlackoutToggle;
        paint_midi_learn_overlay(bp, bo_rect, &ctx.midi_learn, &bo_mact);
        let bo_resp = bo_resp.on_hover_text(if ctx.midi_learn.active {
            "Clic para asignar MIDI a Blackout"
        } else {
            "Espacio: alternar Blackout"
        });
        if bo_resp.clicked() {
            if ctx.midi_learn.active {
                *action = Some(WorkspaceAction::ArmMidiLearn {
                    action: bo_mact,
                    label: "Blackout".to_string(),
                });
            } else {
                *action = Some(WorkspaceAction::ToggleBlackout);
            }
        }

        // Vertical Master Dimmer fader (center)
        let mut m = ctx.master_dimmer as f32;
        let m_txt = format!("{}%", ctx.master_dimmer);
        let m_resp = ma3_vslider(
            ui,
            &mut m,
            0.0..=100.0,
            fader_h,
            48.0,
            if ctx.blackout { MA_RED } else { MA_YELLOW },
            "MASTER",
            &m_txt,
            100.0,
        );
        let mst_mact = MidiAction::MasterDimmer;
        paint_midi_learn_overlay(ui.painter(), m_resp.rect, &ctx.midi_learn, &mst_mact);
        if ctx.midi_learn.active {
            if m_resp.clicked() || m_resp.drag_started() {
                *action = Some(WorkspaceAction::ArmMidiLearn {
                    action: mst_mact,
                    label: "Master Dimmer".to_string(),
                });
            }
        } else if m_resp.changed() {
            *action = Some(WorkspaceAction::SetMasterDimmer(m.round() as u8));
        }

        // Right column: FULL + Fade Time stepper
        ui.vertical(|ui| {
            ui.set_width(right_w);
            ui.spacing_mut().item_spacing.y = 5.0;
            let full_btn = egui::Button::new(
                egui::RichText::new("FULL ON").size(9.8).strong().color(MA_YELLOW),
            )
            .fill(Color32::from_rgb(0x2B, 0x25, 0x16))
            .stroke(Stroke::new(1.0_f32, MA_YELLOW))
            .min_size(Vec2::new(right_w, 28.0));
            let full_resp = ui.add(full_btn);
            let full_mact = MidiAction::FullOn;
            paint_midi_learn_overlay(ui.painter(), full_resp.rect, &ctx.midi_learn, &full_mact);
            if full_resp.clicked() {
                if ctx.midi_learn.active {
                    *action = Some(WorkspaceAction::ArmMidiLearn {
                        action: full_mact,
                        label: "Full On".to_string(),
                    });
                } else {
                    *action = Some(WorkspaceAction::FullOnAll);
                }
            }

            let fade_frame = egui::Frame::new()
                .fill(MA_VOID)
                .stroke(Stroke::new(1.0_f32, MA_BORDER))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(6, 5))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("FADE").size(9.0).strong().color(MA_MUTED));
                        ui.label(
                            egui::RichText::new(format!("{:.1}s", ctx.fade_ms as f32 / 1000.0))
                                .size(13.0)
                                .strong()
                                .monospace()
                                .color(MA_CYAN),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let bw = ((right_w - 16.0) * 0.5).max(20.0);
                            if ui.add_sized([bw, 22.0], egui::Button::new("−")).clicked() {
                                if ctx.midi_learn.active {
                                    *action = Some(WorkspaceAction::ArmMidiLearn {
                                        action: MidiAction::FadeTime,
                                        label: "Tiempo Fade".to_string(),
                                    });
                                } else {
                                    *action = Some(WorkspaceAction::SetFadeMs(ctx.fade_ms.saturating_sub(250)));
                                }
                            }
                            if ui.add_sized([bw, 22.0], egui::Button::new("+")).clicked() {
                                if ctx.midi_learn.active {
                                    *action = Some(WorkspaceAction::ArmMidiLearn {
                                        action: MidiAction::FadeTime,
                                        label: "Tiempo Fade".to_string(),
                                    });
                                } else {
                                    *action = Some(WorkspaceAction::SetFadeMs((ctx.fade_ms + 250).min(8000)));
                                }
                            }
                        });
                    });
                });
            let fade_mact = MidiAction::FadeTime;
            if ctx.midi_learn.active {
                let fade_rect = fade_frame.response.rect;
                paint_midi_learn_overlay(ui.painter(), fade_rect, &ctx.midi_learn, &fade_mact);
                let fade_resp = ui.interact(
                    fade_rect,
                    ui.id().with("ws_fade_midi_learn"),
                    Sense::click(),
                );
                if fade_resp.clicked() {
                    *action = Some(WorkspaceAction::ArmMidiLearn {
                        action: fade_mact,
                        label: "Tiempo Fade".to_string(),
                    });
                }
            }
        });
    });
}

fn render_wolfmix_fx_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let now = now_ms();
    let clock = FxClockOptions {
        global_bpm: ctx.global_bpm,
        bpm_epoch_ms: ctx.bpm_epoch_ms,
        audio_beat_count: ctx.audio_beats,
        audio_last_beat_at: ctx.audio_last,
    };

    // Row 1: Compact Rack Tabs + Active count + Stop button
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (id, lbl, col) in [
            ("color", "Color", MA_PINK),
            ("move", "Move", MA_CYAN),
            ("beam", "Beam", MA_GREEN),
            ("optics", "Ópt", MA_YELLOW),
        ] {
            let sel = ctx.fx_rack_tab.as_str() == id;
            let btn = egui::Button::new(
                egui::RichText::new(lbl)
                    .size(9.5)
                    .strong()
                    .color(if sel { Color32::BLACK } else { col }),
            )
            .fill(if sel { col } else { MA_KEY })
            .stroke(Stroke::new(1.0_f32, if sel { col } else { MA_BORDER }))
            .min_size(Vec2::new(40.0, 20.0));
            if ui.add(btn).clicked() {
                *ctx.fx_rack_tab = id.to_string();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let active_n = ctx.fx_instances.iter().filter(|i| i.enabled).count();
            if active_n > 0 {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("STOP").size(9.0).strong().color(Color32::WHITE))
                            .fill(MA_RED)
                            .min_size(Vec2::new(36.0, 20.0)),
                    )
                    .clicked()
                {
                    *action = Some(WorkspaceAction::Fx(FxAction::StopAll));
                }
            }
            ui.label(
                egui::RichText::new(format!("{active_n} FX"))
                    .size(9.5)
                    .monospace()
                    .color(if active_n > 0 { MA_GREEN } else { MA_DIM }),
            );
        });
    });

    ui.add_space(4.0);

    // Find active instance matching selected rack tab (if any)
    let rack = ctx.fx_rack_tab.clone();
    let active_idx = ctx
        .fx_instances
        .iter()
        .position(|i| infer_wolfmix_rack(i) == rack.as_str() && i.enabled)
        .or_else(|| ctx.fx_instances.iter().position(|i| i.enabled));
    let active_inst = active_idx.map(|i| &ctx.fx_instances[i]);

    // Row 2: Live Spectrum / Envelope / XY Visualizer bar
    let bar_h = (avail_h * 0.28).clamp(28.0, 56.0);
    draw_fx_preview_bar(ui, avail_w - 2.0, bar_h, &rack, active_inst, clock, now, ctx.default_palette);

    ui.add_space(4.0);

    // Row 3: Left (palette/algorithm chips) + Right (Speed / Size rotary knobs)
    let show_two_knobs = avail_w >= 340.0;
    let knobs_w = if show_two_knobs { 114.0 } else { 60.0 };
    let left_w = (avail_w - knobs_w - 8.0).max(90.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        ui.vertical(|ui| {
            ui.set_width(left_w);
            ui.spacing_mut().item_spacing.y = 4.0;

            if rack == "color" {
                // Tight clickable color squares matching reference
                let sw_cols = (left_w / 24.0).floor().clamp(4.0, 8.0) as usize;
                let sw_size = ((left_w - (sw_cols as f32 - 1.0) * 3.0) / sw_cols as f32).clamp(16.0, 26.0);
                egui::Grid::new(format!("ws_wfx_pal_{widget_id}"))
                    .spacing([3.0, 3.0])
                    .show(ui, |ui| {
                        for (i, hex) in QUICK_COLOR_CHIPS.iter().enumerate() {
                            let col = parse_hex_color(hex, MA_YELLOW);
                            let (cr, resp) = ui.allocate_exact_size(Vec2::splat(sw_size), Sense::click());
                            ui.painter().rect(
                                cr,
                                CornerRadius::same(4),
                                col,
                                Stroke::new(1.0_f32, if resp.hovered() { Color32::WHITE } else { Color32::from_rgba_unmultiplied(0, 0, 0, 120) }),
                                StrokeKind::Inside,
                            );
                            if resp.on_hover_text(*hex).clicked() {
                                if let Some(inst) = active_inst {
                                    let mut updated = inst.clone();
                                    let mut pal = updated.palette.clone().unwrap_or_else(|| ctx.default_palette.to_vec());
                                    if !pal.iter().any(|h| h.eq_ignore_ascii_case(hex)) {
                                        pal.insert(0, (*hex).to_string());
                                        pal.truncate(16);
                                    } else {
                                        pal.retain(|h| !h.eq_ignore_ascii_case(hex));
                                        if pal.is_empty() {
                                            pal.push((*hex).to_string());
                                        }
                                    }
                                    updated.palette = Some(pal);
                                    *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(updated)));
                                } else {
                                    *action = Some(WorkspaceAction::ApplySwatchAll {
                                        r: col.r(),
                                        g: col.g(),
                                        b: col.b(),
                                        uv: 0,
                                    });
                                }
                            }
                            if (i + 1) % sw_cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            }

            // Quick rack preset chips to launch/toggle algorithms with 1 click
            let rack_presets: Vec<&FxPreset> = ctx
                .fx_presets
                .iter()
                .filter(|p| {
                    let r = p.rack.as_deref().unwrap_or_else(|| {
                        if p.category == "color" || p.fx_type.starts_with("color-") {
                            "color"
                        } else if p.category == "movimiento" || p.fx_type.starts_with("move-") {
                            "move"
                        } else if p.category == "otros" || p.fx_type.starts_with("other-") {
                            "optics"
                        } else {
                            "beam"
                        }
                    });
                    r == rack.as_str()
                })
                .take(6)
                .collect();

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                for p in rack_presets {
                    let is_on = ctx
                        .fx_instances
                        .iter()
                        .any(|i| i.enabled && i.preset_id.as_deref() == Some(p.id.as_str()));
                    let short: String = p.name.chars().take(10).collect();
                    let btn = egui::Button::new(
                        egui::RichText::new(short)
                            .size(9.0)
                            .color(if is_on { Color32::BLACK } else { MA_TEXT }),
                    )
                    .fill(if is_on { MA_CYAN } else { MA_KEY })
                    .stroke(Stroke::new(1.0_f32, if is_on { MA_CYAN } else { MA_BORDER }));
                    if ui.add(btn).on_hover_text(&p.name).clicked() {
                        if let Some(existing) = ctx
                            .fx_instances
                            .iter()
                            .find(|i| i.preset_id.as_deref() == Some(p.id.as_str()))
                        {
                            *action = Some(WorkspaceAction::Fx(FxAction::DeleteInstance(existing.id.clone())));
                        } else {
                            let algo = p.algorithm.clone().unwrap_or_else(|| "wave".to_string());
                            *action = Some(WorkspaceAction::Fx(FxAction::AddFromPresetWithAlgo {
                                preset_id: p.id.clone(),
                                algo,
                            }));
                        }
                    }
                }
            });
        });

        // Right rotary knobs
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if let Some(inst) = active_inst {
                let mut spd = inst.speed_pct.unwrap_or(50.0) as f32;
                let spd_txt = format!("{spd:.0}%");
                if rotary_knob(ui, &mut spd, 5.0..=200.0, 46.0, MA_CYAN, "Speed", &spd_txt, 100.0).changed() {
                    let mut upd = inst.clone();
                    upd.speed_pct = Some(spd as f64);
                    upd.speed = (spd as f64 / 100.0 * 0.6).clamp(0.05, 4.0);
                    *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
                }
                if show_two_knobs {
                    let mut sz = inst.size as f32;
                    let sz_txt = format!("{sz:.0}%");
                    if rotary_knob(ui, &mut sz, 0.0..=100.0, 46.0, MA_YELLOW, "Size", &sz_txt, 70.0).changed() {
                        let mut upd = inst.clone();
                        upd.size = sz as f64;
                        *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
                    }
                }
            } else {
                let mut bpm = ctx.global_bpm as f32;
                let bpm_txt = format!("{bpm:.0}");
                if rotary_knob(ui, &mut bpm, 40.0..=240.0, 46.0, MA_CYAN, "BPM", &bpm_txt, 120.0).changed() {
                    *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm(bpm.round() as f64)));
                }
                if show_two_knobs {
                    let mut _dummy = 0.0_f32;
                    let _ = rotary_knob(ui, &mut _dummy, 0.0..=100.0, 46.0, MA_DIM, "Algo", "OFF", 0.0);
                }
            }
        });
    });
}

fn render_cue_table_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let Some(cl) = ctx
        .cue_lists
        .iter()
        .find(|c| c.id.as_str() == ctx.active_cuelist_id.as_str())
        .or_else(|| ctx.cue_lists.first())
    else {
        ui.label(egui::RichText::new("Sin CueLists configuradas.").size(11.0).color(MA_DIM));
        return;
    };

    let side_w = 72.0_f32;
    let table_w = (avail_w - side_w - 8.0).max(120.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // Left: dense Cue Table matching reference
        ui.allocate_ui_with_layout(
            Vec2::new(table_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_width(table_w);
                ui.set_max_height(avail_h);
                egui::Frame::new()
                    .fill(MA_VOID)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(5, 3))
                    .show(ui, |ui| {
                        ui.set_width(table_w - 10.0);
                        // Header line
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("#").size(9.5).strong().color(MA_MUTED));
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Cue").size(9.5).strong().color(MA_MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new("Fade").size(9.5).strong().color(MA_MUTED));
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new("Trig").size(9.5).strong().color(MA_MUTED));
                            });
                        });
                        ui.separator();

                        let list_h = (ui.available_height() - 6.0).clamp(24.0, (avail_h - 32.0).max(24.0));
                        egui::ScrollArea::vertical()
                            .id_salt(format!("ws_cuetable_{widget_id}"))
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (idx, cue) in cl.cues.iter().enumerate() {
                                    let is_cur = cl.active_cue_index == idx as i32 && cl.status != "stopped";
                                    let bg = if is_cur {
                                        Color32::from_rgb(0x16, 0x35, 0x3D)
                                    } else if idx % 2 == 1 {
                                        Color32::from_rgb(0x12, 0x18, 0x22)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let (rr, resp) = ui.allocate_exact_size(
                                        Vec2::new(table_w - 14.0, 21.0),
                                        Sense::click(),
                                    );
                                    let rp = ui.painter();
                                    let fill = if resp.hovered() && !is_cur {
                                        MA_KEY_HOVER
                                    } else {
                                        bg
                                    };
                                    rp.rect_filled(rr, CornerRadius::same(3), fill);
                                    if is_cur {
                                        rp.rect_stroke(
                                            rr,
                                            CornerRadius::same(3),
                                            Stroke::new(1.0_f32, MA_CYAN),
                                            StrokeKind::Inside,
                                        );
                                    }
                                    rp.text(
                                        Pos2::new(rr.left() + 6.0, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        format!("{:.0}", cue.number),
                                        FontId::monospace(10.0),
                                        if is_cur { MA_CYAN } else { MA_MUTED },
                                    );
                                    let cname: String = cue.name.chars().take(24).collect();
                                    rp.text(
                                        Pos2::new(rr.left() + 28.0, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        cname,
                                        FontId::proportional(10.5),
                                        if is_cur { Color32::WHITE } else { MA_TEXT },
                                    );
                                    rp.text(
                                        Pos2::new(rr.right() - 42.0, rr.center().y),
                                        Align2::RIGHT_CENTER,
                                        match cue.trigger.as_str() {
                                            "follow" => "FOL",
                                            _ => "MAN",
                                        },
                                        FontId::monospace(9.0),
                                        MA_DIM,
                                    );
                                    rp.text(
                                        Pos2::new(rr.right() - 5.0, rr.center().y),
                                        Align2::RIGHT_CENTER,
                                        format!("{:.1}s", cue.fade_ms as f32 / 1000.0),
                                        FontId::monospace(9.5),
                                        if is_cur { MA_YELLOW } else { MA_RED },
                                    );
                                    if resp.clicked() {
                                        *action = Some(WorkspaceAction::CueTransport {
                                            cue_list_id: cl.id.clone(),
                                            action: "jump".to_string(),
                                            index: Some(idx),
                                        });
                                    }
                                }
                            });
                    });
            },
        );

        // Right: tall tactile GO & BACK buttons + mini Pause / Off
        ui.vertical(|ui| {
            ui.set_width(side_w);
            ui.spacing_mut().item_spacing.y = 5.0;
            let usable_btn_h = (avail_h - 30.0).max(48.0);
            let go_h = (usable_btn_h * 0.54).clamp(26.0, 96.0);
            let back_h = (usable_btn_h - go_h).clamp(22.0, 80.0);

            let go_btn = egui::Button::new(
                egui::RichText::new("▶\nGO")
                    .size(12.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(Color32::from_rgb(0x13, 0x57, 0x53))
            .stroke(Stroke::new(1.3_f32, Color32::from_rgb(0x2D, 0xD4, 0xBF)))
            .min_size(Vec2::new(side_w, go_h));
            let go_resp = ui.add(go_btn);
            let go_mact = MidiAction::CueGo;
            paint_midi_learn_overlay(ui.painter(), go_resp.rect, &ctx.midi_learn, &go_mact);
            if go_resp.clicked() {
                if ctx.midi_learn.active {
                    *action = Some(WorkspaceAction::ArmMidiLearn {
                        action: go_mact,
                        label: "Cue GO".to_string(),
                    });
                } else {
                    *action = Some(WorkspaceAction::CueTransport {
                        cue_list_id: cl.id.clone(),
                        action: "go".to_string(),
                        index: None,
                    });
                }
            }

            let back_btn = egui::Button::new(
                egui::RichText::new("◀◀\nBACK")
                    .size(10.0)
                    .strong()
                    .color(MA_TEXT),
            )
            .fill(MA_KEY)
            .stroke(Stroke::new(1.0_f32, MA_BORDER_STRONG))
            .min_size(Vec2::new(side_w, back_h));
            let back_resp = ui.add(back_btn);
            let back_mact = MidiAction::CueBack;
            paint_midi_learn_overlay(ui.painter(), back_resp.rect, &ctx.midi_learn, &back_mact);
            if back_resp.clicked() {
                if ctx.midi_learn.active {
                    *action = Some(WorkspaceAction::ArmMidiLearn {
                        action: back_mact,
                        label: "Cue BACK".to_string(),
                    });
                } else {
                    *action = Some(WorkspaceAction::CueTransport {
                        cue_list_id: cl.id.clone(),
                        action: "back".to_string(),
                        index: None,
                    });
                }
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let mw = (side_w - 4.0) * 0.5;
                let pause_resp = ui
                    .add_sized([mw, 20.0], egui::Button::new("||"))
                    .on_hover_text("Pausar");
                let pause_mact = MidiAction::CuePause;
                paint_midi_learn_overlay(ui.painter(), pause_resp.rect, &ctx.midi_learn, &pause_mact);
                if pause_resp.clicked() {
                    if ctx.midi_learn.active {
                        *action = Some(WorkspaceAction::ArmMidiLearn {
                            action: pause_mact,
                            label: "Cue PAUSE".to_string(),
                        });
                    } else {
                        *action = Some(WorkspaceAction::CueTransport {
                            cue_list_id: cl.id.clone(),
                            action: "pause".to_string(),
                            index: None,
                        });
                    }
                }
                let off_resp = ui.add_sized(
                    [mw, 20.0],
                    egui::Button::new(egui::RichText::new("OFF").size(8.5).color(Color32::WHITE)).fill(MA_RED),
                );
                let off_mact = MidiAction::CueOff;
                paint_midi_learn_overlay(ui.painter(), off_resp.rect, &ctx.midi_learn, &off_mact);
                if off_resp.clicked() {
                    if ctx.midi_learn.active {
                        *action = Some(WorkspaceAction::ArmMidiLearn {
                            action: off_mact,
                            label: "Cue OFF".to_string(),
                        });
                    } else {
                        *action = Some(WorkspaceAction::CueTransport {
                            cue_list_id: cl.id.clone(),
                            action: "off".to_string(),
                            index: None,
                        });
                    }
                }
            });
        });
    });
}

fn render_cuelists_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    _avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_cls_{widget_id}"))
        .max_height(avail_h)
        .show(ui, |ui| {
            for cl in ctx.cue_lists {
                let is_sel = cl.id.as_str() == ctx.active_cuelist_id.as_str();
                let st_col = match cl.status.as_str() {
                    "playing" => MA_GREEN,
                    "paused" => MA_AMBER,
                    _ => MA_DIM,
                };
                egui::Frame::new()
                    .fill(if is_sel { Color32::from_rgb(0x1E, 0x29, 0x38) } else { MA_VOID })
                    .stroke(Stroke::new(1.0_f32, if is_sel { MA_CYAN } else { MA_BORDER }))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            tiny_badge(ui, &cl.status.to_uppercase(), st_col);
                            if ui.selectable_label(is_sel, egui::RichText::new(&cl.name).strong().size(11.0)).clicked() {
                                *ctx.active_cuelist_id = cl.id.clone();
                                *action = Some(WorkspaceAction::SelectCueList(cl.id.clone()));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(egui::RichText::new("OFF").color(MA_RED)).clicked() {
                                    *action = Some(WorkspaceAction::CueTransport {
                                        cue_list_id: cl.id.clone(),
                                        action: "off".to_string(),
                                        index: None,
                                    });
                                }
                                if ui.small_button("||").clicked() {
                                    *action = Some(WorkspaceAction::CueTransport {
                                        cue_list_id: cl.id.clone(),
                                        action: "pause".to_string(),
                                        index: None,
                                    });
                                }
                                if ui
                                    .add(
                                        egui::Button::new(egui::RichText::new("GO").color(Color32::BLACK).strong().size(10.0))
                                            .fill(MA_GREEN),
                                    )
                                    .clicked()
                                {
                                    *action = Some(WorkspaceAction::CueTransport {
                                        cue_list_id: cl.id.clone(),
                                        action: "go".to_string(),
                                        index: None,
                                    });
                                }
                                if ui.small_button("◀").clicked() {
                                    *action = Some(WorkspaceAction::CueTransport {
                                        cue_list_id: cl.id.clone(),
                                        action: "back".to_string(),
                                        index: None,
                                    });
                                }
                            });
                        });
                    });
                ui.add_space(3.0);
            }
        });
}

fn render_scenes_tiles_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    filter: Option<&mut SceneFilter>,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let active_filter = if let Some(f) = filter {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
            for (val, lbl) in [
                (SceneFilter::All, "Todo"),
                (SceneFilter::Full, "Full"),
                (SceneFilter::Intensity, "Int"),
                (SceneFilter::Color, "Col"),
                (SceneFilter::Position, "Pos"),
                (SceneFilter::Optics, "Ópt"),
                (SceneFilter::FxOnly, "FX"),
            ] {
                if ui.selectable_label(*f == val, egui::RichText::new(lbl).size(9.5)).clicked() {
                    *f = val;
                }
            }
        });
        ui.add_space(3.0);
        *f
    } else {
        SceneFilter::All
    };

    let filtered: Vec<(usize, &ScenePreset)> = ctx
        .scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| scene_matches_filter(s, active_filter))
        .collect();

    if filtered.is_empty() {
        ui.label(egui::RichText::new("Sin escenas en este filtro.").size(10.5).color(MA_DIM));
        return;
    }

    let gap = 5.0_f32;
    let cols = ((avail_w + gap) / 68.0).floor().clamp(2.0, 10.0) as usize;
    let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(48.0, 96.0);
    let tile_h = ((avail_h - 24.0) / 2.2).clamp(42.0, 62.0);

    let scroll_h = ui.available_height().max(24.0);
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_sctiles_{widget_id}"))
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new(format!("ws_sctile_grid_{widget_id}"))
                .spacing([gap, gap])
                .show(ui, |ui| {
                    for (pos, (orig_idx, sc)) in filtered.iter().enumerate() {
                        let active = ctx.active_scene_id == Some(sc.id.as_str());
                        let (lvl, flash, _) = ctx.scene_faders.get(&sc.id).copied().unwrap_or((0, false, 0));
                        let (glow_col, level_norm) = scene_preview_color_and_level(sc);
                        let is_hot = active || flash || lvl > 0;

                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                        let p = ui.painter();
                        let bg = if is_hot {
                            Color32::from_rgb(0x22, 0x2C, 0x3A)
                        } else if resp.hovered() {
                            Color32::from_rgb(0x20, 0x27, 0x33)
                        } else {
                            Color32::from_rgb(0x16, 0x1C, 0x25)
                        };
                        let border = if active || flash {
                            MA_YELLOW
                        } else if resp.hovered() {
                            MA_BORDER_STRONG
                        } else {
                            MA_BORDER
                        };
                        p.rect(
                            rect,
                            CornerRadius::same(5),
                            bg,
                            Stroke::new(if is_hot { 1.4_f32 } else { 1.0_f32 }, border),
                            StrokeKind::Inside,
                        );

                        // Soft glowing preview blob inside tile (matching reference screenshot)
                        let center = Pos2::new(rect.center().x + 4.0, rect.center().y - 3.0);
                        p.circle_filled(
                            center,
                            (tile_h * 0.34).min(18.0),
                            Color32::from_rgba_unmultiplied(glow_col.r(), glow_col.g(), glow_col.b(), if is_hot { 72 } else { 38 }),
                        );
                        p.circle_filled(
                            center,
                            (tile_h * 0.18).min(9.0),
                            Color32::from_rgba_unmultiplied(glow_col.r(), glow_col.g(), glow_col.b(), if is_hot { 205 } else { 135 }),
                        );

                        // Number index top-left
                        p.text(
                            Pos2::new(rect.left() + 5.0, rect.top() + 8.0),
                            Align2::LEFT_CENTER,
                            format!("{}", orig_idx + 1),
                            FontId::monospace(9.5),
                            if is_hot { Color32::WHITE } else { MA_MUTED },
                        );

                        // Mini bottom level bar
                        let bar_bg = Rect::from_min_max(
                            Pos2::new(rect.left() + 5.0, rect.bottom() - 8.0),
                            Pos2::new(rect.right() - 5.0, rect.bottom() - 4.0),
                        );
                        p.rect_filled(bar_bg, CornerRadius::same(2), MA_VOID);
                        let fill_frac = if lvl > 0 { lvl as f32 / 100.0 } else { level_norm };
                        let fill_w = (bar_bg.width() * fill_frac).max(2.0);
                        p.rect_filled(
                            Rect::from_min_size(bar_bg.min, Vec2::new(fill_w, bar_bg.height())),
                            CornerRadius::same(2),
                            if is_hot { glow_col } else { Color32::from_rgb(0x47, 0x55, 0x69) },
                        );

                        let sc_mact = MidiAction::SceneId { scene_id: sc.id.clone() };
                        paint_midi_learn_overlay(p, rect, &ctx.midi_learn, &sc_mact);
                        let resp = resp.on_hover_text(if ctx.midi_learn.active {
                            format!("{}\nClic para asignar MIDI", sc.name)
                        } else {
                            format!("{}\n{}", sc.name, sc.subtitle)
                        });
                        if resp.clicked() {
                            if ctx.midi_learn.active {
                                *action = Some(WorkspaceAction::ArmMidiLearn {
                                    action: sc_mact,
                                    label: format!("Escena: {}", sc.name),
                                });
                            } else {
                                *action = Some(WorkspaceAction::Scene(SceneViewAction::TriggerScene(sc.id.clone())));
                            }
                        } else if resp.secondary_clicked() && !ctx.midi_learn.active {
                            *action = Some(WorkspaceAction::Scene(SceneViewAction::SceneFaderLive {
                                scene_id: sc.id.clone(),
                                level: if lvl > 0 { 0 } else { 100 },
                                flash: false,
                            }));
                        }

                        if (pos + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
}

fn render_fx_scenes_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let fx_scs: Vec<(usize, &ScenePreset)> = ctx
        .scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| infer_scene_kind(s) == "fx-only" || infer_scene_scope(s).fx)
        .collect();

    if fx_scs.is_empty() {
        ui.label(
            egui::RichText::new("Sin escenas de animación.\nGuarda una escena con FX.")
                .size(10.0)
                .color(MA_DIM),
        );
        return;
    }

    let gap = 5.0_f32;
    let cols = ((avail_w + gap) / 68.0).floor().clamp(2.0, 8.0) as usize;
    let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(48.0, 100.0);
    let tile_h = ((avail_h - 6.0) / 2.3).clamp(38.0, 58.0);

    egui::ScrollArea::vertical()
        .id_salt(format!("ws_fxsc_{widget_id}"))
        .max_height(avail_h.max(24.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new(format!("ws_fxsc_grid_{widget_id}"))
                .spacing([gap, gap])
                .show(ui, |ui| {
                    for (pos, (orig_idx, s)) in fx_scs.iter().enumerate() {
                        let active = ctx.active_scene_id == Some(s.id.as_str());
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                        let p = ui.painter();
                        p.rect(
                            rect,
                            CornerRadius::same(5),
                            if active { Color32::from_rgb(0x41, 0x26, 0x6B) } else { Color32::from_rgb(0x1E, 0x18, 0x2A) },
                            Stroke::new(1.2_f32, if active { MA_PURPLE } else { Color32::from_rgb(0x4B, 0x35, 0x6B) }),
                            StrokeKind::Inside,
                        );
                        p.circle_filled(
                            rect.center(),
                            10.0,
                            Color32::from_rgba_unmultiplied(MA_PURPLE.r(), MA_PURPLE.g(), MA_PURPLE.b(), if active { 140 } else { 58 }),
                        );
                        p.text(
                            Pos2::new(rect.left() + 5.0, rect.top() + 8.0),
                            Align2::LEFT_CENTER,
                            format!("{}", orig_idx + 1),
                            FontId::monospace(9.0),
                            if active { Color32::WHITE } else { MA_PURPLE },
                        );
                        let short: String = s.name.chars().take(8).collect();
                        p.text(
                            Pos2::new(rect.center().x, rect.bottom() - 8.0),
                            Align2::CENTER_CENTER,
                            short,
                            FontId::proportional(8.8),
                            if active { Color32::WHITE } else { MA_TEXT },
                        );
                        if resp.on_hover_text(&s.name).clicked() {
                            *action = Some(WorkspaceAction::Scene(SceneViewAction::TriggerScene(s.id.clone())));
                        }
                        if (pos + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
}

/// Dense glowing emerald/amber/cyan square executor pad matrix matching the reference screenshot.
fn render_executors_matrix_module(
    ui: &mut egui::Ui,
    _widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let gap = 4.0_f32;
    let total_targets = ctx.scenes.len() + ctx.fx_presets.len();
    if total_targets == 0 {
        ui.label(egui::RichText::new("Sin ejecutores disponibles.").size(10.5).color(MA_DIM));
        return;
    }

    // Choose compact glowing matrix cells filling the full module rect
    let pad_target = if avail_w > 460.0 { 28.0_f32 } else { 24.0_f32 };
    let cols = ((avail_w + gap) / (pad_target + gap)).floor().clamp(4.0, 24.0) as usize;
    let cell_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(18.0, 48.0);
    let rows_needed = ((total_targets + cols - 1) / cols).max(3);
    let cell_h = ((avail_h - gap * (rows_needed as f32 - 1.0)) / rows_needed as f32).clamp(18.0, 38.0);

    let (grid_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, avail_h), Sense::hover());
    let mut cell_idx = 0usize;

    for row in 0..rows_needed {
        for col in 0..cols {
            let x = grid_rect.left() + col as f32 * (cell_w + gap);
            let y = grid_rect.top() + row as f32 * (cell_h + gap);
            if y + cell_h > grid_rect.bottom() + 2.0 {
                break;
            }
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell_w, cell_h));

            if cell_idx < ctx.scenes.len() {
                let sc = &ctx.scenes[cell_idx];
                let active = ctx.active_scene_id == Some(sc.id.as_str());
                let (lvl, flash, _) = ctx.scene_faders.get(&sc.id).copied().unwrap_or((0, false, 0));
                let is_hot = active || flash || lvl > 0;
                let base_col = if is_hot { MA_YELLOW } else { MA_GREEN };
                let fill = if active || flash {
                    MA_YELLOW
                } else if lvl > 0 {
                    Color32::from_rgb(0x2B, 0xD5, 0x6F)
                } else {
                    Color32::from_rgba_unmultiplied(MA_GREEN.r(), MA_GREEN.g(), MA_GREEN.b(), 68)
                };
                let resp = ui.interact(r, ui.id().with(("ws_exec_sc", &sc.id)), Sense::click());
                let p = ui.painter();
                if is_hot {
                    p.rect_filled(
                        r.expand(1.5),
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 52),
                    );
                }
                p.rect(
                    r,
                    CornerRadius::same(3),
                    if resp.hovered() && !is_hot {
                        Color32::from_rgba_unmultiplied(MA_GREEN.r(), MA_GREEN.g(), MA_GREEN.b(), 140)
                    } else {
                        fill
                    },
                    Stroke::new(
                        1.0_f32,
                        if is_hot || resp.hovered() {
                            base_col
                        } else {
                            Color32::from_rgba_unmultiplied(MA_GREEN.r(), MA_GREEN.g(), MA_GREEN.b(), 110)
                        },
                    ),
                    StrokeKind::Inside,
                );
                if cell_w >= 26.0 {
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", cell_idx + 1),
                        FontId::monospace(9.0),
                        if is_hot { Color32::BLACK } else { Color32::from_rgb(0xD7, 0xFA, 0xE5) },
                    );
                }
                if resp.on_hover_text(format!("Escena {}: {}", cell_idx + 1, sc.name)).clicked() {
                    *action = Some(WorkspaceAction::Scene(SceneViewAction::TriggerScene(sc.id.clone())));
                }
            } else if cell_idx - ctx.scenes.len() < ctx.fx_presets.len() {
                let fx_i = cell_idx - ctx.scenes.len();
                let preset = &ctx.fx_presets[fx_i];
                let existing = ctx
                    .fx_instances
                    .iter()
                    .find(|i| i.preset_id.as_deref() == Some(preset.id.as_str()));
                let is_on = existing.map(|i| i.enabled).unwrap_or(false);
                let resp = ui.interact(r, ui.id().with(("ws_exec_fx", &preset.id)), Sense::click());
                let p = ui.painter();
                let col = if is_on { MA_YELLOW } else { MA_CYAN };
                let fill = if is_on {
                    MA_YELLOW
                } else {
                    Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 44)
                };
                if is_on {
                    p.rect_filled(
                        r.expand(1.5),
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 58),
                    );
                }
                p.rect(
                    r,
                    CornerRadius::same(3),
                    if resp.hovered() && !is_on {
                        Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 125)
                    } else {
                        fill
                    },
                    Stroke::new(1.0_f32, if is_on || resp.hovered() { col } else { MA_BORDER_STRONG }),
                    StrokeKind::Inside,
                );
                if resp.on_hover_text(format!("FX: {}", preset.name)).clicked() {
                    if let Some(inst) = existing {
                        *action = Some(WorkspaceAction::Fx(FxAction::DeleteInstance(inst.id.clone())));
                    } else {
                        *action = Some(WorkspaceAction::Fx(FxAction::AddFromPreset(preset.id.clone())));
                    }
                }
            } else {
                // Dim recessed empty matrix slot keeping the hardware look
                ui.painter().rect(
                    r,
                    CornerRadius::same(3),
                    Color32::from_rgb(0x16, 0x1C, 0x26),
                    Stroke::new(1.0_f32, Color32::from_rgb(0x23, 0x2C, 0x3A)),
                    StrokeKind::Inside,
                );
            }
            cell_idx += 1;
        }
    }
}

fn render_fx_layers_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    _avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        for p in ctx.fx_presets.iter().take(6) {
            let short: String = p.name.chars().take(10).collect();
            if ui.small_button(format!("+ {short}")).on_hover_text(&p.name).clicked() {
                *action = Some(WorkspaceAction::Fx(FxAction::AddFromPreset(p.id.clone())));
            }
        }
    });
    ui.add_space(4.0);
    let list_h = ui.available_height().max(24.0);
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_fxlay_{widget_id}"))
        .max_height(list_h)
        .show(ui, |ui| {
            if ctx.fx_instances.is_empty() {
                ui.label(egui::RichText::new("Sin capas FX activas.").size(10.5).color(MA_DIM));
            }
            for inst in ctx.fx_instances {
                let rack = infer_wolfmix_rack(inst);
                let col = match rack {
                    "color" => MA_PINK,
                    "move" => MA_CYAN,
                    "optics" => MA_YELLOW,
                    _ => MA_GREEN,
                };
                ui.horizontal(|ui| {
                    tiny_badge(ui, &rack.to_uppercase(), col);
                    ui.label(egui::RichText::new(&inst.name).size(10.5).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(egui::RichText::new("X").color(MA_RED)).clicked() {
                            *action = Some(WorkspaceAction::Fx(FxAction::DeleteInstance(inst.id.clone())));
                        }
                    });
                });
            }
        });
}

fn render_mix_control_module(
    ui: &mut egui::Ui,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (m, lbl) in [
            ("htp-dim-ltp-rest", "HTP+LTP"),
            ("ltp-strict", "LTP"),
            ("exclusive", "Excl"),
        ] {
            let active = ctx.mix_mode == m;
            let btn = egui::Button::new(
                egui::RichText::new(lbl)
                    .size(10.0)
                    .strong()
                    .color(if active { Color32::BLACK } else { MA_TEXT }),
            )
            .fill(if active { MA_YELLOW } else { MA_KEY });
            if ui.add(btn).clicked() {
                *action = Some(WorkspaceAction::SetMixMode(m.to_string()));
            }
        }
    });

    ui.add_space(6.0);
    let active_cls = ctx.cue_lists.iter().filter(|c| c.status == "playing").count();
    let active_faders = ctx.ma3_faders.iter().filter(|f| f.active || f.flash).count();
    let active_fx = ctx.fx_instances.iter().filter(|f| f.enabled).count();
    ui.label(
        egui::RichText::new(format!("CL: {active_cls}   ·   Faders: {active_faders}   ·   FX: {active_fx}"))
            .size(10.5)
            .monospace()
            .color(MA_CYAN),
    );

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui.small_button("−").clicked() {
            *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm((ctx.global_bpm - 1.0).max(40.0))));
        }
        ui.label(
            egui::RichText::new(format!("{:.0} BPM", ctx.global_bpm))
                .size(12.0)
                .strong()
                .monospace()
                .color(MA_CYAN),
        );
        if ui.small_button("+").clicked() {
            *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm((ctx.global_bpm + 1.0).min(240.0))));
        }
        if ui
            .add(
                egui::Button::new(egui::RichText::new("TAP").size(10.0).strong().color(Color32::BLACK))
                    .fill(MA_CYAN),
            )
            .clicked()
        {
            *action = Some(WorkspaceAction::Fx(FxAction::TapBpm));
        }
    });
}

fn render_patch_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_patch_{widget_id}"))
        .max_height(avail_h)
        .show(ui, |ui| {
            egui::Grid::new(format!("ws_patch_grid_{widget_id}"))
                .striped(true)
                .num_columns(4)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("#").size(9.5).color(MA_MUTED).strong());
                    ui.label(egui::RichText::new("Foco").size(9.5).color(MA_MUTED).strong());
                    ui.label(egui::RichText::new("DMX").size(9.5).color(MA_MUTED).strong());
                    ui.label("");
                    ui.end_row();
                    for f in ctx.fixtures {
                        let mut edited = f.clone();
                        let mut dirty = false;
                        ui.label(egui::RichText::new(format!("{}", f.number)).size(10.0).monospace());
                        if ui.add(egui::TextEdit::singleline(&mut edited.name).desired_width(120.0)).changed() {
                            dirty = true;
                        }
                        let mut addr = edited.start_address as u32;
                        if ui.add(egui::DragValue::new(&mut addr).range(1..=512)).changed() {
                            edited.start_address = addr as u16;
                            dirty = true;
                        }
                        if ctx.fixtures.len() > 1
                            && ui.small_button(egui::RichText::new("X").color(MA_RED)).clicked()
                        {
                            *action = Some(WorkspaceAction::DeleteFixture(f.id.clone()));
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                        if dirty && action.is_none() {
                            *action = Some(WorkspaceAction::UpdateFixture(edited));
                        }
                    }
                });
        });
}

fn render_dmx_heatmap_module(ui: &mut egui::Ui, avail_w: f32, avail_h: f32, ctx: &WorkspaceCtx<'_>) {
    let cols_n = 32usize;
    let rows_n = 16usize;
    let cell = ((avail_w / cols_n as f32).min(avail_h / rows_n as f32)).clamp(4.0, 18.0);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(cell * cols_n as f32, cell * rows_n as f32), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(rect, CornerRadius::same(4), MA_VOID, Stroke::new(1.0_f32, MA_BORDER), StrokeKind::Inside);
    for r in 0..rows_n {
        for c in 0..cols_n {
            let idx = r * cols_n + c;
            let val = ctx.dmx_buffer[idx];
            let cr = Rect::from_min_size(
                Pos2::new(rect.left() + c as f32 * cell + 0.8, rect.top() + r as f32 * cell + 0.8),
                Vec2::splat((cell - 1.6).max(2.0)),
            );
            let col = if val == 0 {
                Color32::from_rgb(0x1B, 0x23, 0x2F)
            } else if val > 215 {
                MA_YELLOW
            } else if val > 140 {
                MA_GREEN
            } else {
                let t = val as f32 / 140.0;
                Color32::from_rgb(
                    (28.0 + t * 18.0) as u8,
                    (105.0 + t * 105.0) as u8,
                    (165.0 + t * 40.0) as u8,
                )
            };
            painter.rect_filled(cr, CornerRadius::same(2), col);
        }
    }
    if let Some(hp) = resp.hover_pos() {
        let hc = (((hp.x - rect.left()) / cell) as usize).min(cols_n - 1);
        let hr = (((hp.y - rect.top()) / cell) as usize).min(rows_n - 1);
        let ch_idx = hr * cols_n + hc;
        let val = ctx.dmx_buffer[ch_idx];
        resp.on_hover_text(format!("CH {:03} = {}", ch_idx + 1, val));
    }
}
