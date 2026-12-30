use crate::midi_map::{MidiAction, WorkspaceMidiLearn};
use crate::types::{CueList, FxPreset, Ma3FaderSlot, ScenePreset};
use crate::ui::theme::{
    MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY, MA_KEY_HOVER, MA_MUTED,
    MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::workspace_modules::paint_midi_learn_overlay;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Vec2,
};

pub struct FaderDockState {
    pub minimized: bool,
    pub editing_fader_id: Option<String>,
    pub edit_label: String,
    pub edit_target_type: String,
    pub edit_target_id: String,
    pub edit_mix_mode: String,
}

impl Default for FaderDockState {
    fn default() -> Self {
        Self {
            minimized: false,
            editing_fader_id: None,
            edit_label: String::new(),
            edit_target_type: "none".to_string(),
            edit_target_id: String::new(),
            edit_mix_mode: "inherit".to_string(),
        }
    }
}

pub enum FaderDockAction {
    FaderLive {
        fader_id: String,
        level: u8,
        flash: bool,
    },
    AddSlot,
    RemoveSlot(String),
    UpdateSlotConfig {
        fader_id: String,
        label: String,
        target_type: String,
        target_id: Option<String>,
        mix_mode: String,
    },
    SetGlobalBpm(f64),
    TapBpm,
    SetMasterDimmer(u8),
    FullOnAll,
    ToggleBlackout,
    SwitchPage(usize),
    ArmMidiLearn {
        action: MidiAction,
        label: String,
    },
}

/// Hardware ladder-style vertical fader matching the bottom fader wing in the reference console.
#[allow(clippy::too_many_arguments)]
fn ladder_vslider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
    height: f32,
    accent: Color32,
    tint_track: bool,
    reset_val: f32,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(width.max(30.0), height.max(46.0)), Sense::click_and_drag());

    let pad_y = 6.0_f32;
    let track_top = rect.top() + pad_y;
    let track_bottom = rect.bottom() - pad_y;
    let track_h = (track_bottom - track_top).max(20.0);
    let cx = rect.center().x;

    let mut changed = false;
    if response.double_clicked() {
        *value = reset_val.clamp(min, max);
        changed = true;
    } else if response.dragged() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let fine = ui.input(|i| i.modifiers.shift);
            if fine && response.dragged() {
                let dy = -response.drag_delta().y;
                let step = (dy / (track_h * 4.0)) * span;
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

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let norm = ((*value - min) / span).clamp(0.0, 1.0);

        let well_w = (rect.width() - 8.0).clamp(24.0, 48.0);
        let well_rect = Rect::from_center_size(rect.center(), Vec2::new(well_w, rect.height() - 2.0));
        let well_bg = if tint_track {
            Color32::from_rgb(
                (0x10_u16 + (accent.r() as u16) / 14).min(0x2B) as u8,
                (0x14_u16 + (accent.g() as u16) / 14).min(0x31) as u8,
                (0x1C_u16 + (accent.b() as u16) / 14).min(0x3A) as u8,
            )
        } else {
            Color32::from_rgb(0x0E, 0x13, 0x1A)
        };
        p.rect(
            well_rect,
            CornerRadius::same(4),
            well_bg,
            Stroke::new(1.0_f32, Color32::from_rgb(0x25, 0x2F, 0x3F)),
            StrokeKind::Inside,
        );

        // Filled luminous level column behind ladder ticks
        if norm > 0.008 {
            let fill_top = track_bottom - norm * track_h;
            let fill_rect = Rect::from_min_max(
                Pos2::new(well_rect.left() + 2.0, fill_top),
                Pos2::new(well_rect.right() - 2.0, well_rect.bottom() - 2.0),
            );
            let alpha = if tint_track { 70 } else { 48 };
            p.rect_filled(
                fill_rect,
                CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
            );
        }

        // Center slot rail
        p.line_segment(
            [Pos2::new(cx, track_top), Pos2::new(cx, track_bottom)],
            Stroke::new(2.0_f32, Color32::from_rgb(0x26, 0x30, 0x3E)),
        );

        // Horizontal graduation ladder ticks
        let tick_half = (well_w * 0.34).min(14.0);
        for step in 0..=4 {
            let ty = track_bottom - (step as f32 / 4.0) * track_h;
            let col = if step == 0 || step == 4 {
                Color32::from_rgb(0x4E, 0x5E, 0x74)
            } else {
                Color32::from_rgb(0x36, 0x42, 0x54)
            };
            p.line_segment(
                [Pos2::new(cx - tick_half, ty), Pos2::new(cx + tick_half, ty)],
                Stroke::new(1.0_f32, col),
            );
        }

        // Crisp metallic/colored horizontal fader cap
        let cap_y = track_bottom - norm * track_h;
        let cap_w = (well_w - 4.0).clamp(22.0, 42.0);
        let cap_rect = Rect::from_center_size(Pos2::new(cx, cap_y), Vec2::new(cap_w, 10.0));
        let cap_fill = if tint_track {
            accent
        } else if response.dragged() {
            Color32::from_rgb(0x5B, 0x67, 0x7A)
        } else if response.hovered() {
            Color32::from_rgb(0x46, 0x52, 0x66)
        } else {
            Color32::from_rgb(0x32, 0x3C, 0x4C)
        };
        let cap_border = if tint_track {
            Color32::from_rgb(0xF8, 0xFA, 0xFC)
        } else if norm > 0.01 || response.hovered() || response.dragged() {
            accent
        } else {
            MA_BORDER_STRONG
        };
        p.rect(
            cap_rect,
            CornerRadius::same(2),
            cap_fill,
            Stroke::new(1.0_f32, cap_border),
            StrokeKind::Inside,
        );
        p.line_segment(
            [
                Pos2::new(cap_rect.left() + 3.0, cap_y),
                Pos2::new(cap_rect.right() - 3.0, cap_y),
            ],
            Stroke::new(
                1.5_f32,
                if tint_track {
                    Color32::from_rgb(0x0D, 0x11, 0x17)
                } else if norm > 0.01 {
                    Color32::WHITE
                } else {
                    MA_MUTED
                },
            ),
        );
    }

    response
}

