use crate::midi_engine::MidiEngine;
use crate::midi_map::{
    apc40_mk1_preset, apc40_mk2_preset, blank_machine_preset, generic_8_fader_preset,
    IncomingMidiMsg, MidiAction, MidiButtonMode, MidiControlBinding, MidiControlShape,
    MidiMsgKind, MidiStorePersisted, MIDI_ACTION_KINDS, MIDI_COLOR_SWATCH_LABELS,
};
use crate::types::{now_ms, ScenePreset};
use crate::ui::ma3_tools::{FixtureGroup, GROUP_COLOR_PALETTE};
use crate::ui::theme::{
    parse_hex_color, MA_AMBER, MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY,
    MA_MUTED, MA_PANEL, MA_RED, MA_SCREEN, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{status_led, tiny_badge};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};
use std::collections::HashMap;
use std::f32::consts::PI;

pub enum MidiViewAction {
    RefreshPorts,
    ConnectInput(String),
    DisconnectInput,
    ConnectOutput(String),
    DisconnectOutput,
    AutoConnectActiveMachine,
    SendApc40Init(u8),
    SaveStore,
    SimulateControl {
        action: MidiAction,
        value: u8,
        is_note_off: bool,
        invert: bool,
    },
}

pub struct MidiUiState {
    pub selected_control_id: Option<String>,
    pub learn_control_id: Option<String>,
    pub workspace_learn_mode: bool,
    pub learn_action_target: Option<(MidiAction, String)>,
    pub auto_select_from_hardware: bool,
    pub test_mode: bool,
    pub layout_edit_mode: bool,
    pub pending_delete_machine_id: Option<String>,
    pub new_machine_name: String,
    pub new_ctrl_shape: MidiControlShape,
    pub add_template_idx: usize,
    pub live_values: HashMap<String, u8>,
    pub last_hit_ms: HashMap<String, i64>,
    pub last_event: Option<(IncomingMidiMsg, i64)>,
    pub show_only_assigned_badges: bool,
}

impl Default for MidiUiState {
    fn default() -> Self {
        Self {
            selected_control_id: None,
            learn_control_id: None,
            workspace_learn_mode: false,
            learn_action_target: None,
            auto_select_from_hardware: true,
            test_mode: false,
            layout_edit_mode: false,
            pending_delete_machine_id: None,
            new_machine_name: String::new(),
            new_ctrl_shape: MidiControlShape::Pad,
            add_template_idx: 0,
            live_values: HashMap::new(),
            last_hit_ms: HashMap::new(),
            last_event: None,
            show_only_assigned_badges: false,
        }
    }
}

