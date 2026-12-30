use crate::types::{now_ms, WorkspaceWidget};
use crate::ui::scenes_view::SceneFilter;
use crate::ui::theme::{
    MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_KEY, MA_KEY_HOVER, MA_MUTED, MA_RED, MA_TEXT,
    MA_VOID, MA_YELLOW,
};
use crate::ui::workspace_grid::{
    auto_pack_widgets, build_widget_at_slot, compute_grid_row_count, empty_cells,
    move_widget_by_delta, move_widget_to, resize_widget_by_delta, resize_widget_to,
    resolve_collisions, sanitize_workspace_widgets, GRID_COLS, MAX_ROWS, MAX_ROW_SPAN,
    MIN_COL_SPAN, MIN_ROW_SPAN,
};
use crate::ui::workspace_modules::render_compact_module;
pub use crate::ui::workspace_modules::{WorkspaceAction, WorkspaceCtx};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};

pub struct ModuleMeta {
    pub widget_type: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub default_col_span: i32,
    pub default_row_span: i32,
}

/// Catalog of grid-placeable Workspace modules (`ma3-faders` with Pages P1-P4 is docked at bottom).
pub const WORKSPACE_MODULE_CATALOG: [ModuleMeta; 29] = [
    // Directo / Live
    ModuleMeta { widget_type: "master", label: "Master & Blackout", category: "Directo", description: "Pad Blackout, fader dimmer vertical, Full On y Fade Time", default_col_span: 3, default_row_span: 3 },
    ModuleMeta { widget_type: "xkeys", label: "Xkeys / Bumps", category: "Directo", description: "Botones momentáneos Blinder, Strobe, Flash, Freeze y Go/Off", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "executors", label: "Ejecutores", category: "Directo", description: "Matriz densa de pads luminosos para escenas y presets FX", default_col_span: 6, default_row_span: 2 },
    ModuleMeta { widget_type: "cue-editor", label: "Cue Table", category: "Directo", description: "Tabla compacta de cues con botones altos GO / BACK", default_col_span: 5, default_row_span: 3 },
    ModuleMeta { widget_type: "cuelists", label: "CueLists", category: "Directo", description: "Lista de CueLists con transporte rápido Back / Go / Pause / Off", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "layout-view", label: "Layout View", category: "Directo", description: "Lienzo libre estilo MA3 con focos y botones táctiles movibles", default_col_span: 6, default_row_span: 3 },
    ModuleMeta { widget_type: "stage", label: "Escenario", category: "Directo", description: "Vista 2D en vivo con haces y puntería interactiva", default_col_span: 5, default_row_span: 3 },
    // Pools
    ModuleMeta { widget_type: "groups", label: "Groups Pool", category: "Pools", description: "Grupos automáticos (Pares/Impares/Zonas) y personalizados", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "scenes", label: "Escenas", category: "Pools", description: "Botonera numerada compacta con halo de color y barra de nivel", default_col_span: 3, default_row_span: 2 },
    ModuleMeta { widget_type: "fx-scenes", label: "Escenas FX", category: "Pools", description: "Tiles dedicados para disparar escenas solo de animación", default_col_span: 3, default_row_span: 2 },
    ModuleMeta { widget_type: "param-scenes", label: "Escenas por parámetro", category: "Pools", description: "Tiles compactos filtrables por Int, Color, Pos, Ópt o FX", default_col_span: 6, default_row_span: 2 },
    ModuleMeta { widget_type: "swatches", label: "Colores", category: "Pools", description: "Paleta de colores rápidos a un toque", default_col_span: 3, default_row_span: 2 },
    ModuleMeta { widget_type: "macros", label: "Macros Pool", category: "Pools", description: "Macros multi-paso y snapshots ejecutables en un toque", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "smart-view", label: "Smart View GDTF", category: "Pools", description: "Gobos, prismas y ruedas reales leídos del perfil GDTF", default_col_span: 4, default_row_span: 2 },
    // Control / Programación
    ModuleMeta { widget_type: "fixture-sheet", label: "Fixture Sheet", category: "Control", description: "Tabla en vivo por foco: Dim, Color, UV, Shutter, DMX y SRC", default_col_span: 6, default_row_span: 3 },
    ModuleMeta { widget_type: "encoders", label: "Encoder Bar", category: "Control", description: "Encoders Dim/R/G/B/UV/Shutter para focos seleccionados", default_col_span: 5, default_row_span: 2 },
    ModuleMeta { widget_type: "position-xy", label: "Posición XY", category: "Control", description: "Pad Pan/Tilt 2D y presets de puntería guardables", default_col_span: 5, default_row_span: 3 },
    ModuleMeta { widget_type: "matricks", label: "MAtricks", category: "Control", description: "Groups, Blocks, Wings, Phase e Invert para abanicos y FX", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "dimmers", label: "Dimmers", category: "Control", description: "Faders verticales compactos individuales por foco", default_col_span: 5, default_row_span: 2 },
    ModuleMeta { widget_type: "cmdline", label: "Command Line", category: "Control", description: "Línea de comandos MA3 (1 THRU 4 AT 80, GO, BPM, PAGE...)", default_col_span: 5, default_row_span: 2 },
    ModuleMeta { widget_type: "patch", label: "Focos / Patch", category: "Control", description: "Tabla editable rápida con nombre y dirección DMX", default_col_span: 6, default_row_span: 3 },
    ModuleMeta { widget_type: "dmx", label: "Monitor DMX", category: "Control", description: "Matriz en vivo 32×16 del universo Art-Net", default_col_span: 5, default_row_span: 2 },
    // FX / Tiempo
    ModuleMeta { widget_type: "wolfmix-fx", label: "FX", category: "FX/Tiempo", description: "Racks Color/Move/Beam/Ópt, espectro vivo y encoders Speed/Size", default_col_span: 4, default_row_span: 3 },
    ModuleMeta { widget_type: "phaser", label: "Phaser / Wave", category: "FX/Tiempo", description: "Editor visual de forma de onda y pasos por capa FX", default_col_span: 5, default_row_span: 3 },
    ModuleMeta { widget_type: "fx", label: "Capas FX", category: "FX/Tiempo", description: "Stack de capas FX activas y disparo rápido", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "speed-masters", label: "Speed Masters", category: "FX/Tiempo", description: "Faders BPM, Rate Move/Color/Beam y Fade Rate", default_col_span: 5, default_row_span: 2 },
    ModuleMeta { widget_type: "mix-control", label: "Mezcla & Tempo", category: "FX/Tiempo", description: "Regla HTP/LTP global, contadores y BPM/TAP", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "clock", label: "Clock / Timer", category: "FX/Tiempo", description: "Reloj de cabina, cronómetro de show y cuenta atrás", default_col_span: 4, default_row_span: 2 },
    ModuleMeta { widget_type: "timecode", label: "Timecode", category: "FX/Tiempo", description: "Disparo automático de cues/macros/escenas por tiempo", default_col_span: 5, default_row_span: 3 },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragKind {
    Move,
    Resize,
}

#[derive(Clone)]
struct GridDragState {
    widget_id: String,
    kind: DragKind,
    start_pointer: Pos2,
    orig_col: i32,
    orig_row: i32,
    orig_col_span: i32,
    orig_row_span: i32,
    preview_col: i32,
    preview_row: i32,
    preview_col_span: i32,
    preview_row_span: i32,
}

pub struct WorkspaceUiState {
    pub edit_mode: bool,
    pub picker_open: bool,
    pub picker_category: String,
    pub pending_slot: Option<(i32, i32)>,
    pub selected_widget_id: Option<String>,
    pub new_ws_name: String,
    pub param_scene_filter: SceneFilter,
    drag: Option<GridDragState>,
}

impl Default for WorkspaceUiState {
    fn default() -> Self {
        Self {
            edit_mode: false,
            picker_open: false,
            picker_category: "Todos".to_string(),
            pending_slot: None,
            selected_widget_id: None,
            new_ws_name: String::new(),
            param_scene_filter: SceneFilter::All,
            drag: None,
        }
    }
}

pub fn show_workspace_view(
    ui: &mut egui::Ui,
    ws_ui: &mut WorkspaceUiState,
    ctx: &mut WorkspaceCtx<'_>,
) -> Option<WorkspaceAction> {
    let mut action: Option<WorkspaceAction> = None;

    let active_ws = ctx
        .workspaces
        .iter()
        .find(|w| w.id.as_str() == ctx.active_workspace_id.as_str())
        .or_else(|| ctx.workspaces.first())?;

    if ctx.active_workspace_id.as_str() != active_ws.id.as_str() {
        *ctx.active_workspace_id = active_ws.id.clone();
        ws_ui.selected_widget_id = None;
        ws_ui.drag = None;
    }

    let ws_id = active_ws.id.clone();
    let widgets = sanitize_workspace_widgets(&active_ws.widgets);

    // Clear stale selection if widget was deleted or changed workspace
    if let Some(ref sel_id) = ws_ui.selected_widget_id {
        if !widgets.iter().any(|w| w.id == *sel_id) {
            ws_ui.selected_widget_id = None;
        }
    }

    // ── Top View Tabs Bar ──
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        egui::ScrollArea::horizontal()
            .id_salt("ws_view_tabs_scroll")
            .max_width((ui.available_width() - 235.0).max(180.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for w in ctx.workspaces {
                        let sel = w.id == ws_id;
                        let btn = egui::Button::new(
                            egui::RichText::new(&w.name)
                                .size(11.0)
                                .strong()
                                .color(if sel { Color32::WHITE } else { MA_MUTED }),
                        )
                        .fill(if sel {
                            Color32::from_rgb(0x23, 0x2C, 0x3B)
                        } else {
                            Color32::from_rgb(0x16, 0x1C, 0x26)
                        })
                        .stroke(Stroke::new(
                            if sel { 1.3_f32 } else { 1.0_f32 },
                            if sel { MA_YELLOW } else { MA_BORDER },
                        ))
                        .min_size(Vec2::new(92.0, 24.0));
                        if ui.add(btn).clicked() {
                            *ctx.active_workspace_id = w.id.clone();
                            ws_ui.selected_widget_id = None;
                            ws_ui.drag = None;
                            action = Some(WorkspaceAction::SelectWorkspace(w.id.clone()));
                        }
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("+ Nueva Vista").size(10.5).color(MA_TEXT))
                        .fill(Color32::from_rgb(0x1C, 0x24, 0x31))
                        .stroke(Stroke::new(1.0_f32, MA_BORDER))
                        .min_size(Vec2::new(92.0, 24.0)),
                )
                .clicked()
            {
                let name = if ws_ui.new_ws_name.trim().is_empty() {
                    format!("Vista {}", ctx.workspaces.len() + 1)
                } else {
                    ws_ui.new_ws_name.trim().to_string()
                };
                ws_ui.new_ws_name.clear();
                ws_ui.edit_mode = true;
                ws_ui.picker_open = true;
                ws_ui.pending_slot = None;
                action = Some(WorkspaceAction::CreateWorkspace(name));
            }
            ui.add(
                egui::TextEdit::singleline(&mut ws_ui.new_ws_name)
                    .desired_width(116.0)
                    .hint_text("Nombre vista..."),
            );
        });
    });

    ui.add_space(4.0);

    // ── MA3 Layout Edit Toolbar (amber toggle + actions on left, selected module controls on right) ──
    let mut widgets_edit: Option<Vec<WorkspaceWidget>> = None;
    let selected_widget = ws_ui
        .selected_widget_id
        .as_deref()
        .and_then(|sid| widgets.iter().find(|w| w.id == sid))
        .cloned();

    egui::Frame::new()
        .fill(Color32::from_rgb(0x16, 0x1C, 0x26))
        .stroke(Stroke::new(
            1.0_f32,
            if ws_ui.edit_mode {
                Color32::from_rgba_unmultiplied(MA_YELLOW.r(), MA_YELLOW.g(), MA_YELLOW.b(), 120)
            } else {
                MA_BORDER
            },
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let edit_btn = egui::Button::new(
                    egui::RichText::new("MODO EDICIÓN LAYOUT")
                        .size(10.0)
                        .strong()
                        .color(if ws_ui.edit_mode { MA_YELLOW } else { MA_MUTED }),
                )
                .fill(if ws_ui.edit_mode {
                    Color32::from_rgb(0x2B, 0x25, 0x18)
                } else {
                    Color32::from_rgb(0x1D, 0x25, 0x32)
                })
                .stroke(Stroke::new(
                    if ws_ui.edit_mode { 1.3_f32 } else { 1.0_f32 },
                    if ws_ui.edit_mode { MA_YELLOW } else { MA_BORDER },
                ))
                .min_size(Vec2::new(146.0, 22.0));
                if ui.add(edit_btn).clicked() {
                    ws_ui.edit_mode = !ws_ui.edit_mode;
                    if !ws_ui.edit_mode {
                        ws_ui.picker_open = false;
                        ws_ui.pending_slot = None;
                        ws_ui.selected_widget_id = None;
                        ws_ui.drag = None;
                    }
                }

                let ml_on = ctx.midi_learn.active;
                let ml_btn = egui::Button::new(
                    egui::RichText::new(if ml_on { "● MIDI LEARN" } else { "MIDI LEARN" })
                        .size(10.0)
                        .strong()
                        .color(if ml_on { Color32::BLACK } else { MA_CYAN }),
                )
                .fill(if ml_on {
                    MA_CYAN
                } else {
                    Color32::from_rgb(0x16, 0x24, 0x30)
                })
                .stroke(Stroke::new(
                    if ml_on { 1.4_f32 } else { 1.0_f32 },
                    MA_CYAN,
                ))
                .min_size(Vec2::new(98.0, 22.0));
                if ui
                    .add(ml_btn)
                    .on_hover_text("Activar/salir de MIDI Learn directo en Workspace y Fader Wing")
                    .clicked()
                {
                    if !ml_on && ws_ui.edit_mode {
                        ws_ui.edit_mode = false;
                        ws_ui.picker_open = false;
                        ws_ui.pending_slot = None;
                        ws_ui.selected_widget_id = None;
                        ws_ui.drag = None;
                    }
                    action = Some(WorkspaceAction::ToggleMidiLearn);
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("+ Añadir Módulo")
                                .size(10.2)
                                .strong()
                                .color(if ws_ui.edit_mode { Color32::BLACK } else { MA_TEXT }),
                        )
                        .fill(if ws_ui.edit_mode { MA_YELLOW } else { MA_KEY })
                        .min_size(Vec2::new(106.0, 22.0)),
                    )
                    .clicked()
                {
                    if !ws_ui.edit_mode {
                        ws_ui.edit_mode = true;
                    }
                    ws_ui.pending_slot = None;
                    ws_ui.picker_open = !ws_ui.picker_open;
                }

                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Duplicar Pestaña").size(10.0))
                            .min_size(Vec2::new(100.0, 22.0)),
                    )
                    .clicked()
                {
                    action = Some(WorkspaceAction::DuplicateWorkspace(ws_id.clone()));
                }

                if ctx.workspaces.len() > 1
                    && ui
                        .add(
                            egui::Button::new(egui::RichText::new("Borrar Vista").size(10.0).color(MA_RED))
                                .min_size(Vec2::new(80.0, 22.0)),
                        )
                        .clicked()
                {
                    action = Some(WorkspaceAction::DeleteWorkspace(ws_id.clone()));
                }

                if ws_ui.edit_mode
                    && ui
                        .add(
                            egui::Button::new(egui::RichText::new("Ordenar").size(10.0).color(MA_CYAN))
                                .min_size(Vec2::new(60.0, 22.0)),
                        )
                        .on_hover_text("Compactar todos los módulos eliminando huecos")
                        .clicked()
                {
                    widgets_edit = Some(auto_pack_widgets(&widgets));
                }

                // Right-side Selected Module Controls (MA3 resize/move/delete toolbar)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if ws_ui.edit_mode {
                        if let Some(ref sel) = selected_widget {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Eliminar ✕").size(9.8).color(MA_RED))
                                        .fill(Color32::from_rgb(0x2D, 0x1A, 0x1E))
                                        .stroke(Stroke::new(1.0_f32, MA_RED))
                                        .min_size(Vec2::new(68.0, 22.0)),
                                )
                                .clicked()
                            {
                                let mut next = widgets.clone();
                                next.retain(|w| w.id != sel.id);
                                ws_ui.selected_widget_id = None;
                                widgets_edit = Some(next);
                            }
                            ui.separator();
                            if ui.small_button("↓").on_hover_text("Mover abajo").clicked() {
                                widgets_edit = Some(move_widget_by_delta(&widgets, &sel.id, 0, 1));
                            }
                            if ui.small_button("↑").on_hover_text("Mover arriba").clicked() {
                                widgets_edit = Some(move_widget_by_delta(&widgets, &sel.id, 0, -1));
                            }
                            if ui.small_button("→").on_hover_text("Mover derecha").clicked() {
                                widgets_edit = Some(move_widget_by_delta(&widgets, &sel.id, 1, 0));
                            }
                            if ui.small_button("←").on_hover_text("Mover izquierda").clicked() {
                                widgets_edit = Some(move_widget_by_delta(&widgets, &sel.id, -1, 0));
                            }
                            ui.separator();
                            if ui.small_button("H+").on_hover_text("Más alto").clicked() {
                                widgets_edit = Some(resize_widget_by_delta(&widgets, &sel.id, 0, 1));
                            }
                            if ui.small_button("H-").on_hover_text("Más bajo").clicked() {
                                widgets_edit = Some(resize_widget_by_delta(&widgets, &sel.id, 0, -1));
                            }
                            if ui.small_button("W+").on_hover_text("Más ancho").clicked() {
                                widgets_edit = Some(resize_widget_by_delta(&widgets, &sel.id, 1, 0));
                            }
                            if ui.small_button("W-").on_hover_text("Más estrecho").clicked() {
                                widgets_edit = Some(resize_widget_by_delta(&widgets, &sel.id, -1, 0));
                            }
                            ui.label(
                                egui::RichText::new(format!("{}×{}", sel.col_span, sel.row_span))
                                    .size(10.0)
                                    .strong()
                                    .monospace()
                                    .color(MA_YELLOW),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Clic en módulo para editar · Arrastra cabecera o esquina")
                                    .size(9.8)
                                    .color(MA_DIM),
                            );
                        }
                    }
                });
            });
        });

    if ctx.midi_learn.active {
        ui.add_space(4.0);
        let armed = ctx.midi_learn.armed.clone();
        let is_bound = ctx.midi_learn.armed_is_bound();
        egui::Frame::new()
            .fill(Color32::from_rgb(0x10, 0x20, 0x2B))
            .stroke(Stroke::new(
                1.2_f32,
                if armed.is_some() { MA_YELLOW } else { MA_CYAN },
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let dot_col = if ctx.midi_learn.connected {
                        Color32::from_rgb(0x22, 0xC5, 0x5E)
                    } else {
                        MA_YELLOW
                    };
                    let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 4.0, dot_col);
                    ui.label(
                        egui::RichText::new(format!("MIDI LEARN · {}", ctx.midi_learn.machine_name))
                            .size(10.0)
                            .strong()
                            .color(MA_CYAN),
                    );
                    if let Some((ref act_target, ref lbl)) = armed {
                        ui.label(
                            egui::RichText::new(format!(
                                "Esperando MIDI para «{lbl}» — mueve un fader o pulsa un pad físico (Esc cancela)"
                            ))
                            .size(10.0)
                            .strong()
                            .color(MA_YELLOW),
                        );
                        if is_bound
                            && ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Quitar MIDI").size(9.5).color(MA_RED),
                                    )
                                    .min_size(Vec2::new(72.0, 20.0)),
                                )
                                .clicked()
                        {
                            action = Some(WorkspaceAction::UnbindMidiAction(act_target.clone()));
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Cancelar").size(9.5))
                                    .min_size(Vec2::new(62.0, 20.0)),
                            )
                            .clicked()
                        {
                            action = Some(WorkspaceAction::CancelMidiLearn);
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Haz clic en cualquier control resaltado (Faders, Flash, Master, BO, FL, Speed, Escenas, Cues, Colores, Grupos, Macros)",
                            )
                            .size(9.8)
                            .color(MA_TEXT),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Salir").size(9.5).color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0x2D, 0x1A, 0x1E))
                                .stroke(Stroke::new(1.0_f32, MA_RED))
                                .min_size(Vec2::new(48.0, 20.0)),
                            )
                            .clicked()
                        {
                            action = Some(WorkspaceAction::ToggleMidiLearn);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Abrir F7 MIDI").size(9.5).color(MA_CYAN),
                                )
                                .min_size(Vec2::new(82.0, 20.0)),
                            )
                            .clicked()
                        {
                            action = Some(WorkspaceAction::OpenMidiTab);
                        }
                        if !ctx.midi_learn.connected {
                            ui.label(
                                egui::RichText::new("Sin entrada conectada")
                                    .size(9.5)
                                    .color(MA_YELLOW),
                            );
                        }
                    });
                });
            });
    }

    ui.add_space(5.0);

    // ── True 12-Column grandMA3 Grid Canvas ──
    let avail = ui.available_size();
    let avail_w = avail.x.max(360.0);
    let avail_h = avail.y.max(200.0);
    let gap = 6.0_f32;
    let total_rows = compute_grid_row_count(&widgets, ws_ui.edit_mode, 5);
    let fit_rows = if ws_ui.edit_mode { total_rows.min(6) } else { total_rows.min(5) }.max(1);
    let row_h = ((avail_h - gap * (fit_rows as f32 - 1.0)) / fit_rows as f32).clamp(74.0, 140.0);
    let canvas_h = total_rows as f32 * row_h + (total_rows.saturating_sub(1)) as f32 * gap;
    let need_scroll = canvas_h > avail_h + 2.0;
    let canvas_w = if need_scroll { (avail_w - 10.0).max(340.0) } else { avail_w };
    let col_w = ((canvas_w - gap * (GRID_COLS as f32 - 1.0)) / GRID_COLS as f32).max(24.0);

    let mut render_canvas = |ui: &mut egui::Ui| {
        // Capture the active ScrollArea/panel clip rect BEFORE any child scope mutates clipping.
        let scroll_clip = ui.clip_rect();
        let (canvas_rect, _) =
            ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h.max(avail_h)), Sense::hover());

        // Compute cell rect helper
        let cell_rect = |col: i32, row: i32, cs: i32, rs: i32| -> Rect {
            let x = canvas_rect.left() + (col - 1) as f32 * (col_w + gap);
            let y = canvas_rect.top() + (row - 1) as f32 * (row_h + gap);
            let w = cs as f32 * col_w + (cs - 1).max(0) as f32 * gap;
            let h = rs as f32 * row_h + (rs - 1).max(0) as f32 * gap;
            Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
        };

        // In edit mode, paint subtle empty grid cells & let user click any cell to add a module there
        if ws_ui.edit_mode {
            for (ec, er) in empty_cells(&widgets, total_rows) {
                let r = cell_rect(ec, er, 1, 1);
                if !r.intersects(scroll_clip) {
                    continue;
                }
                let resp = ui.interact(
                    r,
                    ui.id().with(("ws_empty_cell", ec, er)),
                    Sense::click(),
                );
                let p = ui.painter();
                let is_target = ws_ui.pending_slot == Some((ec, er));
                p.rect(
                    r,
                    CornerRadius::same(5),
                    if is_target {
                        Color32::from_rgba_unmultiplied(MA_YELLOW.r(), MA_YELLOW.g(), MA_YELLOW.b(), 34)
                    } else if resp.hovered() {
                        Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 24)
                    } else {
                        Color32::from_rgba_unmultiplied(0x18, 0x20, 0x2C, 110)
                    },
                    Stroke::new(
                        1.0_f32,
                        if is_target {
                            MA_YELLOW
                        } else if resp.hovered() {
                            MA_CYAN
                        } else {
                            Color32::from_rgba_unmultiplied(MA_BORDER.r(), MA_BORDER.g(), MA_BORDER.b(), 120)
                        },
                    ),
                    StrokeKind::Inside,
                );
                if resp.hovered() || is_target {
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "+",
                        FontId::monospace(14.0),
                        if is_target { MA_YELLOW } else { MA_CYAN },
                    );
                }
                if resp
                    .on_hover_text(format!("Añadir módulo en Col {ec}, Fila {er}"))
                    .clicked()
                {
                    ws_ui.pending_slot = Some((ec, er));
                    ws_ui.picker_open = true;
                }
            }
        }

        // Empty workspace hint when no widgets exist
        if widgets.is_empty() && !ws_ui.edit_mode {
            ui.painter().text(
                canvas_rect.center(),
                Align2::CENTER_CENTER,
                "Workspace vacío. Pulsa 'MODO EDICIÓN LAYOUT' → '+ Añadir Módulo'.",
                FontId::proportional(13.0),
                MA_DIM,
            );
        }

        // Render every positioned module inside its exact MA3 grid rect
        for w in &widgets {
            let rect = cell_rect(w.col, w.row, w.col_span, w.row_span);
            if !rect.intersects(scroll_clip) {
                continue;
            }
            let is_sel = ws_ui.edit_mode && ws_ui.selected_widget_id.as_deref() == Some(w.id.as_str());
            let is_dragging = ws_ui
                .drag
                .as_ref()
                .map(|d| d.widget_id == w.id)
                .unwrap_or(false);

            // Module card frame
            let bg = Color32::from_rgb(0x18, 0x1F, 0x2A);
            let border = if is_sel {
                MA_YELLOW
            } else if ws_ui.edit_mode {
                Color32::from_rgba_unmultiplied(MA_BORDER_STRONG.r(), MA_BORDER_STRONG.g(), MA_BORDER_STRONG.b(), 200)
            } else {
                MA_BORDER
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(7),
                bg,
                Stroke::new(if is_sel { 1.6_f32 } else { 1.0_f32 }, border),
                StrokeKind::Inside,
            );

            // Slim 20px module header bar (drag handle in edit mode)
            let hdr_h = 20.0_f32;
            let hdr_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), hdr_h));
            ui.painter().rect_filled(
                hdr_rect,
                CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 },
                if is_sel {
                    Color32::from_rgb(0x28, 0x24, 0x18)
                } else {
                    Color32::from_rgb(0x15, 0x1B, 0x25)
                },
            );
            ui.painter().line_segment(
                [
                    Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
                    Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(MA_BORDER.r(), MA_BORDER.g(), MA_BORDER.b(), 150)),
            );

            let title_text = if ws_ui.edit_mode {
                format!("⣿  {}", w.title.to_uppercase())
            } else {
                w.title.to_uppercase()
            };
            ui.painter().text(
                Pos2::new(hdr_rect.left() + 8.0, hdr_rect.center().y),
                Align2::LEFT_CENTER,
                title_text,
                FontId::proportional(9.5),
                if is_sel { MA_YELLOW } else { MA_MUTED },
            );

            if ws_ui.edit_mode {
                ui.painter().text(
                    Pos2::new(hdr_rect.right() - 8.0, hdr_rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("C{} F{} · {}×{}", w.col, w.row, w.col_span, w.row_span),
                    FontId::monospace(8.5),
                    MA_DIM,
                );

                // Drag-to-move interaction on header bar (only when visible inside ScrollArea)
                if hdr_rect.intersects(scroll_clip) {
                    let hdr_resp = ui.interact(
                        hdr_rect,
                        ui.id().with(("ws_mod_hdr", &w.id)),
                        Sense::click_and_drag(),
                    );
                    if hdr_resp.clicked() || hdr_resp.drag_started() {
                        ws_ui.selected_widget_id = Some(w.id.clone());
                    }
                    if hdr_resp.drag_started() {
                        if let Some(pos) = hdr_resp.interact_pointer_pos() {
                            ws_ui.drag = Some(GridDragState {
                                widget_id: w.id.clone(),
                                kind: DragKind::Move,
                                start_pointer: pos,
                                orig_col: w.col,
                                orig_row: w.row,
                                orig_col_span: w.col_span,
                                orig_row_span: w.row_span,
                                preview_col: w.col,
                                preview_row: w.row,
                                preview_col_span: w.col_span,
                                preview_row_span: w.row_span,
                            });
                        }
                    }
                    if hdr_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }
            }

            // Render actual module contents clipped strictly inside the cell rect
            let pad = 6.0_f32;
            let content_rect = Rect::from_min_max(
                Pos2::new(rect.left() + pad, hdr_rect.bottom() + 4.0),
                Pos2::new(rect.right() - pad, rect.bottom() - pad),
            );
            let cw = content_rect.width().max(40.0);
            let ch = content_rect.height().max(24.0);

            let body_clip = scroll_clip.intersect(content_rect);
            if !is_dragging && body_clip.is_positive() {
                let mut child_action: Option<WorkspaceAction> = None;
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .id_salt(format!("ws_mod_body_{}", w.id)),
                    |ui| {
                        // Intersect with outer ScrollArea clip rect so scrolled modules never bleed over toolbar/faders.
                        ui.set_clip_rect(body_clip);
                        child_action = render_compact_module(
                            ui,
                            &w.id,
                            &w.widget_type,
                            cw,
                            ch,
                            &mut ws_ui.param_scene_filter,
                            ctx,
                        );
                    },
                );
                if child_action.is_some() {
                    action = child_action;
                }
            }

            // Edit-mode overlay: subtle click-to-select body + bottom-right resize handle
            if ws_ui.edit_mode {
                let corner_size = 16.0_f32;
                let handle_rect = Rect::from_min_max(
                    Pos2::new(rect.right() - corner_size, rect.bottom() - corner_size),
                    rect.max,
                );
                if !handle_rect.intersects(scroll_clip) {
                    continue;
                }
                let h_resp = ui.interact(
                    handle_rect,
                    ui.id().with(("ws_mod_rsz", &w.id)),
                    Sense::click_and_drag(),
                );
                let hp = ui.painter();
                let h_col = if h_resp.hovered() || is_sel { MA_YELLOW } else { MA_BORDER_STRONG };
                hp.line_segment(
                    [
                        Pos2::new(handle_rect.left() + 4.0, handle_rect.bottom() - 3.0),
                        Pos2::new(handle_rect.right() - 3.0, handle_rect.top() + 4.0),
                    ],
                    Stroke::new(1.5_f32, h_col),
                );
                hp.line_segment(
                    [
                        Pos2::new(handle_rect.left() + 9.0, handle_rect.bottom() - 3.0),
                        Pos2::new(handle_rect.right() - 3.0, handle_rect.top() + 9.0),
                    ],
                    Stroke::new(1.5_f32, h_col),
                );
                if h_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if h_resp.drag_started() {
                    ws_ui.selected_widget_id = Some(w.id.clone());
                    if let Some(pos) = h_resp.interact_pointer_pos() {
                        ws_ui.drag = Some(GridDragState {
                            widget_id: w.id.clone(),
                            kind: DragKind::Resize,
                            start_pointer: pos,
                            orig_col: w.col,
                            orig_row: w.row,
                            orig_col_span: w.col_span,
                            orig_row_span: w.row_span,
                            preview_col: w.col,
                            preview_row: w.row,
                            preview_col_span: w.col_span,
                            preview_row_span: w.row_span,
                        });
                    }
                }
            }
        }

        // Update active drag preview & commit on pointer release
        let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let released = ui.input(|i| i.pointer.any_released());

        if let Some(ref mut d) = ws_ui.drag {
            if let Some(pos) = pointer_pos {
                let dx = pos.x - d.start_pointer.x;
                let dy = pos.y - d.start_pointer.y;
                let d_col = (dx / (col_w + gap)).round() as i32;
                let d_row = (dy / (row_h + gap)).round() as i32;
                match d.kind {
                    DragKind::Move => {
                        let max_col = (GRID_COLS - d.orig_col_span + 1).max(1);
                        d.preview_col = (d.orig_col + d_col).clamp(1, max_col);
                        d.preview_row = (d.orig_row + d_row).clamp(1, MAX_ROWS);
                    }
                    DragKind::Resize => {
                        let max_w = (GRID_COLS - d.orig_col + 1).max(MIN_COL_SPAN);
                        d.preview_col_span = (d.orig_col_span + d_col).clamp(MIN_COL_SPAN, max_w);
                        d.preview_row_span = (d.orig_row_span + d_row).clamp(MIN_ROW_SPAN, MAX_ROW_SPAN);
                    }
                }
            }

            let ghost = cell_rect(d.preview_col, d.preview_row, d.preview_col_span, d.preview_row_span);
            let ghost_col = if d.kind == DragKind::Move { MA_YELLOW } else { MA_CYAN };
            ui.painter().rect(
                ghost,
                CornerRadius::same(7),
                Color32::from_rgba_unmultiplied(ghost_col.r(), ghost_col.g(), ghost_col.b(), 36),
                Stroke::new(2.0_f32, ghost_col),
                StrokeKind::Inside,
            );
            ui.painter().text(
                ghost.center(),
                Align2::CENTER_CENTER,
                format!("C{} F{} · {}×{}", d.preview_col, d.preview_row, d.preview_col_span, d.preview_row_span),
                FontId::monospace(12.0),
                ghost_col,
            );

            if released {
                let done = d.clone();
                ws_ui.drag = None;
                let next = match done.kind {
                    DragKind::Move => {
                        if done.preview_col != done.orig_col || done.preview_row != done.orig_row {
                            Some(move_widget_to(&widgets, &done.widget_id, done.preview_col, done.preview_row))
                        } else {
                            None
                        }
                    }
                    DragKind::Resize => {
                        if done.preview_col_span != done.orig_col_span || done.preview_row_span != done.orig_row_span {
                            Some(resize_widget_to(
                                &widgets,
                                &done.widget_id,
                                done.preview_col_span,
                                done.preview_row_span,
                            ))
                        } else {
                            None
                        }
                    }
                };
                if let Some(updated) = next {
                    widgets_edit = Some(updated);
                }
            }
        }
    };

    if need_scroll {
        egui::ScrollArea::vertical()
            .id_salt("workspace_ma3_scroll")
            .max_height(avail_h)
            .auto_shrink([false, false])
            .show(ui, |ui| render_canvas(ui));
    } else {
        render_canvas(ui);
    }

    // ── Module Catalog Picker Window (targets clicked empty slot or first free slot) ──
    if ws_ui.edit_mode && ws_ui.picker_open {
        let mut open = true;
        let slot_label = match ws_ui.pending_slot {
            Some((c, r)) => format!("Insertar en Col {c}, Fila {r}"),
            None => "Insertar en el primer espacio libre".to_string(),
        };
        egui::Window::new("Añadir Módulo al Workspace")
            .id(egui::Id::new("ws_module_picker_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(548.0)
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(slot_label).size(10.5).color(MA_CYAN));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{} módulos", WORKSPACE_MODULE_CATALOG.len())).size(9.5).color(MA_DIM));
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for cat in ["Todos", "Directo", "Pools", "Control", "FX/Tiempo"] {
                        let sel = ws_ui.picker_category == cat;
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(cat)
                                        .size(9.8)
                                        .strong()
                                        .color(if sel { Color32::BLACK } else { MA_TEXT }),
                                )
                                .fill(if sel { MA_YELLOW } else { MA_KEY }),
                            )
                            .clicked()
                        {
                            ws_ui.picker_category = cat.to_string();
                        }
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .id_salt("ws_picker_scroll")
                    .max_height(380.0)
                    .show(ui, |ui| {
                        let filtered: Vec<&ModuleMeta> = WORKSPACE_MODULE_CATALOG
                            .iter()
                            .filter(|m| ws_ui.picker_category == "Todos" || m.category == ws_ui.picker_category)
                            .collect();
                        egui::Grid::new("ws_picker_grid")
                            .num_columns(3)
                            .spacing([6.0, 6.0])
                            .show(ui, |ui| {
                                for (i, m) in filtered.iter().enumerate() {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(168.0, 56.0), Sense::click());
                                    let p = ui.painter();
                                    p.rect(
                                        r,
                                        CornerRadius::same(6),
                                        if resp.hovered() { MA_KEY_HOVER } else { MA_VOID },
                                        Stroke::new(1.0_f32, if resp.hovered() { MA_YELLOW } else { MA_BORDER }),
                                        StrokeKind::Inside,
                                    );
                                    p.text(
                                        Pos2::new(r.left() + 8.0, r.top() + 14.0),
                                        Align2::LEFT_CENTER,
                                        m.label,
                                        FontId::proportional(10.6),
                                        if resp.hovered() { MA_YELLOW } else { MA_TEXT },
                                    );
                                    p.text(
                                        Pos2::new(r.right() - 8.0, r.top() + 14.0),
                                        Align2::RIGHT_CENTER,
                                        format!("{}×{}", m.default_col_span, m.default_row_span),
                                        FontId::monospace(9.0),
                                        MA_DIM,
                                    );
                                    let desc: String = m.description.chars().take(38).collect();
                                    p.text(
                                        Pos2::new(r.left() + 8.0, r.top() + 36.0),
                                        Align2::LEFT_CENTER,
                                        desc,
                                        FontId::proportional(8.6),
                                        MA_MUTED,
                                    );
                                    if resp.on_hover_text(format!("[{}] {}", m.category, m.description)).clicked() {
                                        let new_id = format!("w-{}-{}", m.widget_type, now_ms());
                                        let new_w = build_widget_at_slot(
                                            new_id.clone(),
                                            m.widget_type,
                                            m.label,
                                            m.default_col_span,
                                            m.default_row_span,
                                            ws_ui.pending_slot,
                                            &widgets,
                                        );
                                        let mut next = widgets.clone();
                                        next.push(new_w);
                                        resolve_collisions(&mut next, &new_id);
                                        ws_ui.selected_widget_id = Some(new_id);
                                        ws_ui.pending_slot = None;
                                        ws_ui.picker_open = false;
                                        widgets_edit = Some(next);
                                    }
                                    if (i + 1) % 3 == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            });
        if !open {
            ws_ui.picker_open = false;
            ws_ui.pending_slot = None;
        }
    }

    if let Some(next_widgets) = widgets_edit {
        action = Some(WorkspaceAction::UpdateWidgets {
            workspace_id: ws_id,
            widgets: next_widgets,
        });
    }

    action
}