fn mini_key(ui: &mut egui::Ui, label: &str, size: Vec2, active: bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active {
            accent
        } else if resp.hovered() {
            MA_KEY_HOVER
        } else {
            Color32::from_rgb(0x16, 0x1C, 0x26)
        };
        let border = if active {
            accent
        } else if resp.hovered() {
            MA_BORDER_STRONG
        } else {
            MA_BORDER
        };
        let fg = if active { Color32::BLACK } else { MA_MUTED };
        p.rect(
            rect,
            CornerRadius::same(3),
            fill,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            fg,
        );
    }
    resp
}

fn mini_flash_key(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    accent: Color32,
    is_flashing: bool,
) -> (bool, Response) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let held = resp.is_pointer_button_down_on();
    if ui.is_rect_visible(rect) {
        let active = held || is_flashing;
        let fill = if active {
            accent
        } else if resp.hovered() {
            MA_KEY_HOVER
        } else {
            Color32::from_rgb(0x16, 0x1C, 0x26)
        };
        let border = if active {
            accent
        } else if resp.hovered() {
            MA_BORDER_STRONG
        } else {
            MA_BORDER
        };
        let fg = if active { Color32::BLACK } else { MA_TEXT };
        ui.painter().rect(
            rect,
            CornerRadius::same(3),
            fill,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(8.5),
            fg,
        );
    }
    (held, resp)
}

fn slot_accent(target_type: &str) -> Color32 {
    match target_type {
        "cuelist" | "cue" => MA_GREEN,
        "fx" => MA_CYAN,
        "scene" => MA_YELLOW,
        _ => MA_MUTED,
    }
}

