use crate::fx_engine::{evaluate_fx_instances, FxClockOptions};
use crate::types::{
    infer_scene_kind, infer_scene_scope, now_ms, FixtureConfig, FixtureValues,
    GdtfFixtureDefinition, ScenePreset,
};
use crate::ui::stage_plot::draw_stage_preview_mini;
use crate::ui::theme::{
    card_frame, tone_color, MA_AMBER, MA_CYAN, MA_DIM, MA_MUTED, MA_PURPLE, MA_RED, MA_TEXT,
    MA_YELLOW,
};
use crate::ui::widgets::{flash_button, ma3_vslider, tiny_badge};
use eframe::egui::{self, Color32, Stroke, Vec2};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneFilter {
    All,
    Full,
    Intensity,
    Color,
    Position,
    Optics,
    FxOnly,
}

pub enum SceneViewAction {
    TriggerScene(String),
    OpenEditModal(String),
    DeleteScene(String),
    OpenSaveModal,
    SceneFaderLive { scene_id: String, level: u8, flash: bool },
    ClearAllSceneFaders,
}

/// Compute the fixture values to preview inside a scene card.
/// Static scenes render their saved values directly; scenes with active `fx_snapshot`
/// layers (including FX-only scenes) evaluate the live Wolfmix FX engine in real time.
fn compute_scene_preview_values(
    scene: &ScenePreset,
    fixtures: &[FixtureConfig],
    library: &[GdtfFixtureDefinition],
    now: i64,
    clock_opts: FxClockOptions,
    is_fx_kind: bool,
) -> (HashMap<String, FixtureValues>, bool, bool) {
    let fx_snap = scene.fx_snapshot.as_deref().unwrap_or(&[]);
    let has_active_fx = fx_snap
        .iter()
        .any(|inst| inst.enabled && inst.level.unwrap_or(100.0) > 0.0);
    let any_lit = fixtures
        .iter()
        .any(|f| scene.values.get(&f.id).map(|v| v.dim > 0).unwrap_or(false));

    if has_active_fx {
        let mut base_vals = scene.values.clone();
        // Pure FX scenes typically store no dimmer/color base; seed a clean warm-white base
        // so Beam, Color, Move and Optics effects are clearly visible on the mini stage.
        if !any_lit {
            for f in fixtures {
                let entry = base_vals.entry(f.id.clone()).or_default();
                if entry.dim == 0 {
                    entry.dim = 215;
                }
                if entry.r == 0 && entry.g == 0 && entry.b == 0 && entry.uv == 0 {
                    entry.r = 255;
                    entry.g = 246;
                    entry.b = 234;
                }
            }
        }
        let evaluated =
            evaluate_fx_instances(fx_snap, now, fixtures, &base_vals, library, clock_opts);
        (evaluated, true, false)
    } else {
        (scene.values.clone(), false, is_fx_kind && !any_lit)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_scenes_view(
    ui: &mut egui::Ui,
    scenes: &[ScenePreset],
    fixtures: &[FixtureConfig],
    library: &[GdtfFixtureDefinition],
    clock_opts: FxClockOptions,
    active_scene_id: Option<&str>,
    scene_faders: &HashMap<String, (u8, bool, i64)>,
    filter: &mut SceneFilter,
    compact: bool,
) -> Option<SceneViewAction> {
    let mut action = None;
    let now = now_ms();

    let raised_count = scene_faders
        .values()
        .filter(|&&(lvl, flash, _)| lvl > 0 || flash)
        .count();

    // ── Header Filter Bar matching reference 001_896cbadc.jpeg ──
    ui.horizontal_wrapped(|ui| {
        let all_lbl = format!("Todas ({})", scenes.len());
        let filters = [
            (SceneFilter::All, all_lbl.as_str()),
            (SceneFilter::Full, "Completas"),
            (SceneFilter::Intensity, "Intensidad"),
            (SceneFilter::Color, "Color"),
            (SceneFilter::Position, "Posición"),
            (SceneFilter::Optics, "Óptica"),
            (SceneFilter::FxOnly, "Solo FX"),
        ];
        for (f, label) in filters {
            let sel = *filter == f;
            let btn = egui::Button::new(
                egui::RichText::new(label)
                    .size(11.5)
                    .strong()
                    .color(if sel { MA_YELLOW } else { MA_MUTED }),
            )
            .fill(if sel {
                Color32::from_rgb(0x2A, 0x26, 0x1A)
            } else {
                Color32::from_rgb(0x1B, 0x22, 0x2D)
            })
            .stroke(Stroke::new(
                if sel { 1.2_f32 } else { 1.0_f32 },
                if sel { MA_YELLOW } else { Color32::from_rgb(0x2D, 0x37, 0x48) },
            ));
            if ui.add(btn).clicked() {
                *filter = f;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if raised_count > 0
                && ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(format!("Bajar Faders a 0% ({raised_count})"))
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(0x3E, 0x24, 0x28))
                        .stroke(Stroke::new(1.0_f32, MA_RED)),
                    )
                    .clicked()
            {
                action = Some(SceneViewAction::ClearAllSceneFaders);
            }

            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Guardar Escena Actual (+)")
                            .size(11.5)
                            .strong()
                            .color(MA_TEXT),
                    )
                    .fill(Color32::from_rgb(0x22, 0x2A, 0x38))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x41, 0x4F, 0x65))),
                )
                .clicked()
            {
                action = Some(SceneViewAction::OpenSaveModal);
            }
        });
    });

    ui.add_space(4.0);

    let filtered: Vec<&ScenePreset> = scenes
        .iter()
        .filter(|s| {
            let kind = infer_scene_kind(s);
            let sc = infer_scene_scope(s);
            match filter {
                SceneFilter::All => true,
                SceneFilter::Full => kind == "full",
                SceneFilter::Intensity => sc.intensity && kind != "full",
                SceneFilter::Color => sc.color && kind != "full",
                SceneFilter::Position => sc.position && kind != "full",
                SceneFilter::Optics => sc.optics && kind != "full",
                SceneFilter::FxOnly => kind == "fx-only" || sc.fx,
            }
        })
        .collect();

    if filtered.is_empty() {
        ui.add_space(28.0);
        ui.centered_and_justified(|ui| {
            ui.label(egui::RichText::new("No hay escenas para este filtro.").color(MA_DIM));
        });
        return action;
    }

    let avail_w = (ui.available_width() - 6.0).max(240.0);
    let min_card_w = if compact { 222.0_f32 } else { 256.0_f32 };
    let gap = 10.0_f32;
    let cols = ((avail_w + gap) / (min_card_w + gap)).floor() as usize;
    let cols = cols.clamp(1, 4);
    let card_w = ((avail_w - (cols as f32 - 1.0) * gap) / cols as f32).max(210.0);
    let preview_h = if compact { 58.0_f32 } else { 78.0_f32 };
    let fader_h = if compact { 78.0_f32 } else { 104.0_f32 };
    let card_h = if compact { 196.0_f32 } else { 224.0_f32 };

    egui::ScrollArea::vertical()
        .id_salt(if compact {
            "scenes_scroll_compact"
        } else {
            "scenes_scroll_main"
        })
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (row_idx, row) in filtered.chunks(cols).enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (ci, scene) in row.iter().enumerate() {
                        let scene_num = row_idx * cols + ci + 1;
                        let is_selected = active_scene_id == Some(scene.id.as_str());
                        let (cur_lvl, cur_flash, _) = scene_faders
                            .get(&scene.id)
                            .copied()
                            .unwrap_or((0, false, 0));
                        let is_fader_up = cur_lvl > 0 || cur_flash;
                        let is_active = is_selected || is_fader_up;
                        let accent = tone_color(&scene.tone);
                        let kind = infer_scene_kind(scene);
                        let scope = infer_scene_scope(scene);

                        ui.allocate_ui_with_layout(
                            Vec2::new(card_w, card_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.set_min_width(card_w);
                                ui.set_max_width(card_w);

                                card_frame(is_active, if cur_flash { MA_YELLOW } else { accent }).show(
                                    ui,
                                    |ui| {
                                        let inner_w = (card_w - 22.0).max(182.0);
                                        let fader_col_w = 44.0_f32;
                                        let split_gap = 8.0_f32;
                                        let left_w = (inner_w - fader_col_w - split_gap).max(120.0);
                                        ui.set_max_width(inner_w);

                                        // Header row: "01 - Nombre" + Edit (E) + Delete (X) buttons
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let title_w = (inner_w - 46.0).max(96.0);
                                            ui.add_sized(
                                                [title_w, 18.0],
                                                egui::Label::new(
                                                    egui::RichText::new(format!(
                                                        "{scene_num:02} - {}",
                                                        scene.name
                                                    ))
                                                    .size(if compact { 11.5 } else { 12.8 })
                                                    .strong()
                                                    .color(if is_active { Color32::WHITE } else { MA_TEXT }),
                                                )
                                                .truncate(),
                                            );
                                            if ui
                                                .small_button(egui::RichText::new("E").size(10.0).color(MA_CYAN))
                                                .on_hover_text("Editar escena")
                                                .clicked()
                                            {
                                                action = Some(SceneViewAction::OpenEditModal(
                                                    scene.id.clone(),
                                                ));
                                            }
                                            if ui
                                                .small_button(egui::RichText::new("X").size(10.0).color(MA_RED))
                                                .on_hover_text("Eliminar escena")
                                                .clicked()
                                            {
                                                action = Some(SceneViewAction::DeleteScene(
                                                    scene.id.clone(),
                                                ));
                                            }
                                        });

                                        ui.add_space(3.0);

                                        // Body split: Left | Right with EXACT allocated widths
                                        let body_h = card_h - 46.0;
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = split_gap;

                                            // Left column
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(left_w, body_h),
                                                egui::Layout::top_down(egui::Align::LEFT),
                                                |ui| {
                                                    ui.set_max_width(left_w);

                                                    // Scope badge pill
                                                    let mut parts: Vec<&str> = Vec::new();
                                                    if scope.intensity {
                                                        parts.push("INT");
                                                    }
                                                    if scope.color {
                                                        parts.push("COL");
                                                    }
                                                    if scope.position {
                                                        parts.push("POS");
                                                    }
                                                    if scope.optics {
                                                        parts.push("OPT");
                                                    }
                                                    let scope_text = match kind {
                                                        "fx-only" => "FX".to_string(),
                                                        "full" => format!("FULL / {}", parts.join("+")),
                                                        _ => format!("PARCIAL / {}", parts.join("+")),
                                                    };
                                                    let badge_col = match kind {
                                                        "fx-only" => MA_PURPLE,
                                                        "full" => MA_AMBER,
                                                        _ => MA_CYAN,
                                                    };
                                                    tiny_badge(ui, &scope_text, badge_col);

                                                    ui.add_space(2.0);

                                                    // Fade readout + shortcut badge
                                                    ui.horizontal(|ui| {
                                                        let fade_lbl = match scene.fade_ms {
                                                            None => "Fade: Global".to_string(),
                                                            Some(0) => "Fade: 0.0s".to_string(),
                                                            Some(ms) => {
                                                                format!("Fade: {:.1}s", ms as f32 / 1000.0)
                                                            }
                                                        };
                                                        ui.label(
                                                            egui::RichText::new(fade_lbl)
                                                                .size(10.0)
                                                                .color(MA_MUTED)
                                                                .monospace(),
                                                        );
                                                        let key_lbl = scene
                                                            .shortcut
                                                            .as_deref()
                                                            .unwrap_or("-");
                                                        tiny_badge(
                                                            ui,
                                                            key_lbl,
                                                            if is_active { MA_YELLOW } else { MA_DIM },
                                                        );
                                                    });

                                                    ui.add_space(4.0);

                                                    // Miniature Stage Plot preview (live animated for FX scenes)
                                                    let is_fx_kind = kind == "fx-only" || scope.fx;
                                                    let (preview_vals, is_fx_live, has_fx_fallback) =
                                                        compute_scene_preview_values(
                                                            scene,
                                                            fixtures,
                                                            library,
                                                            now,
                                                            clock_opts,
                                                            is_fx_kind,
                                                        );
                                                    draw_stage_preview_mini(
                                                        ui,
                                                        fixtures,
                                                        &preview_vals,
                                                        library,
                                                        left_w,
                                                        preview_h,
                                                        accent,
                                                        is_fx_live,
                                                        has_fx_fallback,
                                                    );

                                                    ui.add_space(5.0);

                                                    // Wide ACTIVAR button (clean ASCII text)
                                                    let go_text = if is_selected { "ACTIVA" } else { "ACTIVAR" };
                                                    let go_fill = if is_selected {
                                                        Color32::from_rgb(0x3B, 0x31, 0x1A)
                                                    } else {
                                                        Color32::from_rgb(0x26, 0x2F, 0x3E)
                                                    };
                                                    let go_border = if is_selected {
                                                        accent
                                                    } else {
                                                        Color32::from_rgb(0x3D, 0x4B, 0x60)
                                                    };
                                                    let go_fg = if is_selected { accent } else { MA_TEXT };
                                                    let go_btn = egui::Button::new(
                                                        egui::RichText::new(go_text)
                                                            .size(11.0)
                                                            .strong()
                                                            .color(go_fg),
                                                    )
                                                    .fill(go_fill)
                                                    .stroke(Stroke::new(
                                                        if is_selected { 1.4_f32 } else { 1.0_f32 },
                                                        go_border,
                                                    ))
                                                    .min_size(Vec2::new(left_w, 26.0));
                                                    if ui.add(go_btn).clicked() {
                                                        action = Some(SceneViewAction::TriggerScene(
                                                            scene.id.clone(),
                                                        ));
                                                    }
                                                },
                                            );

                                            // Right column: individual vertical hardware fader + FL button
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(fader_col_w, body_h),
                                                egui::Layout::top_down(egui::Align::Center),
                                                |ui| {
                                                    ui.set_max_width(fader_col_w);
                                                    let mut lvl = cur_lvl as f32;
                                                    let lvl_txt = if cur_lvl > 0 {
                                                        format!("{}%", cur_lvl)
                                                    } else {
                                                        String::new()
                                                    };
                                                    let f_resp = ma3_vslider(
                                                        ui,
                                                        &mut lvl,
                                                        0.0..=100.0,
                                                        fader_h,
                                                        38.0,
                                                        accent,
                                                        "",
                                                        &lvl_txt,
                                                        0.0,
                                                    );
                                                    let (held, _) = flash_button(
                                                        ui,
                                                        "FL",
                                                        Vec2::new(38.0, 24.0),
                                                        MA_YELLOW,
                                                        cur_flash,
                                                    );
                                                    let new_lvl = lvl.round() as u8;
                                                    if f_resp.changed() || held != cur_flash {
                                                        action = Some(SceneViewAction::SceneFaderLive {
                                                            scene_id: scene.id.clone(),
                                                            level: new_lvl,
                                                            flash: held,
                                                        });
                                                    }
                                                },
                                            );
                                        });
                                    },
                                );
                            },
                        );
                    }
                });
                ui.add_space(gap);
            }
        });

    action
}
