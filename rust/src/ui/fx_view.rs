use crate::fx_engine::{
    compute_fx_cycle_position, infer_wolfmix_algorithm, infer_wolfmix_rack,
    sample_wolfmix_beam_envelope, sample_wolfmix_color_rgb, sample_wolfmix_move_point,
    FxClockOptions,
};
use crate::types::{now_ms, FixtureConfig, FxInstance, FxPreset};
use crate::ui::theme::{
    color_to_hex, panel_frame, parse_hex_color, MA_AMBER, MA_BORDER, MA_CYAN, MA_DIM, MA_GREEN,
    MA_KEY, MA_MUTED, MA_PINK, MA_PURPLE, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{on_off_toggle, rotary_knob};
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};

pub enum FxAction {
    AddFromPreset(String),
    AddFromPresetWithAlgo { preset_id: String, algo: String },
    UpdateInstance(FxInstance),
    DeleteInstance(String),
    StopAll,
    TapBpm,
    SetGlobalBpm(f64),
    AudioPulse,
}

const COLOR_ALGOS: [&str; 6] = ["chaser", "rainbow", "sparkle", "wave", "gradient", "pulse"];
const MOVE_ALGOS: [&str; 6] = ["circle", "figure8", "ballyhoo", "pan-sweep", "tilt-wave", "square"];
const BEAM_ALGOS: [&str; 6] = ["wave", "chaser", "wolfrider", "pwm", "fade", "strobe-flick"];
const OPTICS_ALGOS: [&str; 4] = ["zoom-breath", "gobo-spin", "prism-sweep", "iris-pulse"];

const QUICK_PALETTE_16: [&str; 16] = [
    "#000000", "#FF3B30", "#FF7A00", "#FFCC00", "#34C759", "#00E5FF", "#2A8BFF", "#5856D6",
    "#FFFFFF", "#A06A3E", "#C89B6E", "#FF9F43", "#7ED6DF", "#B56EFF", "#EC4899", "#7F8C8D",
];

fn rack_accent(rack: &str) -> Color32 {
    match rack {
        "color" => MA_PINK,
        "move" => MA_CYAN,
        "optics" => MA_YELLOW,
        _ => MA_GREEN,
    }
}