/// Renders the always-fixed, edge-to-edge full-width bottom MA3 fader dock.
/// Must be mounted in `egui::TopBottomPanel::bottom` BEFORE any `SidePanel::right`
/// so it spans 100% of the viewport width.
#[allow(clippy::too_many_arguments)]
pub fn show_ws_fader_dock(
    ctx: &egui::Context,
    dock_state: &mut FaderDockState,
    faders: &[Ma3FaderSlot],
    scenes: &[ScenePreset],
    cue_lists: &[CueList],
    fx_presets: &[FxPreset],
    global_bpm: f64,
    master_dimmer: u8,
    blackout: bool,
    active_page: usize,
    midi_learn: &WorkspaceMidiLearn,
) -> Option<FaderDockAction> {
    let mut action: Option<FaderDockAction> = None;

    let panel_h = if dock_state.minimized { 32.0 } else { 150.0 };

    egui::TopBottomPanel::bottom("ws_fader_dock")
        .exact_height(panel_h)
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(0x13, 0x18, 0x21))
                .stroke(Stroke::new(1.0_f32, MA_BORDER_STRONG))
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ctx, |ui| {
            if dock_state.minimized {
                render_minimized_bar(ui, dock_state, faders, global_bpm, master_dimmer, blackout, active_page, midi_learn, &mut action);
            } else {
                render_expanded_wing(ui, dock_state, faders, global_bpm, master_dimmer, blackout, active_page, midi_learn, &mut action);
            }
        });

    // Optional compact modal to assign a fader target when user clicks a slot label
    if let Some(editing_id) = dock_state.editing_fader_id.clone() {
        let mut open = true;
        egui::Window::new("Asignar Fader MA3")
            .id(egui::Id::new("ws_fader_assign_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(290.0);
                ui.horizontal(|ui| {
                    ui.label("Etiqueta:");
                    ui.text_edit_singleline(&mut dock_state.edit_label);
                });
                ui.horizontal(|ui| {
                    ui.label("Tipo:");
                    egui::ComboBox::from_id_salt("ws_fader_type_combo")
                        .selected_text(match dock_state.edit_target_type.as_str() {
                            "scene" => "Escena",
                            "cuelist" => "CueList",
                            "fx" => "FX Preset",
                            _ => "Sin asignar",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut dock_state.edit_target_type, "none".to_string(), "Sin asignar");
                            ui.selectable_value(&mut dock_state.edit_target_type, "scene".to_string(), "Escena");
                            ui.selectable_value(&mut dock_state.edit_target_type, "cuelist".to_string(), "CueList");
                            ui.selectable_value(&mut dock_state.edit_target_type, "fx".to_string(), "FX Preset");
                        });
                });

                match dock_state.edit_target_type.as_str() {
                    "scene" => {
                        let cur_label = scenes
                            .iter()
                            .find(|s| s.id == dock_state.edit_target_id)
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| "Elegir escena...".to_string());
                        ui.horizontal(|ui| {
                            ui.label("Destino:");
                            egui::ComboBox::from_id_salt("ws_fader_scene_combo")
                                .width(190.0)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    for s in scenes {
                                        if ui
                                            .selectable_value(&mut dock_state.edit_target_id, s.id.clone(), &s.name)
                                            .clicked()
                                        {
                                            dock_state.edit_label = s.name.clone();
                                        }
                                    }
                                });
                        });
                    }
                    "cuelist" => {
                        let cur_label = cue_lists
                            .iter()
                            .find(|c| c.id == dock_state.edit_target_id)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| "Elegir CueList...".to_string());
                        ui.horizontal(|ui| {
                            ui.label("Destino:");
                            egui::ComboBox::from_id_salt("ws_fader_cl_combo")
                                .width(190.0)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    for c in cue_lists {
                                        if ui
                                            .selectable_value(&mut dock_state.edit_target_id, c.id.clone(), &c.name)
                                            .clicked()
                                        {
                                            dock_state.edit_label = c.name.clone();
                                        }
                                    }
                                });
                        });
                    }
                    "fx" => {
                        let cur_label = fx_presets
                            .iter()
                            .find(|p| p.id == dock_state.edit_target_id)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "Elegir FX...".to_string());
                        ui.horizontal(|ui| {
                            ui.label("Destino:");
                            egui::ComboBox::from_id_salt("ws_fader_fx_combo")
                                .width(190.0)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    for p in fx_presets {
                                        if ui
                                            .selectable_value(&mut dock_state.edit_target_id, p.id.clone(), &p.name)
                                            .clicked()
                                        {
                                            dock_state.edit_label = p.name.clone();
                                        }
                                    }
                                });
                        });
                    }
                    _ => {}
                }

                ui.horizontal(|ui| {
                    ui.label("Mezcla:");
                    egui::ComboBox::from_id_salt("ws_fader_mix_combo")
                        .selected_text(match dock_state.edit_mix_mode.as_str() {
                            "htp-dim-ltp-rest" => "HTP Dim + LTP",
                            "ltp-strict" => "LTP Estricto",
                            _ => "Heredar global",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut dock_state.edit_mix_mode, "inherit".to_string(), "Heredar global");
                            ui.selectable_value(&mut dock_state.edit_mix_mode, "htp-dim-ltp-rest".to_string(), "HTP Dim + LTP");
                            ui.selectable_value(&mut dock_state.edit_mix_mode, "ltp-strict".to_string(), "LTP Estricto");
                        });
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if faders.len() > 1
                        && ui
                            .add(egui::Button::new(egui::RichText::new("Eliminar").color(MA_RED)).fill(MA_VOID))
                            .clicked()
                    {
                        action = Some(FaderDockAction::RemoveSlot(editing_id.clone()));
                        dock_state.editing_fader_id = None;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Guardar").strong().color(Color32::BLACK))
                                    .fill(MA_YELLOW),
                            )
                            .clicked()
                        {
                            let target_id = if dock_state.edit_target_type == "none"
                                || dock_state.edit_target_id.trim().is_empty()
                            {
                                None
                            } else {
                                Some(dock_state.edit_target_id.clone())
                            };
                            let label = if dock_state.edit_label.trim().is_empty() {
                                "Fader".to_string()
                            } else {
                                dock_state.edit_label.trim().to_string()
                            };
                            action = Some(FaderDockAction::UpdateSlotConfig {
                                fader_id: editing_id.clone(),
                                label,
                                target_type: dock_state.edit_target_type.clone(),
                                target_id,
                                mix_mode: dock_state.edit_mix_mode.clone(),
                            });
                            dock_state.editing_fader_id = None;
                        }
                        if ui.button("Cancelar").clicked() {
                            dock_state.editing_fader_id = None;
                        }
                    });
                });
            });
        if !open {
            dock_state.editing_fader_id = None;
        }
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn render_minimized_bar(
    ui: &mut egui::Ui,
    dock_state: &mut FaderDockState,
    faders: &[Ma3FaderSlot],
    global_bpm: f64,
    master_dimmer: u8,
    blackout: bool,
    active_page: usize,
    midi_learn: &WorkspaceMidiLearn,
    action: &mut Option<FaderDockAction>,
) {
    let active_count = faders.iter().filter(|f| f.active || f.flash).count();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("FADERS MA3")
                .size(10.0)
                .strong()
                .color(MA_YELLOW),
        );
        for pg in 0..4usize {
            let sel = pg == active_page;
            let resp = mini_key(ui, &format!("P{}", pg + 1), Vec2::new(22.0, 18.0), sel, MA_CYAN)
                .on_hover_text(format!("Página de faders {}", pg + 1));
            let m_act = MidiAction::FaderPage { page: pg };
            paint_midi_learn_overlay(ui.painter(), resp.rect, midi_learn, &m_act);
            if resp.clicked() {
                if midi_learn.active {
                    *action = Some(FaderDockAction::ArmMidiLearn {
                        action: m_act,
                        label: format!("Página Faders P{}", pg + 1),
                    });
                } else if !sel {
                    *action = Some(FaderDockAction::SwitchPage(pg));
                }
            }
        }
        ui.label(
            egui::RichText::new(format!("{active_count}/{} activos", faders.len()))
                .size(10.0)
                .monospace()
                .color(if active_count > 0 { MA_GREEN } else { MA_DIM }),
        );
        ui.separator();

        // Compact Speed control
        ui.label(egui::RichText::new("Speed").size(10.0).strong().color(MA_CYAN));
        let mut bpm = global_bpm as f32;
        let bpm_resp = ui.add_sized([74.0, 16.0], egui::Slider::new(&mut bpm, 40.0..=240.0).show_value(false));
        let bpm_mact = MidiAction::Bpm;
        paint_midi_learn_overlay(ui.painter(), bpm_resp.rect, midi_learn, &bpm_mact);
        if midi_learn.active {
            if bpm_resp.clicked() || bpm_resp.drag_started() {
                *action = Some(FaderDockAction::ArmMidiLearn {
                    action: bpm_mact,
                    label: "BPM Global".to_string(),
                });
            }
        } else if bpm_resp.changed() {
            *action = Some(FaderDockAction::SetGlobalBpm(bpm.round() as f64));
        }
        ui.label(
            egui::RichText::new(format!("{global_bpm:.0}"))
                .size(10.0)
                .monospace()
                .color(MA_CYAN),
        );
        let tap_resp = mini_key(ui, "TAP", Vec2::new(32.0, 19.0), false, MA_CYAN);
        let tap_mact = MidiAction::TapTempo;
        paint_midi_learn_overlay(ui.painter(), tap_resp.rect, midi_learn, &tap_mact);
        if tap_resp.clicked() {
            if midi_learn.active {
                *action = Some(FaderDockAction::ArmMidiLearn {
                    action: tap_mact,
                    label: "Tap Tempo".to_string(),
                });
            } else {
                *action = Some(FaderDockAction::TapBpm);
            }
        }

        ui.separator();

        // Compact Master control
        ui.label(egui::RichText::new("Master").size(10.0).strong().color(MA_YELLOW));
        let mut m = master_dimmer as f32;
        let mst_resp = ui.add_sized([82.0, 16.0], egui::Slider::new(&mut m, 0.0..=100.0).show_value(false));
        let mst_mact = MidiAction::MasterDimmer;
        paint_midi_learn_overlay(ui.painter(), mst_resp.rect, midi_learn, &mst_mact);
        if midi_learn.active {
            if mst_resp.clicked() || mst_resp.drag_started() {
                *action = Some(FaderDockAction::ArmMidiLearn {
                    action: mst_mact,
                    label: "Master Dimmer".to_string(),
                });
            }
        } else if mst_resp.changed() {
            *action = Some(FaderDockAction::SetMasterDimmer(m.round() as u8));
        }
        ui.label(
            egui::RichText::new(format!("{master_dimmer}%"))
                .size(10.0)
                .monospace()
                .color(MA_YELLOW),
        );
        let fl_resp = mini_key(ui, "FL", Vec2::new(26.0, 19.0), false, MA_YELLOW);
        let fl_mact = MidiAction::FullOn;
        paint_midi_learn_overlay(ui.painter(), fl_resp.rect, midi_learn, &fl_mact);
        if fl_resp.clicked() {
            if midi_learn.active {
                *action = Some(FaderDockAction::ArmMidiLearn {
                    action: fl_mact,
                    label: "Full On".to_string(),
                });
            } else {
                *action = Some(FaderDockAction::FullOnAll);
            }
        }
        let bo_resp = mini_key(ui, "BO", Vec2::new(26.0, 19.0), blackout, MA_RED);
        let bo_mact = MidiAction::BlackoutToggle;
        paint_midi_learn_overlay(ui.painter(), bo_resp.rect, midi_learn, &bo_mact);
        if bo_resp.clicked() {
            if midi_learn.active {
                *action = Some(FaderDockAction::ArmMidiLearn {
                    action: bo_mact,
                    label: "Blackout".to_string(),
                });
            } else {
                *action = Some(FaderDockAction::ToggleBlackout);
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (expand_rect, expand_resp) =
                ui.allocate_exact_size(Vec2::new(76.0, 22.0), Sense::click());
            let ep = ui.painter();
            ep.rect(
                expand_rect,
                CornerRadius::same(4),
                if expand_resp.hovered() { MA_KEY_HOVER } else { MA_KEY },
                Stroke::new(1.0_f32, MA_YELLOW),
                StrokeKind::Inside,
            );
            let ec = Pos2::new(expand_rect.left() + 13.0, expand_rect.center().y);
            ep.line_segment(
                [Pos2::new(ec.x - 4.0, ec.y + 2.0), Pos2::new(ec.x, ec.y - 2.5)],
                Stroke::new(1.6_f32, MA_YELLOW),
            );
            ep.line_segment(
                [Pos2::new(ec.x, ec.y - 2.5), Pos2::new(ec.x + 4.0, ec.y + 2.0)],
                Stroke::new(1.6_f32, MA_YELLOW),
            );
            ep.text(
                Pos2::new(expand_rect.left() + 24.0, expand_rect.center().y),
                Align2::LEFT_CENTER,
                "Faders",
                FontId::proportional(10.0),
                MA_YELLOW,
            );
            if expand_resp.on_hover_text("Expandir barra de faders").clicked() {
                dock_state.minimized = false;
            }
            if faders.len() < 16
                && mini_key(ui, "+", Vec2::new(22.0, 19.0), false, MA_GREEN)
                    .on_hover_text("Añadir fader")
                    .clicked()
            {
                *action = Some(FaderDockAction::AddSlot);
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_expanded_wing(
    ui: &mut egui::Ui,
    dock_state: &mut FaderDockState,
    faders: &[Ma3FaderSlot],
    global_bpm: f64,
    master_dimmer: u8,
    blackout: bool,
    active_page: usize,
    midi_learn: &WorkspaceMidiLearn,
    action: &mut Option<FaderDockAction>,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height().max(134.0);
    // Reserve fixed right-side controls: [Pages+ +/- rail 34] [gap 6] [Speed 62] [gap 6] [Master 62] [gap 6] [Min 22]
    let right_reserved = 218.0_f32;
    let bank_w = (total_w - right_reserved - 8.0).max(200.0);
    let slot_w = 72.0_f32;
    let track_h = (total_h - 46.0).clamp(72.0, 102.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // ── Left Scrollable Bank of Numbered Executor Faders ──
        ui.allocate_ui_with_layout(
            Vec2::new(bank_w, total_h),
            egui::Layout::left_to_right(egui::Align::TOP),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("ws_fader_dock_bank")
                    .max_width(bank_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            for (idx, fd) in faders.iter().enumerate() {
                                let accent = slot_accent(&fd.target_type);
                                let is_hot = fd.active || fd.flash;
                                let border = if is_hot { accent } else { MA_BORDER };
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(0x16, 0x1B, 0x24))
                                    .stroke(Stroke::new(if is_hot { 1.2_f32 } else { 1.0_f32 }, border))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(4, 3))
                                    .show(ui, |ui| {
                                        ui.set_width(slot_w - 8.0);
                                        ui.set_height(total_h - 8.0);
                                        ui.vertical_centered(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            // Top row: "{n} {short_label}" + numeric level (click to assign)
                                            let short_name: String = fd.label.chars().take(7).collect();
                                            let lbl_txt = format!("{} {}", idx + 1, short_name);
                                            let (hdr_rect, hdr_resp) = ui.allocate_exact_size(
                                                Vec2::new(slot_w - 10.0, 15.0),
                                                Sense::click(),
                                            );
                                            let hp = ui.painter();
                                            if hdr_resp.hovered() {
                                                hp.rect_filled(hdr_rect, CornerRadius::same(2), MA_KEY_HOVER);
                                            }
                                            hp.text(
                                                Pos2::new(hdr_rect.left() + 1.0, hdr_rect.center().y),
                                                Align2::LEFT_CENTER,
                                                &lbl_txt,
                                                FontId::proportional(9.2),
                                                if is_hot { accent } else { MA_TEXT },
                                            );
                                            hp.text(
                                                Pos2::new(hdr_rect.right() - 1.0, hdr_rect.center().y),
                                                Align2::RIGHT_CENTER,
                                                format!("{}", fd.level),
                                                FontId::monospace(8.5),
                                                if fd.level > 0 { accent } else { MA_DIM },
                                            );
                                            if hdr_resp
                                                .on_hover_text(format!("{}\nClic para asignar destino", fd.label))
                                                .clicked()
                                            {
                                                dock_state.editing_fader_id = Some(fd.id.clone());
                                                dock_state.edit_label = fd.label.clone();
                                                dock_state.edit_target_type = fd.target_type.clone();
                                                dock_state.edit_target_id = fd.target_id.clone().unwrap_or_default();
                                                dock_state.edit_mix_mode = fd.mix_mode.clone();
                                            }

                                            // Middle: Ladder vertical fader
                                            let mut lvl = fd.level as f32;
                                            let fresp = ladder_vslider(
                                                ui,
                                                &mut lvl,
                                                0.0..=100.0,
                                                slot_w - 12.0,
                                                track_h,
                                                accent,
                                                false,
                                                0.0,
                                            );
                                            let flvl_mact = MidiAction::FaderLevel { slot: idx };
                                            paint_midi_learn_overlay(ui.painter(), fresp.rect, midi_learn, &flvl_mact);
                                            let new_lvl = lvl.round() as u8;
                                            let mut next_lvl = new_lvl;
                                            let mut next_flash = fd.flash;
                                            let mut changed = !midi_learn.active && fresp.changed();
                                            if midi_learn.active && (fresp.clicked() || fresp.drag_started()) {
                                                *action = Some(FaderDockAction::ArmMidiLearn {
                                                    action: flvl_mact,
                                                    label: format!("Fader {} ({})", idx + 1, fd.label),
                                                });
                                            }

                                            // Bottom row: [>] [FL] [■]
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                let bw = (slot_w - 16.0) / 3.0;
                                                if mini_key(ui, "▶", Vec2::new(bw, 17.0), fd.level > 0, MA_GREEN)
                                                    .on_hover_text("Alternar 0% / 100%")
                                                    .clicked()
                                                    && !midi_learn.active
                                                {
                                                    next_lvl = if fd.level > 0 { 0 } else { 100 };
                                                    changed = true;
                                                }
                                                let (held, fl_btn_resp) = mini_flash_key(
                                                    ui,
                                                    "FL",
                                                    Vec2::new(bw, 17.0),
                                                    MA_YELLOW,
                                                    fd.flash,
                                                );
                                                let fflash_mact = MidiAction::FaderFlash { slot: idx };
                                                paint_midi_learn_overlay(ui.painter(), fl_btn_resp.rect, midi_learn, &fflash_mact);
                                                if midi_learn.active {
                                                    if fl_btn_resp.clicked() {
                                                        *action = Some(FaderDockAction::ArmMidiLearn {
                                                            action: fflash_mact,
                                                            label: format!("Flash Fader {}", idx + 1),
                                                        });
                                                    }
                                                } else if held != fd.flash {
                                                    next_flash = held;
                                                    changed = true;
                                                }
                                                if mini_key(ui, "■", Vec2::new(bw, 17.0), false, MA_RED)
                                                    .on_hover_text("Bajar a 0%")
                                                    .clicked()
                                                    && !midi_learn.active
                                                {
                                                    next_lvl = 0;
                                                    next_flash = false;
                                                    changed = true;
                                                }
                                            });

                                            if changed && action.is_none() {
                                                *action = Some(FaderDockAction::FaderLive {
                                                    fader_id: fd.id.clone(),
                                                    level: next_lvl,
                                                    flash: next_flash,
                                                });
                                            }
                                        });
                                    });
                            }
                        });
                    });
            },
        );

        // ── Slim Pages (P1-P4) + +/- Fader Bank Controls ──
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for pg in 0..4usize {
                let sel = pg == active_page;
                let pg_resp = mini_key(ui, &format!("P{}", pg + 1), Vec2::new(30.0, 16.0), sel, MA_CYAN)
                    .on_hover_text(format!("Página de faders {}", pg + 1));
                let pg_mact = MidiAction::FaderPage { page: pg };
                paint_midi_learn_overlay(ui.painter(), pg_resp.rect, midi_learn, &pg_mact);
                if pg_resp.clicked() {
                    if midi_learn.active {
                        *action = Some(FaderDockAction::ArmMidiLearn {
                            action: pg_mact,
                            label: format!("Página Faders P{}", pg + 1),
                        });
                    } else if !sel {
                        *action = Some(FaderDockAction::SwitchPage(pg));
                    }
                }
            }
            ui.add_space(4.0);
            if mini_key(ui, "+", Vec2::new(30.0, 22.0), false, MA_GREEN)
                .on_hover_text("Añadir slot de fader (máx. 16)")
                .clicked()
                && faders.len() < 16
            {
                *action = Some(FaderDockAction::AddSlot);
            }
            if mini_key(ui, "−", Vec2::new(30.0, 22.0), false, MA_RED)
                .on_hover_text("Quitar último fader (mín. 1)")
                .clicked()
                && faders.len() > 1
            {
                if let Some(last) = faders.last() {
                    *action = Some(FaderDockAction::RemoveSlot(last.id.clone()));
                }
            }
        });

        // Subtle vertical divider
        let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(2.0, total_h - 4.0), Sense::hover());
        ui.painter().rect_filled(sep_rect, CornerRadius::same(1), MA_BORDER);

        // ── Pinned Right: Speed Fader (Cyan) ──
        egui::Frame::new()
            .fill(Color32::from_rgb(0x13, 0x1D, 0x26))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 100)))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(4, 3))
            .show(ui, |ui| {
                ui.set_width(54.0);
                ui.set_height(total_h - 8.0);
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Speed").size(9.2).strong().color(MA_CYAN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{global_bpm:.0}"))
                                    .size(8.8)
                                    .monospace()
                                    .color(MA_CYAN),
                            );
                        });
                    });
                    let mut bpm = global_bpm as f32;
                    let bpm_resp = ladder_vslider(ui, &mut bpm, 40.0..=240.0, 50.0, track_h, MA_CYAN, true, 120.0);
                    let bpm_mact = MidiAction::Bpm;
                    paint_midi_learn_overlay(ui.painter(), bpm_resp.rect, midi_learn, &bpm_mact);
                    if midi_learn.active {
                        if bpm_resp.clicked() || bpm_resp.drag_started() {
                            *action = Some(FaderDockAction::ArmMidiLearn {
                                action: bpm_mact,
                                label: "BPM Global".to_string(),
                            });
                        }
                    } else if bpm_resp.changed() {
                        *action = Some(FaderDockAction::SetGlobalBpm(bpm.round() as f64));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let tap_resp = mini_key(ui, "TAP", Vec2::new(26.0, 17.0), false, MA_CYAN);
                        let tap_mact = MidiAction::TapTempo;
                        paint_midi_learn_overlay(ui.painter(), tap_resp.rect, midi_learn, &tap_mact);
                        if tap_resp.clicked() {
                            if midi_learn.active {
                                *action = Some(FaderDockAction::ArmMidiLearn {
                                    action: tap_mact,
                                    label: "Tap Tempo".to_string(),
                                });
                            } else {
                                *action = Some(FaderDockAction::TapBpm);
                            }
                        }
                        if mini_key(ui, "120", Vec2::new(24.0, 17.0), (global_bpm - 120.0).abs() < 0.5, MA_CYAN)
                            .on_hover_text("Fijar 120 BPM")
                            .clicked()
                            && !midi_learn.active
                        {
                            *action = Some(FaderDockAction::SetGlobalBpm(120.0));
                        }
                    });
                });
            });

        // ── Pinned Right: Master Fader (Gold/Amber) ──
        egui::Frame::new()
            .fill(Color32::from_rgb(0x1E, 0x1A, 0x12))
            .stroke(Stroke::new(
                1.0_f32,
                if blackout {
                    MA_RED
                } else {
                    Color32::from_rgba_unmultiplied(MA_YELLOW.r(), MA_YELLOW.g(), MA_YELLOW.b(), 110)
                },
            ))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(4, 3))
            .show(ui, |ui| {
                ui.set_width(54.0);
                ui.set_height(total_h - 8.0);
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Master").size(9.2).strong().color(MA_YELLOW));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{master_dimmer}"))
                                    .size(8.8)
                                    .monospace()
                                    .color(if blackout { MA_RED } else { MA_YELLOW }),
                            );
                        });
                    });
                    let mut m = master_dimmer as f32;
                    let mst_resp = ladder_vslider(ui, &mut m, 0.0..=100.0, 50.0, track_h, MA_YELLOW, true, 100.0);
                    let mst_mact = MidiAction::MasterDimmer;
                    paint_midi_learn_overlay(ui.painter(), mst_resp.rect, midi_learn, &mst_mact);
                    if midi_learn.active {
                        if mst_resp.clicked() || mst_resp.drag_started() {
                            *action = Some(FaderDockAction::ArmMidiLearn {
                                action: mst_mact,
                                label: "Master Dimmer".to_string(),
                            });
                        }
                    } else if mst_resp.changed() {
                        *action = Some(FaderDockAction::SetMasterDimmer(m.round() as u8));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let fl_resp = mini_key(ui, "FL", Vec2::new(25.0, 17.0), false, MA_YELLOW)
                            .on_hover_text("Full On todos los focos");
                        let fl_mact = MidiAction::FullOn;
                        paint_midi_learn_overlay(ui.painter(), fl_resp.rect, midi_learn, &fl_mact);
                        if fl_resp.clicked() {
                            if midi_learn.active {
                                *action = Some(FaderDockAction::ArmMidiLearn {
                                    action: fl_mact,
                                    label: "Full On".to_string(),
                                });
                            } else {
                                *action = Some(FaderDockAction::FullOnAll);
                            }
                        }
                        let bo_resp = mini_key(ui, "BO", Vec2::new(25.0, 17.0), blackout, MA_RED)
                            .on_hover_text("Blackout (Espacio)");
                        let bo_mact = MidiAction::BlackoutToggle;
                        paint_midi_learn_overlay(ui.painter(), bo_resp.rect, midi_learn, &bo_mact);
                        if bo_resp.clicked() {
                            if midi_learn.active {
                                *action = Some(FaderDockAction::ArmMidiLearn {
                                    action: bo_mact,
                                    label: "Blackout".to_string(),
                                });
                            } else {
                                *action = Some(FaderDockAction::ToggleBlackout);
                            }
                        }
                    });
                });
            });

        // ── Far-Right Minimize Toggle Strip ──
        let (min_rect, min_resp) = ui.allocate_exact_size(Vec2::new(20.0, total_h - 6.0), Sense::click());
        let mp = ui.painter();
        mp.rect(
            min_rect,
            CornerRadius::same(4),
            if min_resp.hovered() { MA_KEY_HOVER } else { MA_VOID },
            Stroke::new(1.0_f32, if min_resp.hovered() { MA_YELLOW } else { MA_BORDER }),
            StrokeKind::Inside,
        );
        let min_col = if min_resp.hovered() { MA_YELLOW } else { MA_MUTED };
        let c = min_rect.center();
        mp.line_segment(
            [Pos2::new(c.x - 4.0, c.y - 2.0), Pos2::new(c.x, c.y + 2.5)],
            Stroke::new(1.6_f32, min_col),
        );
        mp.line_segment(
            [Pos2::new(c.x, c.y + 2.5), Pos2::new(c.x + 4.0, c.y - 2.0)],
            Stroke::new(1.6_f32, min_col),
        );
        if min_resp.on_hover_text("Minimizar barra de faders").clicked() {
            dock_state.minimized = true;
        }
    });
}