fn text_contrast(bg: Color32) -> Color32 {
    if bg.r() as u16 + bg.g() as u16 + bg.b() as u16 > 400 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_midi_view(
    ui: &mut egui::Ui,
    store: &mut MidiStorePersisted,
    engine: &MidiEngine,
    midi_ui: &mut MidiUiState,
    scenes: &[ScenePreset],
    groups: &[FixtureGroup],
) -> Vec<MidiViewAction> {
    let mut actions = Vec::new();
    let mut dirty = false;
    let now = now_ms();

    // ── Top Hardware Connection & Monitor Bar ──
    egui::Frame::new()
        .fill(MA_PANEL)
        .stroke(Stroke::new(1.0_f32, MA_BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                // Master MIDI enable toggle
                let en = store.enabled;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(if en { "MIDI ACTIVO" } else { "MIDI OFF" })
                                .size(10.0)
                                .strong()
                                .color(if en { Color32::BLACK } else { MA_MUTED }),
                        )
                        .fill(if en { MA_GREEN } else { MA_KEY }),
                    )
                    .clicked()
                {
                    store.enabled = !store.enabled;
                    dirty = true;
                }

                // Input port picker
                ui.label(egui::RichText::new("Entrada:").size(10.0).color(MA_MUTED));
                let cur_in = engine
                    .active_in_port
                    .clone()
                    .or_else(|| store.selected_in_port.clone())
                    .unwrap_or_else(|| "(Ninguna)".to_string());
                let mut next_in = cur_in.clone();
                egui::ComboBox::from_id_salt("midi_in_port_cb")
                    .width(175.0)
                    .selected_text(&cur_in)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut next_in, "(Ninguna)".to_string(), "(Ninguna)");
                        for p in &engine.in_ports {
                            ui.selectable_value(&mut next_in, p.clone(), p);
                        }
                    });
                if next_in != cur_in {
                    if next_in == "(Ninguna)" {
                        store.selected_in_port = None;
                        actions.push(MidiViewAction::DisconnectInput);
                    } else {
                        store.selected_in_port = Some(next_in.clone());
                        actions.push(MidiViewAction::ConnectInput(next_in));
                    }
                    dirty = true;
                }

                // Output port picker (LEDs / SysEx)
                ui.label(egui::RichText::new("Salida:").size(10.0).color(MA_MUTED));
                let cur_out = engine
                    .active_out_port
                    .clone()
                    .or_else(|| store.selected_out_port.clone())
                    .unwrap_or_else(|| "(Ninguna)".to_string());
                let mut next_out = cur_out.clone();
                egui::ComboBox::from_id_salt("midi_out_port_cb")
                    .width(175.0)
                    .selected_text(&cur_out)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut next_out, "(Ninguna)".to_string(), "(Ninguna)");
                        for p in &engine.out_ports {
                            ui.selectable_value(&mut next_out, p.clone(), p);
                        }
                    });
                if next_out != cur_out {
                    if next_out == "(Ninguna)" {
                        store.selected_out_port = None;
                        actions.push(MidiViewAction::DisconnectOutput);
                    } else {
                        store.selected_out_port = Some(next_out.clone());
                        actions.push(MidiViewAction::ConnectOutput(next_out));
                    }
                    dirty = true;
                }

                if ui.small_button("Refrescar").clicked() {
                    actions.push(MidiViewAction::RefreshPorts);
                }
                if ui
                    .small_button(egui::RichText::new("Auto-conectar").color(MA_CYAN))
                    .on_hover_text("Busca y conecta puertos que coincidan con la máquina activa")
                    .clicked()
                {
                    actions.push(MidiViewAction::AutoConnectActiveMachine);
                }

                if ui
                    .checkbox(&mut store.send_led_feedback, "LED Out")
                    .on_hover_text("Envía retroalimentación LED al controlador conectado")
                    .changed()
                {
                    dirty = true;
                }

                let active_tpl = store
                    .active_machine()
                    .and_then(|m| m.builtin_template.as_deref())
                    .unwrap_or("");
                if active_tpl == "apc40_mk1" || active_tpl == "apc40_mk2" {
                    let mode_byte = if active_tpl == "apc40_mk2" { 0x42 } else { 0x41 };
                    if ui
                        .add_enabled(
                            engine.is_output_connected(),
                            egui::Button::new(
                                egui::RichText::new("Init APC40 LEDs")
                                    .size(9.5)
                                    .strong()
                                    .color(MA_YELLOW),
                            )
                            .fill(MA_KEY),
                        )
                        .on_hover_text("Envía SysEx oficial Akai para control directo de LEDs")
                        .clicked()
                    {
                        actions.push(MidiViewAction::SendApc40Init(mode_byte));
                    }
                }

                let led_col = if engine.is_input_connected() {
                    MA_GREEN
                } else if engine.last_error.is_some() {
                    MA_RED
                } else {
                    MA_MUTED
                };
                status_led(
                    ui,
                    engine.is_input_connected(),
                    led_col,
                    if engine.is_input_connected() {
                        "Conectado"
                    } else {
                        "Sin señal"
                    },
                );

                // Live incoming event badge
                let ev_txt = match midi_ui.last_event {
                    Some((ev, ts)) if now - ts < 10_000 => ev.format_short(),
                    _ => "Esperando MIDI...".to_string(),
                };
                tiny_badge(
                    ui,
                    &ev_txt,
                    if midi_ui
                        .last_event
                        .map(|(_, ts)| now - ts < 700)
                        .unwrap_or(false)
                    {
                        MA_YELLOW
                    } else {
                        MA_DIM
                    },
                );
            });
            if let Some(ref err) = engine.last_error {
                ui.add_space(2.0);
                ui.label(egui::RichText::new(err).size(10.0).color(MA_RED));
            }
        });

    ui.add_space(6.0);

    // ── Main 3-Column Layout: Machines List | Interactive Preview | Control Inspector ──
    let avail_h = ui.available_height().max(320.0);
    let total_w = ui.available_width();
    let left_w = 248.0_f32;
    let right_w = 286.0_f32;
    let center_w = (total_w - left_w - right_w - 20.0).max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // ─────────────────────────────────────────────
        // Column 1: Machine Library (Load / Create / Edit / Save / Delete)
        // ─────────────────────────────────────────────
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::Frame::new()
                    .fill(MA_PANEL)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(left_w - 18.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("MÁQUINAS MIDI")
                                    .size(10.5)
                                    .strong()
                                    .color(MA_CYAN),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Guardar")
                                                    .size(9.5)
                                                    .strong()
                                                    .color(Color32::BLACK),
                                            )
                                            .fill(MA_GREEN),
                                        )
                                        .on_hover_text("Guardar todas las máquinas en midi-mappings.json")
                                        .clicked()
                                    {
                                        actions.push(MidiViewAction::SaveStore);
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);

                        // Load built-in template bar
                        let tpl_names = ["APC40 Mk1", "APC40 Mk2", "8 Faders Genérico"];
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            egui::ComboBox::from_id_salt("midi_tpl_picker")
                                .width(134.0)
                                .selected_text(tpl_names[midi_ui.add_template_idx.min(2)])
                                .show_ui(ui, |ui| {
                                    for (idx, tname) in tpl_names.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut midi_ui.add_template_idx,
                                            idx,
                                            *tname,
                                        );
                                    }
                                });
                            if ui
                                .small_button(egui::RichText::new("+ Cargar").color(MA_YELLOW))
                                .on_hover_text("Añadir una copia nueva de la plantilla seleccionada")
                                .clicked()
                            {
                                let mut profile = match midi_ui.add_template_idx {
                                    0 => {
                                        let mut p = apc40_mk1_preset();
                                        p.id = store.next_machine_id("machine-apc40-mk1");
                                        p.name = format!("APC40 Mk1 #{}", store.machines.len() + 1);
                                        p
                                    }
                                    1 => {
                                        let mut p = apc40_mk2_preset();
                                        p.id = store.next_machine_id("machine-apc40-mk2");
                                        p.name = format!("APC40 Mk2 #{}", store.machines.len() + 1);
                                        p
                                    }
                                    _ => {
                                        let id = store.next_machine_id("machine-generic");
                                        generic_8_fader_preset(id)
                                    }
                                };
                                let new_id = profile.id.clone();
                                if profile.port_hint.is_empty() {
                                    profile.port_hint = String::new();
                                }
                                store.machines.push(profile);
                                store.active_machine_id = Some(new_id);
                                midi_ui.selected_control_id = None;
                                midi_ui.learn_control_id = None;
                                dirty = true;
                            }
                        });

                        // Create blank machine
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.add_sized(
                                [146.0, 20.0],
                                egui::TextEdit::singleline(&mut midi_ui.new_machine_name)
                                    .hint_text("Nombre nueva máquina..."),
                            );
                            if ui
                                .small_button(egui::RichText::new("+ Nueva").color(MA_CYAN))
                                .clicked()
                            {
                                let name = if midi_ui.new_machine_name.trim().is_empty() {
                                    format!("Máquina {}", store.machines.len() + 1)
                                } else {
                                    midi_ui.new_machine_name.trim().to_string()
                                };
                                let id = store.next_machine_id("machine-custom");
                                store
                                    .machines
                                    .push(blank_machine_preset(id.clone(), name));
                                store.active_machine_id = Some(id);
                                midi_ui.new_machine_name.clear();
                                midi_ui.selected_control_id = None;
                                midi_ui.learn_control_id = None;
                                dirty = true;
                            }
                        });

                        ui.add_space(6.0);
                        ui.separator();

                        // Machine list
                        let mut select_machine: Option<String> = None;
                        let mut dup_machine: Option<String> = None;
                        let mut del_machine: Option<String> = None;
                        let active_id_snap = store.active_machine_id.clone();
                        let machines_snap = store.machines.clone();

                        egui::ScrollArea::vertical()
                            .id_salt("midi_machines_list")
                            .max_height((avail_h * 0.34).clamp(110.0, 240.0))
                            .show(ui, |ui| {
                                for m in &machines_snap {
                                    let is_active = active_id_snap.as_deref() == Some(m.id.as_str());
                                    let assigned =
                                        m.controls.iter().filter(|c| c.action.is_assigned()).count();
                                    let frame = egui::Frame::new()
                                        .fill(if is_active {
                                            Color32::from_rgb(0x16, 0x26, 0x33)
                                        } else {
                                            MA_VOID
                                        })
                                        .stroke(Stroke::new(
                                            if is_active { 1.4_f32 } else { 1.0_f32 },
                                            if is_active { MA_CYAN } else { MA_BORDER },
                                        ))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(6, 5));
                                    let resp = frame
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&m.name)
                                                            .size(10.5)
                                                            .strong()
                                                            .color(if is_active {
                                                                Color32::WHITE
                                                            } else {
                                                                MA_TEXT
                                                            }),
                                                    );
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{} · {}/{} asig.",
                                                            if m.vendor.is_empty() {
                                                                "MIDI"
                                                            } else {
                                                                &m.vendor
                                                            },
                                                            assigned,
                                                            m.controls.len()
                                                        ))
                                                        .size(9.0)
                                                        .color(MA_DIM),
                                                    );
                                                });
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());
                                    if resp.clicked() {
                                        select_machine = Some(m.id.clone());
                                    }
                                    ui.add_space(3.0);
                                }
                            });

                        if let Some(sid) = select_machine {
                            store.active_machine_id = Some(sid);
                            midi_ui.selected_control_id = None;
                            midi_ui.learn_control_id = None;
                            midi_ui.pending_delete_machine_id = None;
                            dirty = true;
                        }

                        ui.add_space(4.0);
                        ui.separator();

                        // Active machine properties editor + actions
                        if let Some(active_id) = store.active_machine_id.clone() {
                            if let Some(m) = store.active_machine_mut() {
                                ui.label(
                                    egui::RichText::new("PROPIEDADES")
                                        .size(9.5)
                                        .strong()
                                        .color(MA_MUTED),
                                );
                                egui::Grid::new("midi_machine_props")
                                    .num_columns(2)
                                    .spacing([6.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new("Nombre").size(9.5).color(MA_DIM));
                                        if ui
                                            .add_sized(
                                                [152.0, 19.0],
                                                egui::TextEdit::singleline(&mut m.name),
                                            )
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                        ui.end_row();

                                        ui.label(egui::RichText::new("Marca").size(9.5).color(MA_DIM));
                                        if ui
                                            .add_sized(
                                                [152.0, 19.0],
                                                egui::TextEdit::singleline(&mut m.vendor),
                                            )
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                        ui.end_row();

                                        ui.label(egui::RichText::new("Puerto").size(9.5).color(MA_DIM));
                                        if ui
                                            .add_sized(
                                                [152.0, 19.0],
                                                egui::TextEdit::singleline(&mut m.port_hint)
                                                    .hint_text("Ej. APC40"),
                                            )
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                        ui.end_row();

                                        ui.label(egui::RichText::new("Proporción").size(9.5).color(MA_DIM));
                                        if ui
                                            .add(egui::Slider::new(&mut m.aspect_ratio, 1.0..=2.6))
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                        ui.end_row();
                                    });

                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                                    if ui.small_button("Duplicar").clicked() {
                                        dup_machine = Some(active_id.clone());
                                    }
                                    let confirming = midi_ui
                                        .pending_delete_machine_id
                                        .as_deref()
                                        == Some(active_id.as_str());
                                    if confirming {
                                        if ui
                                            .small_button(egui::RichText::new("Sí, borrar").color(MA_RED))
                                            .clicked()
                                        {
                                            del_machine = Some(active_id.clone());
                                        }
                                        if ui.small_button("No").clicked() {
                                            midi_ui.pending_delete_machine_id = None;
                                        }
                                    } else if ui
                                        .small_button(egui::RichText::new("Eliminar").color(MA_RED))
                                        .clicked()
                                    {
                                        midi_ui.pending_delete_machine_id = Some(active_id.clone());
                                    }
                                });

                                ui.add_space(6.0);
                                ui.separator();
                                ui.label(
                                    egui::RichText::new("AÑADIR CONTROL A LA VISTA")
                                        .size(9.5)
                                        .strong()
                                        .color(MA_MUTED),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    egui::ComboBox::from_id_salt("midi_new_ctrl_shape")
                                        .width(126.0)
                                        .selected_text(midi_ui.new_ctrl_shape.label())
                                        .show_ui(ui, |ui| {
                                            for s in [
                                                MidiControlShape::Pad,
                                                MidiControlShape::Button,
                                                MidiControlShape::Knob,
                                                MidiControlShape::Fader,
                                                MidiControlShape::Crossfader,
                                            ] {
                                                ui.selectable_value(
                                                    &mut midi_ui.new_ctrl_shape,
                                                    s,
                                                    s.label(),
                                                );
                                            }
                                        });
                                    if ui
                                        .small_button(egui::RichText::new("+ Añadir").color(MA_GREEN))
                                        .clicked()
                                    {
                                        let shape = midi_ui.new_ctrl_shape;
                                        let (w, h, kind) = match shape {
                                            MidiControlShape::Pad => (0.06, 0.07, MidiMsgKind::Note),
                                            MidiControlShape::Button => (0.06, 0.05, MidiMsgKind::Note),
                                            MidiControlShape::Knob => (0.06, 0.10, MidiMsgKind::Cc),
                                            MidiControlShape::Fader => (0.05, 0.18, MidiMsgKind::Cc),
                                            MidiControlShape::Crossfader => (0.20, 0.08, MidiMsgKind::Cc),
                                        };
                                        let idx = m.controls.len() + 1;
                                        let new_cid = format!("ctrl-{}-{idx}", now_ms());
                                        m.controls.push(MidiControlBinding {
                                            id: new_cid.clone(),
                                            label: format!("{} {idx}", shape.label()),
                                            shape,
                                            x: 0.46,
                                            y: 0.44,
                                            w,
                                            h,
                                            channel: 0,
                                            msg_kind: kind,
                                            number: (idx % 127) as u8,
                                            action: MidiAction::None,
                                            button_mode: MidiButtonMode::Trigger,
                                            invert: false,
                                            led_color_hex: "#00E5FF".to_string(),
                                            group_section: "Custom".to_string(),
                                        });
                                        midi_ui.selected_control_id = Some(new_cid);
                                        dirty = true;
                                    }
                                });
                            }
                        }

                        if let Some(did) = dup_machine {
                            if let Some(src) = store.machines.iter().find(|m| m.id == did).cloned() {
                                let new_id = store.next_machine_id("machine-copy");
                                let mut copy = src;
                                copy.id = new_id.clone();
                                copy.name = format!("{} (copia)", copy.name);
                                store.machines.push(copy);
                                store.active_machine_id = Some(new_id);
                                dirty = true;
                            }
                        }
                        if let Some(rm_id) = del_machine {
                            store.machines.retain(|m| m.id != rm_id);
                            store.active_machine_id = store.machines.first().map(|m| m.id.clone());
                            midi_ui.pending_delete_machine_id = None;
                            midi_ui.selected_control_id = None;
                            midi_ui.learn_control_id = None;
                            dirty = true;
                        }
                    });
            },
        );

        // ─────────────────────────────────────────────
        // Column 2: Interactive Hardware Preview Canvas
        // ─────────────────────────────────────────────
        ui.allocate_ui_with_layout(
            Vec2::new(center_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::Frame::new()
                    .fill(MA_PANEL)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        // Preview mode bar
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 3.0);
                            let m_name = store
                                .active_machine()
                                .map(|m| m.name.as_str())
                                .unwrap_or("Sin máquina");
                            ui.label(
                                egui::RichText::new(format!("VISTA PREVIA · {m_name}"))
                                    .size(10.5)
                                    .strong()
                                    .color(MA_YELLOW),
                            );
                            ui.checkbox(&mut midi_ui.auto_select_from_hardware, "Auto-selec. hardware")
                                .on_hover_text("Al mover/pulsar un control físico, se selecciona en la vista previa");
                            ui.checkbox(&mut midi_ui.test_mode, "Modo Probar")
                                .on_hover_text("Haz clic o arrastra en la vista previa para disparar las acciones reales");
                            ui.checkbox(&mut midi_ui.layout_edit_mode, "Editar diseño")
                                .on_hover_text("Arrastra controles para recolocarlos en el chasis");
                        });
                        ui.label(
                            egui::RichText::new(
                                "Clic: seleccionar y asignar · Shift+Clic / Clic der.: MIDI Learn · Mueve tu APC40 para resaltar el control",
                            )
                            .size(9.0)
                            .color(MA_DIM),
                        );
                        ui.add_space(6.0);

                        let canvas_avail_w = ui.available_width().max(260.0);
                        let canvas_avail_h = (ui.available_height() - 6.0).max(200.0);
                        let aspect = store
                            .active_machine()
                            .map(|m| m.aspect_ratio.clamp(1.0, 2.6))
                            .unwrap_or(1.72);
                        let (cw, ch) = if canvas_avail_w / aspect <= canvas_avail_h {
                            (canvas_avail_w, canvas_avail_w / aspect)
                        } else {
                            (canvas_avail_h * aspect, canvas_avail_h)
                        };

                        let (outer_rect, _) = ui.allocate_exact_size(
                            Vec2::new(canvas_avail_w, canvas_avail_h),
                            Sense::hover(),
                        );
                        let chassis_rect = Rect::from_center_size(
                            outer_rect.center(),
                            Vec2::new(cw, ch),
                        );

                        // Outer metallic surface
                        let p = ui.painter_at(outer_rect);
                        p.rect(
                            outer_rect,
                            CornerRadius::same(6),
                            MA_SCREEN,
                            Stroke::new(1.0_f32, MA_BORDER),
                            StrokeKind::Inside,
                        );
                        p.rect(
                            chassis_rect,
                            CornerRadius::same(10),
                            Color32::from_rgb(0x14, 0x18, 0x1F),
                            Stroke::new(2.0_f32, Color32::from_rgb(0x36, 0x41, 0x52)),
                            StrokeKind::Inside,
                        );
                        // Subtle top accent bevel
                        p.line_segment(
                            [
                                Pos2::new(chassis_rect.left() + 12.0, chassis_rect.top() + 3.0),
                                Pos2::new(chassis_rect.right() - 12.0, chassis_rect.top() + 3.0),
                            ],
                            Stroke::new(1.5_f32, Color32::from_rgb(0x2A, 0x35, 0x44)),
                        );

                        let Some(active_machine_snap) = store.active_machine().cloned() else {
                            p.text(
                                chassis_rect.center(),
                                Align2::CENTER_CENTER,
                                "Selecciona o crea una máquina MIDI en la izquierda.",
                                FontId::proportional(12.0),
                                MA_DIM,
                            );
                            return;
                        };

                        // Chassis title engraving
                        p.text(
                            Pos2::new(chassis_rect.left() + 14.0, chassis_rect.top() + 12.0),
                            Align2::LEFT_CENTER,
                            active_machine_snap.name.to_uppercase(),
                            FontId::monospace(8.5),
                            Color32::from_rgb(0x64, 0x74, 0x8B),
                        );

                        let mut dragged_ctrl: Option<(String, f32, f32)> = None;
                        let shift_held = ui.input(|i| i.modifiers.shift);

                        for ctrl in &active_machine_snap.controls {
                            let cr = Rect::from_min_size(
                                Pos2::new(
                                    chassis_rect.left() + ctrl.x * chassis_rect.width(),
                                    chassis_rect.top() + ctrl.y * chassis_rect.height(),
                                ),
                                Vec2::new(
                                    (ctrl.w * chassis_rect.width()).max(14.0),
                                    (ctrl.h * chassis_rect.height()).max(14.0),
                                ),
                            );
                            let sense = if midi_ui.layout_edit_mode
                                || (midi_ui.test_mode && ctrl.shape.is_continuous())
                            {
                                Sense::click_and_drag()
                            } else {
                                Sense::click()
                            };
                            let resp = ui.interact(
                                cr,
                                ui.id().with(("midi_preview_ctrl", &active_machine_snap.id, &ctrl.id)),
                                sense,
                            );

                            let is_sel = midi_ui.selected_control_id.as_deref()
                                == Some(ctrl.id.as_str());
                            let is_learning = midi_ui.learn_control_id.as_deref()
                                == Some(ctrl.id.as_str());
                            let val = midi_ui
                                .live_values
                                .get(&ctrl.id)
                                .copied()
                                .unwrap_or(if ctrl.shape.is_continuous() { 64 } else { 0 });
                            let hit_age = midi_ui
                                .last_hit_ms
                                .get(&ctrl.id)
                                .map(|t| now - *t)
                                .unwrap_or(99_999);
                            let is_flashing = hit_age < 260;
                            let led_col = parse_hex_color(&ctrl.led_color_hex, MA_CYAN);
                            let assigned = ctrl.action.is_assigned();

                            draw_control_preview(
                                &p,
                                cr,
                                ctrl,
                                val,
                                led_col,
                                assigned,
                                is_sel,
                                is_learning,
                                is_flashing,
                                resp.hovered(),
                                midi_ui.show_only_assigned_badges,
                            );

                            let tip = format!(
                                "{}\nCH {} · {} {}\nAcción: {}\nClic: editar · Shift/Der.: MIDI Learn",
                                ctrl.label,
                                ctrl.channel + 1,
                                ctrl.msg_kind.label(),
                                ctrl.number,
                                ctrl.action.display_name()
                            );
                            let resp = resp.on_hover_text(tip);

                            if midi_ui.layout_edit_mode && resp.dragged() {
                                let d = resp.drag_delta();
                                let nx = (ctrl.x + d.x / chassis_rect.width())
                                    .clamp(0.01, (1.0 - ctrl.w).max(0.02));
                                let ny = (ctrl.y + d.y / chassis_rect.height())
                                    .clamp(0.01, (1.0 - ctrl.h).max(0.02));
                                dragged_ctrl = Some((ctrl.id.clone(), nx, ny));
                            } else if midi_ui.test_mode
                                && ctrl.shape.is_continuous()
                                && (resp.dragged() || resp.clicked())
                            {
                                if let Some(ptr) = resp.interact_pointer_pos() {
                                    let norm = match ctrl.shape {
                                        MidiControlShape::Crossfader => {
                                            ((ptr.x - cr.left()) / cr.width()).clamp(0.0, 1.0)
                                        }
                                        _ => (1.0 - (ptr.y - cr.top()) / cr.height()).clamp(0.0, 1.0),
                                    };
                                    let v = (norm * 127.0).round() as u8;
                                    midi_ui.live_values.insert(ctrl.id.clone(), v);
                                    midi_ui.last_hit_ms.insert(ctrl.id.clone(), now);
                                    if assigned {
                                        actions.push(MidiViewAction::SimulateControl {
                                            action: ctrl.action.clone(),
                                            value: v,
                                            is_note_off: false,
                                            invert: ctrl.invert,
                                        });
                                    }
                                }
                            } else if resp.secondary_clicked() || (shift_held && resp.clicked()) {
                                midi_ui.selected_control_id = Some(ctrl.id.clone());
                                midi_ui.learn_control_id = Some(ctrl.id.clone());
                            } else if resp.clicked() {
                                midi_ui.selected_control_id = Some(ctrl.id.clone());
                                if midi_ui.test_mode && !ctrl.shape.is_continuous() && assigned {
                                    midi_ui.last_hit_ms.insert(ctrl.id.clone(), now);
                                    midi_ui.live_values.insert(ctrl.id.clone(), 127);
                                    actions.push(MidiViewAction::SimulateControl {
                                        action: ctrl.action.clone(),
                                        value: 127,
                                        is_note_off: false,
                                        invert: ctrl.invert,
                                    });
                                }
                            }
                        }

                        if let Some((cid, nx, ny)) = dragged_ctrl {
                            if let Some(m) = store.active_machine_mut() {
                                if let Some(c) = m.controls.iter_mut().find(|x| x.id == cid) {
                                    c.x = nx;
                                    c.y = ny;
                                    dirty = true;
                                }
                            }
                        }
                    });
            },
        );

        // ─────────────────────────────────────────────
        // Column 3: Control Inspector & MIDI Learn
        // ─────────────────────────────────────────────
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::Frame::new()
                    .fill(MA_PANEL)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(right_w - 18.0);
                        ui.label(
                            egui::RichText::new("ASIGNACIÓN / INSPECTOR")
                                .size(10.5)
                                .strong()
                                .color(MA_CYAN),
                        );
                        ui.add_space(4.0);

                        let Some(sel_id) = midi_ui.selected_control_id.clone() else {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(
                                    "Haz clic en un pad, botón, knob o fader de la vista previa (o muévelo en tu APC40) para editar su asignación.",
                                )
                                .size(10.5)
                                .color(MA_DIM),
                            );
                            return;
                        };

                        let mut dup_ctrl = false;
                        let mut del_ctrl = false;

                        if let Some(m) = store.active_machine_mut() {
                            if let Some(ctrl) = m.controls.iter_mut().find(|c| c.id == sel_id) {
                                // Big MIDI LEARN button
                                let learning = midi_ui.learn_control_id.as_deref()
                                    == Some(ctrl.id.as_str());
                                let learn_lbl = if learning {
                                    "ESPERANDO SEÑAL... (Cancelar)"
                                } else {
                                    "MIDI LEARN (pulsar/mover)"
                                };
                                if ui
                                    .add_sized(
                                        [right_w - 22.0, 28.0],
                                        egui::Button::new(
                                            egui::RichText::new(learn_lbl)
                                                .size(10.5)
                                                .strong()
                                                .color(if learning {
                                                    Color32::WHITE
                                                } else {
                                                    Color32::BLACK
                                                }),
                                        )
                                        .fill(if learning { MA_RED } else { MA_YELLOW }),
                                    )
                                    .clicked()
                                {
                                    if learning {
                                        midi_ui.learn_control_id = None;
                                    } else {
                                        midi_ui.learn_control_id = Some(ctrl.id.clone());
                                    }
                                }
                                ui.add_space(6.0);

                                egui::ScrollArea::vertical()
                                    .id_salt("midi_ctrl_inspector_scroll")
                                    .max_height((avail_h - 90.0).max(160.0))
                                    .show(ui, |ui| {
                                        egui::Grid::new("midi_ctrl_props")
                                            .num_columns(2)
                                            .spacing([6.0, 5.0])
                                            .show(ui, |ui| {
                                                ui.label(egui::RichText::new("Etiqueta").size(9.5).color(MA_DIM));
                                                if ui
                                                    .add_sized(
                                                        [166.0, 19.0],
                                                        egui::TextEdit::singleline(&mut ctrl.label),
                                                    )
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                ui.end_row();

                                                ui.label(egui::RichText::new("Sección").size(9.5).color(MA_DIM));
                                                if ui
                                                    .add_sized(
                                                        [166.0, 19.0],
                                                        egui::TextEdit::singleline(&mut ctrl.group_section),
                                                    )
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                ui.end_row();

                                                ui.label(egui::RichText::new("Forma").size(9.5).color(MA_DIM));
                                                egui::ComboBox::from_id_salt("midi_insp_shape")
                                                    .width(156.0)
                                                    .selected_text(ctrl.shape.label())
                                                    .show_ui(ui, |ui| {
                                                        for s in [
                                                            MidiControlShape::Pad,
                                                            MidiControlShape::Button,
                                                            MidiControlShape::Knob,
                                                            MidiControlShape::Fader,
                                                            MidiControlShape::Crossfader,
                                                        ] {
                                                            if ui
                                                                .selectable_value(
                                                                    &mut ctrl.shape,
                                                                    s,
                                                                    s.label(),
                                                                )
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                                ui.end_row();

                                                ui.label(egui::RichText::new("Tipo MIDI").size(9.5).color(MA_DIM));
                                                egui::ComboBox::from_id_salt("midi_insp_kind")
                                                    .width(156.0)
                                                    .selected_text(ctrl.msg_kind.label())
                                                    .show_ui(ui, |ui| {
                                                        for k in [
                                                            MidiMsgKind::Note,
                                                            MidiMsgKind::Cc,
                                                            MidiMsgKind::PitchBend,
                                                        ] {
                                                            if ui
                                                                .selectable_value(
                                                                    &mut ctrl.msg_kind,
                                                                    k,
                                                                    k.label(),
                                                                )
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                                ui.end_row();

                                                ui.label(egui::RichText::new("Canal").size(9.5).color(MA_DIM));
                                                let mut ch_disp = (ctrl.channel + 1).clamp(1, 16);
                                                if ui
                                                    .add(egui::DragValue::new(&mut ch_disp).range(1..=16))
                                                    .changed()
                                                {
                                                    ctrl.channel = ch_disp.saturating_sub(1);
                                                    dirty = true;
                                                }
                                                ui.end_row();

                                                ui.label(egui::RichText::new("Número").size(9.5).color(MA_DIM));
                                                if ui
                                                    .add(egui::DragValue::new(&mut ctrl.number).range(0..=127))
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                ui.end_row();

                                                if !ctrl.shape.is_continuous() {
                                                    ui.label(egui::RichText::new("Modo").size(9.5).color(MA_DIM));
                                                    egui::ComboBox::from_id_salt("midi_insp_bmode")
                                                        .width(156.0)
                                                        .selected_text(ctrl.button_mode.label())
                                                        .show_ui(ui, |ui| {
                                                            for bm in [
                                                                MidiButtonMode::Trigger,
                                                                MidiButtonMode::Toggle,
                                                                MidiButtonMode::Momentary,
                                                            ] {
                                                                if ui
                                                                    .selectable_value(
                                                                        &mut ctrl.button_mode,
                                                                        bm,
                                                                        bm.label(),
                                                                    )
                                                                    .changed()
                                                                {
                                                                    dirty = true;
                                                                }
                                                            }
                                                        });
                                                    ui.end_row();
                                                }

                                                ui.label(egui::RichText::new("Invertir").size(9.5).color(MA_DIM));
                                                if ui
                                                    .checkbox(&mut ctrl.invert, "Invertir valor")
                                                    .changed()
                                                {
                                                    dirty = true;
                                                }
                                                ui.end_row();
                                            });

                                        ui.add_space(6.0);
                                        ui.separator();

                                        ui.label(
                                            egui::RichText::new("ACCIÓN DE CONSOLA")
                                                .size(9.5)
                                                .strong()
                                                .color(MA_YELLOW),
                                        );
                                        let cur_key = ctrl.action.kind_key();
                                        let cur_lbl = MIDI_ACTION_KINDS
                                            .iter()
                                            .find(|(k, _)| *k == cur_key)
                                            .map(|(_, l)| *l)
                                            .unwrap_or("Sin asignar");
                                        let mut new_key = cur_key.to_string();
                                        egui::ComboBox::from_id_salt("midi_insp_action_kind")
                                            .width(right_w - 28.0)
                                            .selected_text(cur_lbl)
                                            .show_ui(ui, |ui| {
                                                for (k, l) in MIDI_ACTION_KINDS {
                                                    ui.selectable_value(
                                                        &mut new_key,
                                                        (*k).to_string(),
                                                        *l,
                                                    );
                                                }
                                            });
                                        if new_key != cur_key {
                                            ctrl.action = MidiAction::from_kind_key(&new_key);
                                            dirty = true;
                                        }

                                        // Dynamic action parameter selector
                                        ui.add_space(4.0);
                                        match &mut ctrl.action {
                                            MidiAction::SceneIndex { index } => {
                                                let mut disp = *index + 1;
                                                ui.horizontal(|ui| {
                                                    ui.label("Escena #:");
                                                    if ui.add(egui::DragValue::new(&mut disp).range(1..=64)).changed() {
                                                        *index = disp - 1;
                                                        dirty = true;
                                                    }
                                                });
                                            }
                                            MidiAction::SceneId { scene_id } => {
                                                let cur_name = scenes
                                                    .iter()
                                                    .find(|s| s.id == *scene_id)
                                                    .map(|s| s.name.clone())
                                                    .unwrap_or_else(|| "(Elegir escena)".into());
                                                egui::ComboBox::from_id_salt("midi_insp_scene_id")
                                                    .width(right_w - 28.0)
                                                    .selected_text(cur_name)
                                                    .show_ui(ui, |ui| {
                                                        for s in scenes {
                                                            if ui
                                                                .selectable_value(
                                                                    scene_id,
                                                                    s.id.clone(),
                                                                    &s.name,
                                                                )
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            MidiAction::GroupSelectIndex { index }
                                            | MidiAction::GroupDimmerIndex { index } => {
                                                let mut disp = *index + 1;
                                                ui.horizontal(|ui| {
                                                    ui.label("Grupo G#:");
                                                    if ui.add(egui::DragValue::new(&mut disp).range(1..=32)).changed() {
                                                        *index = disp - 1;
                                                        dirty = true;
                                                    }
                                                });
                                            }
                                            MidiAction::GroupIdSelect { group_id } => {
                                                let cur_name = groups
                                                    .iter()
                                                    .find(|g| g.id == *group_id)
                                                    .map(|g| g.name.clone())
                                                    .unwrap_or_else(|| "(Elegir grupo)".into());
                                                egui::ComboBox::from_id_salt("midi_insp_group_id")
                                                    .width(right_w - 28.0)
                                                    .selected_text(cur_name)
                                                    .show_ui(ui, |ui| {
                                                        for g in groups {
                                                            if ui
                                                                .selectable_value(
                                                                    group_id,
                                                                    g.id.clone(),
                                                                    &g.name,
                                                                )
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            MidiAction::FaderLevel { slot }
                                            | MidiAction::FaderFlash { slot } => {
                                                let mut disp = *slot + 1;
                                                ui.horizontal(|ui| {
                                                    ui.label("Fader MA3 (1-8):");
                                                    if ui.add(egui::DragValue::new(&mut disp).range(1..=8)).changed() {
                                                        *slot = disp - 1;
                                                        dirty = true;
                                                    }
                                                });
                                            }
                                            MidiAction::FaderPage { page } => {
                                                let mut disp = *page + 1;
                                                ui.horizontal(|ui| {
                                                    ui.label("Página (1-4):");
                                                    if ui.add(egui::DragValue::new(&mut disp).range(1..=4)).changed() {
                                                        *page = disp - 1;
                                                        dirty = true;
                                                    }
                                                });
                                            }
                                            MidiAction::MacroIndex { index } => {
                                                let mut disp = *index + 1;
                                                ui.horizontal(|ui| {
                                                    ui.label("Macro M#:");
                                                    if ui.add(egui::DragValue::new(&mut disp).range(1..=32)).changed() {
                                                        *index = disp - 1;
                                                        dirty = true;
                                                    }
                                                });
                                            }
                                            MidiAction::ColorSwatch { index } => {
                                                let cur_lbl = MIDI_COLOR_SWATCH_LABELS
                                                    .get(*index)
                                                    .copied()
                                                    .unwrap_or("Color");
                                                egui::ComboBox::from_id_salt("midi_insp_swatch")
                                                    .width(right_w - 28.0)
                                                    .selected_text(cur_lbl)
                                                    .show_ui(ui, |ui| {
                                                        for (i, lbl) in
                                                            MIDI_COLOR_SWATCH_LABELS.iter().enumerate()
                                                        {
                                                            if ui
                                                                .selectable_value(index, i, *lbl)
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            MidiAction::FxLevel { rack } => {
                                                egui::ComboBox::from_id_salt("midi_insp_fx_rack")
                                                    .width(right_w - 28.0)
                                                    .selected_text(rack.to_uppercase())
                                                    .show_ui(ui, |ui| {
                                                        for r in ["color", "move", "beam", "optics"] {
                                                            if ui
                                                                .selectable_value(
                                                                    rack,
                                                                    r.to_string(),
                                                                    r.to_uppercase(),
                                                                )
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            MidiAction::SwitchTab { tab } => {
                                                let tab_names = [
                                                    "F1 ESCENAS",
                                                    "F2 MANUAL",
                                                    "F3 FX",
                                                    "F4 CUELISTS",
                                                    "F5 WORKSPACE",
                                                    "F6 PATCH/NET",
                                                    "F7 MIDI",
                                                ];
                                                egui::ComboBox::from_id_salt("midi_insp_tab")
                                                    .width(right_w - 28.0)
                                                    .selected_text(tab_names[(*tab).min(6)])
                                                    .show_ui(ui, |ui| {
                                                        for (i, tn) in tab_names.iter().enumerate() {
                                                            if ui
                                                                .selectable_value(tab, i, *tn)
                                                                .changed()
                                                            {
                                                                dirty = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            _ => {}
                                        }

                                        ui.add_space(6.0);
                                        ui.separator();

                                        // LED color swatches
                                        ui.label(
                                            egui::RichText::new("COLOR LED EN VISTA PREVIA")
                                                .size(9.5)
                                                .strong()
                                                .color(MA_MUTED),
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                            for (cname, hex) in GROUP_COLOR_PALETTE {
                                                let c = parse_hex_color(hex, MA_CYAN);
                                                let active_c =
                                                    ctrl.led_color_hex.eq_ignore_ascii_case(hex);
                                                let (sr, sr_resp) = ui.allocate_exact_size(
                                                    Vec2::new(18.0, 18.0),
                                                    Sense::click(),
                                                );
                                                ui.painter().rect(
                                                    sr,
                                                    CornerRadius::same(4),
                                                    c,
                                                    Stroke::new(
                                                        if active_c { 2.0_f32 } else { 1.0_f32 },
                                                        if active_c {
                                                            Color32::WHITE
                                                        } else {
                                                            MA_BORDER
                                                        },
                                                    ),
                                                    StrokeKind::Inside,
                                                );
                                                if sr_resp.on_hover_text(*cname).clicked() {
                                                    ctrl.led_color_hex = (*hex).to_string();
                                                    dirty = true;
                                                }
                                            }
                                        });

                                        ui.add_space(6.0);
                                        ui.separator();

                                        // Position / size fine tuning
                                        ui.label(
                                            egui::RichText::new("POSICIÓN EN CHASIS (0-1)")
                                                .size(9.5)
                                                .strong()
                                                .color(MA_MUTED),
                                        );
                                        egui::Grid::new("midi_insp_geom")
                                            .num_columns(2)
                                            .spacing([6.0, 3.0])
                                            .show(ui, |ui| {
                                                ui.label("X");
                                                if ui.add(egui::Slider::new(&mut ctrl.x, 0.0..=0.95)).changed() {
                                                    dirty = true;
                                                }
                                                ui.end_row();
                                                ui.label("Y");
                                                if ui.add(egui::Slider::new(&mut ctrl.y, 0.0..=0.95)).changed() {
                                                    dirty = true;
                                                }
                                                ui.end_row();
                                                ui.label("W");
                                                if ui.add(egui::Slider::new(&mut ctrl.w, 0.02..=0.45)).changed() {
                                                    dirty = true;
                                                }
                                                ui.end_row();
                                                ui.label("H");
                                                if ui.add(egui::Slider::new(&mut ctrl.h, 0.02..=0.50)).changed() {
                                                    dirty = true;
                                                }
                                                ui.end_row();
                                            });

                                        ui.add_space(8.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                            if ui.small_button("Duplicar").clicked() {
                                                dup_ctrl = true;
                                            }
                                            if ui.small_button("Limpiar acción").clicked() {
                                                ctrl.action = MidiAction::None;
                                                dirty = true;
                                            }
                                            if ui
                                                .small_button(
                                                    egui::RichText::new("Eliminar ctrl")
                                                        .color(MA_RED),
                                                )
                                                .clicked()
                                            {
                                                del_ctrl = true;
                                            }
                                        });
                                    });
                            }
                        }

                        if dup_ctrl {
                            if let Some(m) = store.active_machine_mut() {
                                if let Some(src) =
                                    m.controls.iter().find(|c| c.id == sel_id).cloned()
                                {
                                    let mut copy = src;
                                    let new_id = format!("ctrl-dup-{}", now_ms());
                                    copy.id = new_id.clone();
                                    copy.label = format!("{} *", copy.label);
                                    copy.x = (copy.x + 0.04).min(0.92);
                                    copy.y = (copy.y + 0.04).min(0.90);
                                    m.controls.push(copy);
                                    midi_ui.selected_control_id = Some(new_id);
                                    dirty = true;
                                }
                            }
                        }
                        if del_ctrl {
                            if let Some(m) = store.active_machine_mut() {
                                m.controls.retain(|c| c.id != sel_id);
                                midi_ui.selected_control_id = None;
                                midi_ui.learn_control_id = None;
                                dirty = true;
                            }
                        }
                    });
            },
        );
    });

    if dirty {
        actions.push(MidiViewAction::SaveStore);
    }

    actions
}

#[allow(clippy::too_many_arguments)]
fn draw_control_preview(
    p: &egui::Painter,
    rect: Rect,
    ctrl: &MidiControlBinding,
    value: u8,
    led_col: Color32,
    assigned: bool,
    is_sel: bool,
    is_learning: bool,
    is_flashing: bool,
    hovered: bool,
    _hide_unassigned: bool,
) {
    let norm = (value as f32 / 127.0).clamp(0.0, 1.0);
    let badge = ctrl.action.short_badge();

    let outline = if is_learning {
        MA_RED
    } else if is_sel {
        MA_YELLOW
    } else if is_flashing {
        Color32::WHITE
    } else if hovered {
        MA_BORDER_STRONG
    } else if assigned {
        Color32::from_rgba_unmultiplied(led_col.r(), led_col.g(), led_col.b(), 150)
    } else {
        Color32::from_rgb(0x2D, 0x37, 0x48)
    };
    let stroke_w = if is_learning || is_sel {
        2.2_f32
    } else if is_flashing || hovered {
        1.6_f32
    } else {
        1.0_f32
    };

    match ctrl.shape {
        MidiControlShape::Pad | MidiControlShape::Button => {
            let alpha = if is_flashing {
                220
            } else if assigned {
                125
            } else {
                40
            };
            let fill = Color32::from_rgba_unmultiplied(led_col.r(), led_col.g(), led_col.b(), alpha);
            let r = if ctrl.shape == MidiControlShape::Pad {
                4
            } else {
                3
            };
            p.rect(rect, CornerRadius::same(r), fill, Stroke::new(stroke_w, outline), StrokeKind::Inside);
            if !badge.is_empty() {
                let text_col = if is_flashing || (assigned && alpha > 150) {
                    text_contrast(led_col)
                } else {
                    Color32::WHITE
                };
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    badge,
                    FontId::monospace(if rect.width() < 26.0 { 7.0 } else { 8.5 }),
                    text_col,
                );
            }
        }
        MidiControlShape::Knob => {
            let radius = (rect.width().min(rect.height()) * 0.42).max(7.0);
            let center = Pos2::new(rect.center().x, rect.center().y - 3.0);
            p.circle_filled(center, radius, Color32::from_rgb(0x1E, 0x25, 0x30));
            p.circle_stroke(center, radius, Stroke::new(stroke_w, outline));

            // Arc track + active fill
            let start = PI * 0.75;
            let sweep = PI * 1.5;
            let steps = 14usize;
            let track_pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = start + sweep * (i as f32 / steps as f32);
                    Pos2::new(center.x + a.cos() * (radius + 2.5), center.y + a.sin() * (radius + 2.5))
                })
                .collect();
            p.add(Shape::line(
                track_pts,
                Stroke::new(2.0_f32, Color32::from_rgb(0x2B, 0x34, 0x45)),
            ));
            let active_steps = ((norm * steps as f32).round() as usize).max(1);
            let val_pts: Vec<Pos2> = (0..=active_steps)
                .map(|i| {
                    let a = start + sweep * (i as f32 / steps as f32);
                    Pos2::new(center.x + a.cos() * (radius + 2.5), center.y + a.sin() * (radius + 2.5))
                })
                .collect();
            p.add(Shape::line(
                val_pts,
                Stroke::new(2.2_f32, if assigned { led_col } else { MA_DIM }),
            ));

            // Pointer line
            let ang = start + sweep * norm;
            p.line_segment(
                [
                    center,
                    Pos2::new(
                        center.x + ang.cos() * (radius - 2.0),
                        center.y + ang.sin() * (radius - 2.0),
                    ),
                ],
                Stroke::new(2.0_f32, Color32::WHITE),
            );

            if !badge.is_empty() {
                p.text(
                    Pos2::new(center.x, rect.bottom() - 3.0),
                    Align2::CENTER_CENTER,
                    badge,
                    FontId::monospace(7.5),
                    if is_sel { MA_YELLOW } else { MA_TEXT },
                );
            }
        }
        MidiControlShape::Fader => {
            p.rect(
                rect,
                CornerRadius::same(4),
                Color32::from_rgb(0x0E, 0x12, 0x18),
                Stroke::new(stroke_w, outline),
                StrokeKind::Inside,
            );
            let cx = rect.center().x;
            let top = rect.top() + 8.0;
            let bot = rect.bottom() - 12.0;
            p.line_segment(
                [Pos2::new(cx, top), Pos2::new(cx, bot)],
                Stroke::new(2.5_f32, Color32::from_rgb(0x28, 0x31, 0x40)),
            );
            let ty = bot - (bot - top) * norm;
            p.line_segment(
                [Pos2::new(cx, bot), Pos2::new(cx, ty)],
                Stroke::new(3.0_f32, if assigned { led_col } else { MA_DIM }),
            );
            let cap = Rect::from_center_size(Pos2::new(cx, ty), Vec2::new((rect.width() - 6.0).max(12.0), 10.0));
            p.rect(
                cap,
                CornerRadius::same(2),
                Color32::from_rgb(0xE2, 0xE8, 0xF0),
                Stroke::new(1.0_f32, Color32::BLACK),
                StrokeKind::Inside,
            );
            p.line_segment(
                [Pos2::new(cap.left() + 2.0, cap.center().y), Pos2::new(cap.right() - 2.0, cap.center().y)],
                Stroke::new(1.2_f32, Color32::BLACK),
            );
            if !badge.is_empty() {
                p.text(
                    Pos2::new(cx, rect.bottom() - 5.0),
                    Align2::CENTER_CENTER,
                    badge,
                    FontId::monospace(7.0),
                    if is_sel { MA_YELLOW } else { MA_TEXT },
                );
            }
        }
        MidiControlShape::Crossfader => {
            p.rect(
                rect,
                CornerRadius::same(4),
                Color32::from_rgb(0x0E, 0x12, 0x18),
                Stroke::new(stroke_w, outline),
                StrokeKind::Inside,
            );
            let cy = rect.center().y;
            let left = rect.left() + 12.0;
            let right = rect.right() - 12.0;
            p.line_segment(
                [Pos2::new(left, cy), Pos2::new(right, cy)],
                Stroke::new(3.0_f32, Color32::from_rgb(0x28, 0x31, 0x40)),
            );
            let tx = left + (right - left) * norm;
            let cap = Rect::from_center_size(
                Pos2::new(tx, cy),
                Vec2::new(14.0, (rect.height() - 10.0).max(16.0)),
            );
            p.rect(
                cap,
                CornerRadius::same(3),
                if assigned { led_col } else { Color32::from_rgb(0xCB, 0xD5, 0xE1) },
                Stroke::new(1.0_f32, Color32::BLACK),
                StrokeKind::Inside,
            );
            if !badge.is_empty() {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 4.0),
                    Align2::CENTER_CENTER,
                    badge,
                    FontId::monospace(7.5),
                    MA_AMBER,
                );
            }
        }
    }
}