fn rack_title(rack: &str) -> &'static str {
    match rack {
        "color" => "COLOR FX",
        "move" => "MOVE FX",
        "optics" => "OPTICS FX",
        _ => "BEAM FX",
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_fx_view(
    ui: &mut egui::Ui,
    fixtures: &[FixtureConfig],
    presets: &[FxPreset],
    instances: &[FxInstance],
    selected_instance_id: &mut Option<String>,
    rack_tab: &mut String,
    global_bpm: f64,
    bpm_epoch_ms: i64,
    audio_beat_count: u64,
    audio_last_beat_at: i64,
    default_palette: &[String],
) -> Option<FxAction> {
    let mut action: Option<FxAction> = None;

    // ── Top Sync Header Bar ──
    panel_frame()
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("SINCRO FX:")
                        .size(11.0)
                        .strong()
                        .color(MA_MUTED),
                );
                let mut bpm = global_bpm as f32;
                if ui
                    .add(
                        egui::DragValue::new(&mut bpm)
                            .range(40.0..=240.0)
                            .speed(0.5)
                            .suffix(" BPM"),
                    )
                    .changed()
                {
                    action = Some(FxAction::SetGlobalBpm(bpm as f64));
                }
                if ui.button("TAP").clicked() {
                    action = Some(FxAction::TapBpm);
                }
                if ui
                    .button("PULSE")
                    .on_hover_text("Disparar pulso de audio manual")
                    .clicked()
                {
                    action = Some(FxAction::AudioPulse);
                }

                ui.separator();
                let active_count = instances.iter().filter(|i| i.enabled).count();
                let layer_txt = format!("Capas activas: {active_count} / {}", instances.len());
                ui.label(egui::RichText::new(layer_txt).size(10.5).monospace().color(MA_CYAN));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let stop_btn = egui::Button::new(
                        egui::RichText::new("Parar Todos FX")
                            .size(10.5)
                            .strong()
                            .color(if instances.is_empty() { MA_MUTED } else { Color32::WHITE }),
                    )
                    .fill(if instances.is_empty() { MA_KEY } else { MA_RED });
                    if ui.add_enabled(!instances.is_empty(), stop_btn).clicked() {
                        action = Some(FxAction::StopAll);
                    }
                });
            });
        });

    ui.add_space(6.0);

    // Ensure selected_instance_id points to a valid layer if any exist
    if selected_instance_id
        .as_deref()
        .map(|id| !instances.iter().any(|i| i.id == id))
        .unwrap_or(true)
    {
        *selected_instance_id = instances.first().map(|i| i.id.clone());
    }

    let clock_opts = FxClockOptions {
        global_bpm,
        bpm_epoch_ms,
        audio_beat_count,
        audio_last_beat_at,
    };
    let now = now_ms();
    let avail_w = ui.available_width();
    let multi_rack = avail_w >= 980.0;

    egui::ScrollArea::vertical()
        .id_salt("wolfmix_fx_studio_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ── 4 Simultaneous Side-by-Side Wolfmix Racks (no step sequencer) ──
            if multi_rack {
                ui.columns(4, |cols| {
                    for (idx, rack_id) in ["beam", "color", "move", "optics"].iter().enumerate() {
                        if let Some(act) = render_rack_card(
                            &mut cols[idx],
                            rack_id,
                            fixtures,
                            presets,
                            instances,
                            selected_instance_id,
                            now,
                            clock_opts,
                            default_palette,
                        ) {
                            action = Some(act);
                        }
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    for r in ["beam", "color", "move", "optics"] {
                        let acc = rack_accent(r);
                        let active = rack_tab.as_str() == r;
                        let btn = egui::Button::new(
                            egui::RichText::new(rack_title(r))
                                .size(11.0)
                                .strong()
                                .color(if active { Color32::BLACK } else { acc }),
                        )
                        .fill(if active { acc } else { MA_KEY });
                        if ui.add(btn).clicked() {
                            *rack_tab = r.to_string();
                        }
                    }
                });
                ui.add_space(4.0);
                if let Some(act) = render_rack_card(
                    ui,
                    rack_tab.as_str(),
                    fixtures,
                    presets,
                    instances,
                    selected_instance_id,
                    now,
                    clock_opts,
                    default_palette,
                ) {
                    action = Some(act);
                }
            }
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_rack_card(
    ui: &mut egui::Ui,
    rack_id: &str,
    fixtures: &[FixtureConfig],
    presets: &[FxPreset],
    instances: &[FxInstance],
    selected_instance_id: &mut Option<String>,
    now: i64,
    clock_opts: FxClockOptions,
    default_palette: &[String],
) -> Option<FxAction> {
    let mut action: Option<FxAction> = None;
    let accent = rack_accent(rack_id);

    let rack_instances: Vec<&FxInstance> = instances
        .iter()
        .filter(|i| infer_wolfmix_rack(i) == rack_id)
        .collect();
    let rack_presets: Vec<&FxPreset> = presets
        .iter()
        .filter(|p| p.rack.as_deref().unwrap_or("beam") == rack_id)
        .collect();

    let active_inst: Option<&FxInstance> = selected_instance_id
        .as_deref()
        .and_then(|sid| rack_instances.iter().copied().find(|i| i.id == sid))
        .or_else(|| rack_instances.first().copied());

    let is_on = active_inst.map(|i| i.enabled).unwrap_or(false);

    egui::Frame::new()
        .fill(Color32::from_rgb(0x16, 0x1C, 0x26))
        .stroke(Stroke::new(
            if is_on { 1.3_f32 } else { 1.0_f32 },
            if is_on {
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 155)
            } else {
                MA_BORDER
            },
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(9))
        .show(ui, |ui| {
            // ── Header ──
            ui.horizontal(|ui| {
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.0, accent);
                ui.label(
                    egui::RichText::new(rack_title(rack_id))
                        .size(12.0)
                        .strong()
                        .color(MA_TEXT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(inst) = active_inst {
                        if ui
                            .small_button(egui::RichText::new("X").color(MA_MUTED))
                            .on_hover_text("Eliminar capa")
                            .clicked()
                        {
                            action = Some(FxAction::DeleteInstance(inst.id.clone()));
                        }
                    }
                });
            });
            ui.add_space(3.0);

            // ── Active Layer selector + ON/OFF toggle + LEVEL ──
            let cur_lbl = active_inst
                .map(|i| i.name.as_str())
                .unwrap_or("Sin capa (+ añadir)");

            let mut edited_opt = active_inst.cloned();
            let mut dirty = false;

            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(format!("rack_layer_{rack_id}"))
                    .width((ui.available_width() - 96.0).max(76.0))
                    .selected_text(cur_lbl)
                    .show_ui(ui, |ui| {
                        if !rack_instances.is_empty() {
                            ui.label(egui::RichText::new("CAPAS ACTIVAS").size(9.5).color(MA_DIM));
                            for inst in &rack_instances {
                                let sel = active_inst.map(|a| a.id.as_str()) == Some(inst.id.as_str());
                                if ui.selectable_label(sel, &inst.name).clicked() {
                                    *selected_instance_id = Some(inst.id.clone());
                                }
                            }
                            ui.separator();
                        }
                        ui.label(egui::RichText::new("AÑADIR PRESET").size(9.5).color(MA_DIM));
                        for p in &rack_presets {
                            if ui.selectable_label(false, format!("+ {}", p.name)).clicked() {
                                action = Some(FxAction::AddFromPreset(p.id.clone()));
                            }
                        }
                    });

                let cur_on = edited_opt.as_ref().map(|e| e.enabled).unwrap_or(false);
                if on_off_toggle(ui, cur_on, accent).clicked() {
                    if let Some(ref mut ed) = edited_opt {
                        ed.enabled = !ed.enabled;
                        *selected_instance_id = Some(ed.id.clone());
                        dirty = true;
                    } else if let Some(first_p) = rack_presets.first() {
                        action = Some(FxAction::AddFromPreset(first_p.id.clone()));
                    }
                }

                let lvl_pct = edited_opt
                    .as_ref()
                    .and_then(|e| e.level)
                    .unwrap_or(0.0)
                    .round() as i32;
                let lvl_txt = format!("{lvl_pct}%");
                ui.label(egui::RichText::new(lvl_txt).size(10.5).monospace().strong().color(accent));
            });

            if let Some(ref mut ed) = edited_opt {
                let mut lvl = ed.level.unwrap_or(100.0) as f32;
                let lvl_bar = egui::Slider::new(&mut lvl, 0.0..=100.0).show_value(false);
                if ui.add_sized([ui.available_width(), 12.0], lvl_bar).changed() {
                    ed.level = Some(lvl as f64);
                    dirty = true;
                }
            }

            ui.add_space(4.0);

            // ── Live GPU Visualizer (taller without step sequencer) ──
            let viz_label = match rack_id {
                "color" => "ANIMATED GRADIENT BAR",
                "move" => "LIVE XY TRAJECTORY DISPLAY",
                _ => "OSCILLOSCOPE",
            };
            ui.label(egui::RichText::new(viz_label).size(9.0).color(MA_DIM));
            draw_fx_visualizer(
                ui,
                edited_opt.as_ref(),
                rack_id,
                accent,
                now,
                clock_opts,
                default_palette,
            );

            ui.add_space(6.0);

            // ── Algorithm buttons grid ──
            ui.label(egui::RichText::new("ALGORITHM").size(9.0).color(MA_DIM));
            let algos: &[&str] = match rack_id {
                "color" => &COLOR_ALGOS,
                "move" => &MOVE_ALGOS,
                "optics" => &OPTICS_ALGOS,
                _ => &BEAM_ALGOS,
            };
            let cur_algo = edited_opt
                .as_ref()
                .map(|e| infer_wolfmix_algorithm(e).to_string())
                .unwrap_or_else(|| algos[0].to_string());

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for &a in algos {
                    let is_a = cur_algo == a;
                    let btn = egui::Button::new(
                        egui::RichText::new(a)
                            .size(10.0)
                            .color(if is_a { Color32::WHITE } else { MA_MUTED }),
                    )
                    .fill(if is_a {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65)
                    } else {
                        MA_KEY
                    })
                    .stroke(Stroke::new(1.0_f32, if is_a { accent } else { MA_BORDER }))
                    .min_size(Vec2::new(58.0, 22.0));
                    if ui.add(btn).clicked() {
                        if let Some(ref mut ed) = edited_opt {
                            ed.algorithm = Some(a.to_string());
                            *selected_instance_id = Some(ed.id.clone());
                            dirty = true;
                        } else if let Some(first_p) = rack_presets.first() {
                            // Activate preset AND immediately apply the clicked algorithm
                            action = Some(FxAction::AddFromPresetWithAlgo {
                                preset_id: first_p.id.clone(),
                                algo: a.to_string(),
                            });
                        }
                    }
                }
            });

            ui.add_space(6.0);

            // ── Full per-rack controls ──
            if let Some(ref mut ed) = edited_opt {
                // Per-rack Sync Mode (CLOCK / BPM / AUDIO)
                let cur_mode = ed.speed_mode.clone().unwrap_or_else(|| "bpm".to_string());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("SYNC:").size(9.0).color(MA_DIM));
                    for (m, lbl) in [("clock", "CLOCK"), ("bpm", "BPM"), ("audio", "AUDIO")] {
                        let active = cur_mode == m;
                        let btn = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(9.5)
                                .strong()
                                .color(if active { Color32::BLACK } else { MA_MUTED }),
                        )
                        .fill(if active { accent } else { MA_KEY })
                        .min_size(Vec2::new(42.0, 18.0));
                        if ui.add(btn).clicked() {
                            ed.speed_mode = Some(m.to_string());
                            dirty = true;
                        }
                    }
                });

                ui.add_space(4.0);

                // 4 Main Rotary Encoder Knobs
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if cur_mode == "clock" {
                        let mut sp = ed.speed_pct.unwrap_or(35.0) as f32;
                        let sp_txt = format!("{}%", sp.round() as i32);
                        if rotary_knob(ui, &mut sp, 0.0..=100.0, 46.0, accent, "SPEED", &sp_txt, 35.0)
                            .changed()
                        {
                            ed.speed_pct = Some(sp as f64);
                            dirty = true;
                        }
                    } else {
                        let mut div = ed.bpm_div.unwrap_or(2.0) as f32;
                        let div_txt = format!("{div:.2}x");
                        if rotary_knob(ui, &mut div, 0.25..=8.0, 46.0, accent, "DIV/BPM", &div_txt, 1.0)
                            .changed()
                        {
                            ed.bpm_div = Some(div as f64);
                            dirty = true;
                        }
                    }

                    let mut phase = ed.phase.unwrap_or((ed.phase_spread / 360.0) * 100.0) as f32;
                    let ph_txt = format!("{}°", (phase / 100.0 * 360.0).round() as i32);
                    if rotary_knob(ui, &mut phase, 0.0..=100.0, 46.0, accent, "PHASE", &ph_txt, 25.0)
                        .changed()
                    {
                        ed.phase = Some(phase as f64);
                        ed.phase_spread = (phase as f64 / 100.0) * 360.0;
                        dirty = true;
                    }

                    let mut size = ed.size as f32;
                    let sz_txt = format!("{}%", size.round() as i32);
                    if rotary_knob(ui, &mut size, 0.0..=100.0, 46.0, accent, "SIZE", &sz_txt, 80.0)
                        .changed()
                    {
                        ed.size = size as f64;
                        dirty = true;
                    }

                    let mut fade = ed.fade.unwrap_or(100.0) as f32;
                    let fd_txt = format!("{}%", fade.round() as i32);
                    if rotary_knob(ui, &mut fade, 0.0..=100.0, 46.0, accent, "FADE", &fd_txt, 100.0)
                        .changed()
                    {
                        ed.fade = Some(fade as f64);
                        dirty = true;
                    }
                });

                ui.add_space(4.0);

                // Common Wolfmix Secondary Knobs (FLICK / SHIFT / FAN)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let mut flick = ed.flick.unwrap_or(0.0) as f32;
                    let fl_txt = format!("{}%", flick.round() as i32);
                    if rotary_knob(ui, &mut flick, 0.0..=100.0, 40.0, MA_RED, "FLICK", &fl_txt, 0.0)
                        .changed()
                    {
                        ed.flick = Some(flick as f64);
                        dirty = true;
                    }
                    let mut shift = ed.shift.unwrap_or(0.0) as f32;
                    let sh_txt = format!("{}%", shift.round() as i32);
                    if rotary_knob(ui, &mut shift, 0.0..=100.0, 40.0, accent, "SHIFT", &sh_txt, 0.0)
                        .changed()
                    {
                        ed.shift = Some(shift as f64);
                        dirty = true;
                    }
                    let mut fan = ed.fan.unwrap_or(0.0) as f32;
                    let fn_txt = format!("{}%", fan.round() as i32);
                    if rotary_knob(ui, &mut fan, 0.0..=100.0, 40.0, MA_PURPLE, "FAN", &fn_txt, 0.0)
                        .changed()
                    {
                        ed.fan = Some(fan as f64);
                        dirty = true;
                    }
                });

                ui.add_space(4.0);

                // Per-rack ORDER & LINKING selectors
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("ORDER").size(9.0).color(MA_DIM));
                        let cur_ord = ed.order_mode.clone().unwrap_or_else(|| "forward".to_string());
                        egui::ComboBox::from_id_salt(format!("order_combo_{rack_id}"))
                            .width(96.0)
                            .selected_text(&cur_ord)
                            .show_ui(ui, |ui| {
                                for o in [
                                    "forward",
                                    "reverse",
                                    "symmetric",
                                    "symmetric-out",
                                    "odd-even",
                                    "random",
                                ] {
                                    if ui.selectable_label(cur_ord == o, o).clicked() {
                                        ed.order_mode = Some(o.to_string());
                                        dirty = true;
                                    }
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("LINKING").size(9.0).color(MA_DIM));
                        let cur_link = ed.linking.clone().unwrap_or_else(|| "fixture".to_string());
                        egui::ComboBox::from_id_salt(format!("link_combo_{rack_id}"))
                            .width(76.0)
                            .selected_text(&cur_link)
                            .show_ui(ui, |ui| {
                                for l in ["group", "fixture", "none"] {
                                    if ui.selectable_label(cur_link == l, l).clicked() {
                                        ed.linking = Some(l.to_string());
                                        dirty = true;
                                    }
                                }
                            });
                    });
                });

                // Rack-specific extras
                match rack_id {
                    "beam" => {
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("DESTINO:").size(9.0).color(MA_DIM));
                            let cur_feat = ed.beam_feature.clone().unwrap_or_else(|| "dimmer".to_string());
                            egui::ComboBox::from_id_salt(format!("beam_dest_{rack_id}"))
                                .width(98.0)
                                .selected_text(&cur_feat)
                                .show_ui(ui, |ui| {
                                    for ft in ["dimmer", "shutter", "zoom", "iris", "frost", "gobo", "prism"] {
                                        if ui.selectable_label(cur_feat == ft, ft).clicked() {
                                            ed.beam_feature = Some(ft.to_string());
                                            dirty = true;
                                        }
                                    }
                                });
                        });
                    }
                    "color" => {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("PALETA DE COLOR").size(9.0).color(MA_DIM));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                            for &hex in &QUICK_PALETTE_16 {
                                let c = parse_hex_color(hex, MA_AMBER);
                                let (sr, sr_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                ui.painter().rect(
                                    sr,
                                    CornerRadius::same(3),
                                    c,
                                    Stroke::new(
                                        1.0_f32,
                                        if sr_resp.hovered() { Color32::WHITE } else { MA_BORDER },
                                    ),
                                    StrokeKind::Inside,
                                );
                                if sr_resp.on_hover_text(format!("Añadir {hex} a paleta")).clicked() {
                                    let pal = ed.palette.get_or_insert_with(|| default_palette.to_vec());
                                    if pal.len() >= 16 {
                                        pal.remove(0);
                                    }
                                    pal.push(hex.to_string());
                                    dirty = true;
                                }
                            }
                        });
                        let mut pal = ed.palette.clone().unwrap_or_else(|| default_palette.to_vec());
                        let mut pal_changed = false;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                            let pal_len = pal.len();
                            let mut rm = None;
                            for (i, hex) in pal.iter_mut().enumerate() {
                                let c = parse_hex_color(hex, MA_AMBER);
                                let mut rgb = [c.r(), c.g(), c.b()];
                                if ui.color_edit_button_srgb(&mut rgb).changed() {
                                    *hex = color_to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                                    pal_changed = true;
                                }
                                if pal_len > 2 && ui.small_button("X").clicked() {
                                    rm = Some(i);
                                }
                            }
                            if let Some(ri) = rm {
                                pal.remove(ri);
                                pal_changed = true;
                            }
                        });
                        if pal_changed {
                            ed.palette = Some(pal);
                            dirty = true;
                        }
                    }
                    _ => {}
                }

                // Target Fixtures filter strip (empty = all fixtures)
                ui.add_space(4.0);
                ui.label(egui::RichText::new("FOCOS ASIGNADOS (vacío = todos)").size(9.0).color(MA_DIM));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                    let all_sel = ed.target_ids.is_empty();
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Todos")
                                    .size(9.5)
                                    .color(if all_sel { Color32::BLACK } else { MA_MUTED }),
                            )
                            .fill(if all_sel { accent } else { MA_KEY })
                            .min_size(Vec2::new(40.0, 18.0)),
                        )
                        .clicked()
                    {
                        ed.target_ids.clear();
                        dirty = true;
                    }
                    for f in fixtures {
                        let on = ed.target_ids.contains(&f.id);
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(&f.short_name)
                                        .size(9.5)
                                        .color(if on { Color32::WHITE } else { MA_MUTED }),
                                )
                                .fill(if on {
                                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85)
                                } else {
                                    MA_KEY
                                })
                                .min_size(Vec2::new(34.0, 18.0)),
                            )
                            .clicked()
                        {
                            if let Some(pos) = ed.target_ids.iter().position(|x| x == &f.id) {
                                ed.target_ids.remove(pos);
                            } else {
                                ed.target_ids.push(f.id.clone());
                            }
                            dirty = true;
                        }
                    }
                });

                if dirty && action.is_none() {
                    action = Some(FxAction::UpdateInstance(ed.clone()));
                }
            } else {
                ui.add_space(6.0);
                if let Some(first_p) = rack_presets.first() {
                    let add_btn = egui::Button::new(
                        egui::RichText::new(format!("+ Activar {}", first_p.name))
                            .size(11.0)
                            .strong()
                            .color(Color32::BLACK),
                    )
                    .fill(accent);
                    if ui.add_sized([ui.available_width(), 28.0], add_btn).clicked() {
                        action = Some(FxAction::AddFromPreset(first_p.id.clone()));
                    }
                } else {
                    ui.label(egui::RichText::new("Sin presets para este rack.").size(11.0).color(MA_DIM));
                }
            }
        });

    action
}

fn draw_fx_visualizer(
    ui: &mut egui::Ui,
    fx: Option<&FxInstance>,
    rack: &str,
    accent: Color32,
    now_ms_val: i64,
    clock_opts: FxClockOptions,
    default_palette: &[String],
) {
    let w = ui.available_width().max(120.0);
    let h = 108.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect(
        rect,
        CornerRadius::same(6),
        MA_VOID,
        Stroke::new(1.0_f32, MA_BORDER),
        StrokeKind::Inside,
    );

    // Subtle oscilloscope grid lines
    let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 18);
    for gx in 1..6 {
        let x = rect.left() + (gx as f32 / 6.0) * rect.width();
        painter.line_segment(
            [Pos2::new(x, rect.top() + 2.0), Pos2::new(x, rect.bottom() - 2.0)],
            Stroke::new(1.0_f32, grid_col),
        );
    }
    for gy in 1..4 {
        let y = rect.top() + (gy as f32 / 4.0) * rect.height();
        painter.line_segment(
            [Pos2::new(rect.left() + 2.0, y), Pos2::new(rect.right() - 2.0, y)],
            Stroke::new(1.0_f32, grid_col),
        );
    }

    let base_cycle = fx
        .map(|f| compute_fx_cycle_position(f, now_ms_val, clock_opts))
        .unwrap_or((now_ms_val as f64 / 2400.0).rem_euclid(1.0));
    let fade = fx.and_then(|f| f.fade).unwrap_or(100.0);
    let flick = fx.and_then(|f| f.flick).unwrap_or(0.0);
    let phase_spread01 = fx
        .map(|f| (f.phase.unwrap_or((f.phase_spread / 360.0) * 100.0) / 100.0).clamp(0.0, 1.0))
        .unwrap_or(0.25);
    let algo = fx
        .map(infer_wolfmix_algorithm)
        .unwrap_or(match rack {
            "color" => "rainbow",
            "move" => "figure8",
            "optics" => "zoom-breath",
            _ => "wave",
        });

    match rack {
        "move" => {
            let cx = rect.center().x;
            let cy = rect.center().y;
            let rx = rect.width() * 0.37;
            let ry = rect.height() * 0.38;

            let pts: Vec<Pos2> = (0..=80)
                .map(|i| {
                    let t = i as f64 / 80.0;
                    let (nx, ny) = sample_wolfmix_move_point(algo, t, fade, 1.0);
                    Pos2::new(cx + nx as f32 * rx, cy + ny as f32 * ry)
                })
                .collect();
            painter.add(Shape::line(
                pts.clone(),
                Stroke::new(
                    5.0_f32,
                    Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 36),
                ),
            ));
            painter.add(Shape::line(pts, Stroke::new(1.8_f32, MA_CYAN)));

            for i in 0..4 {
                let c = base_cycle + (i as f64 / 4.0) * phase_spread01;
                let (nx, ny) = sample_wolfmix_move_point(algo, c, fade, (i + 1) as f64);
                let p = Pos2::new(cx + nx as f32 * rx, cy + ny as f32 * ry);
                let dot_c = if i % 2 == 0 { MA_CYAN } else { MA_PINK };
                painter.circle_filled(
                    p,
                    6.5,
                    Color32::from_rgba_unmultiplied(dot_c.r(), dot_c.g(), dot_c.b(), 65),
                );
                painter.circle_filled(p, 3.6, dot_c);
            }
        }
        "color" => {
            let pal = fx
                .and_then(|f| f.palette.as_deref())
                .filter(|p| !p.is_empty())
                .unwrap_or(default_palette);
            let strips = 56;
            let inner = rect.shrink(4.0);
            let sw = inner.width() / strips as f32;
            for i in 0..strips {
                let t = base_cycle + (i as f64 / strips as f64);
                let rgb = sample_wolfmix_color_rgb(
                    algo,
                    pal,
                    t,
                    fade,
                    flick,
                    i,
                    strips,
                    phase_spread01,
                    base_cycle,
                    1.0,
                    [0, 0, 0],
                );
                let sr = Rect::from_min_max(
                    Pos2::new(inner.left() + i as f32 * sw, inner.top()),
                    Pos2::new(inner.left() + (i + 1) as f32 * sw + 0.6, inner.bottom()),
                );
                painter.rect_filled(sr, CornerRadius::ZERO, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            }
            painter.rect_stroke(
                inner,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, MA_BORDER),
                StrokeKind::Inside,
            );
        }
        _ => {
            let waveform = fx.map(|f| f.waveform.as_str()).unwrap_or("sine");
            let samples = 84;
            let pts: Vec<Pos2> = (0..=samples)
                .map(|i| {
                    let frac = i as f64 / samples as f64;
                    let env = sample_wolfmix_beam_envelope(
                        if rack == "optics" { "wave" } else { algo },
                        base_cycle + frac,
                        fade,
                        flick,
                        waveform,
                        1.0,
                        None,
                    );
                    let x = rect.left() + 6.0 + frac as f32 * (rect.width() - 12.0);
                    let y = rect.bottom() - 8.0 - env as f32 * (rect.height() - 18.0);
                    Pos2::new(x, y)
                })
                .collect();
            painter.add(Shape::line(
                pts.clone(),
                Stroke::new(
                    5.0_f32,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44),
                ),
            ));
            painter.add(Shape::line(pts, Stroke::new(2.0_f32, accent)));
        }
    }
}
