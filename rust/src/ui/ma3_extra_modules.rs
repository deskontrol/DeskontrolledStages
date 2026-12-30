use crate::types::{now_ms, FixtureConfig, GdtfFixtureDefinition};
use crate::ui::fx_view::FxAction;
use crate::ui::ma3_tools::{
    compute_auto_groups, compute_matricks_phases, dedup_preserve_order, default_group_color,
    format_mmss, format_mmss_d, format_wall_clock, FixtureGroup, LayoutTile, Ma3Macro,
    Ma3ToolsState, MacroStep, MatricksConfig, PositionPreset, TimecodeEvent, GROUP_COLOR_PALETTE,
};
use crate::ui::scenes_view::SceneViewAction;
use crate::ui::stage_plot::{fixture_stage_pos, STAGE_H, STAGE_W};
use crate::ui::theme::{
    parse_hex_color, MA_AMBER, MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY,
    MA_KEY_HOVER, MA_MUTED, MA_PINK, MA_PURPLE, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{ma3_vslider, rotary_knob, tiny_badge};
use crate::midi_map::MidiAction;
use crate::ui::workspace_modules::{paint_midi_learn_overlay, WorkspaceAction, WorkspaceCtx};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

fn target_fixture_ids(ctx: &WorkspaceCtx<'_>) -> Vec<String> {
    if ctx.selected_fixture_ids.is_empty() {
        if let Some(ref id) = *ctx.selected_fixture_id {
            return vec![id.clone()];
        }
        ctx.fixtures.iter().map(|f| f.id.clone()).collect()
    } else {
        ctx.selected_fixture_ids.clone()
    }
}

fn hsv_rgb(h_deg: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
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

fn text_contrast(bg: Color32) -> Color32 {
    if bg.r() as u16 + bg.g() as u16 + bg.b() as u16 > 400 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn resolve_fixture_mode<'a>(
    f: &FixtureConfig,
    library: &'a [GdtfFixtureDefinition],
) -> Option<(&'a GdtfFixtureDefinition, &'a crate::types::GdtfDmxMode)> {
    let def = f
        .fixture_def_id
        .as_deref()
        .and_then(|id| library.iter().find(|d| d.id == id))?;
    let mode = f
        .mode_id
        .as_deref()
        .and_then(|id| def.modes.iter().find(|m| m.id == id))
        .or_else(|| def.modes.first())?;
    Some((def, mode))
}

fn avg_dim_pct(ids: &[String], ctx: &WorkspaceCtx<'_>) -> f32 {
    if ids.is_empty() {
        return 0.0;
    }
    let sum: f32 = ids
        .iter()
        .map(|id| ctx.blended_values.get(id).map(|v| v.dim as f32 / 255.0).unwrap_or(0.0))
        .sum();
    (sum / ids.len() as f32).clamp(0.0, 1.0)
}

pub enum GroupEditorEvent {
    Saved {
        name: String,
        fixture_ids: Vec<String>,
        is_new: bool,
    },
    Duplicated {
        name: String,
    },
    Deleted {
        name: String,
        removed_refs: usize,
    },
}

fn valid_group_fixture_ids(raw_ids: &[String], fixtures: &[FixtureConfig]) -> Vec<String> {
    raw_ids
        .iter()
        .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
        .cloned()
        .collect()
}

fn matches_fixture_set(a: &[String], b: &[String]) -> bool {
    !a.is_empty() && a.len() == b.len() && a.iter().all(|id| b.contains(id))
}

/// 1. grandMA3 Groups Pool (full create / edit / duplicate / reorder / live level / safe delete)
pub fn render_groups_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let auto_groups = compute_auto_groups(ctx.fixtures);
    let custom_groups = ctx.ma3_tools.data.groups.clone();
    let shift_held = ui.input(|i| i.modifiers.shift);

    // Compact creator bar: quick input + quick create from selection + open full editor
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let tw = (avail_w - 122.0).max(60.0);
        ui.add_sized(
            [tw, 20.0],
            egui::TextEdit::singleline(&mut ctx.ma3_tools.new_group_name)
                .hint_text("Nuevo grupo..."),
        );
        if ui
            .add_sized(
                [50.0, 20.0],
                egui::Button::new(egui::RichText::new("+ Sel").size(9.5).strong().color(Color32::BLACK))
                    .fill(MA_YELLOW),
            )
            .on_hover_text("Crear grupo rápido con la selección actual")
            .clicked()
        {
            let ids = target_fixture_ids(ctx);
            if !ids.is_empty() {
                let raw_name = ctx.ma3_tools.new_group_name.trim().to_string();
                let name = if raw_name.is_empty() {
                    format!("Grupo {}", ctx.ma3_tools.data.groups.len() + 1)
                } else {
                    raw_name
                };
                let color_hex = GROUP_COLOR_PALETTE
                    [ctx.ma3_tools.data.groups.len() % GROUP_COLOR_PALETTE.len()]
                .1
                .to_string();
                let new_id = ctx.ma3_tools.next_group_id();
                ctx.ma3_tools.data.groups.push(FixtureGroup {
                    id: new_id,
                    name,
                    fixture_ids: dedup_preserve_order(ids),
                    color_hex,
                    description: String::new(),
                    master_pct: 100,
                });
                ctx.ma3_tools.new_group_name.clear();
                ctx.ma3_tools.dirty = true;
            }
        }
        if ui
            .add_sized(
                [58.0, 20.0],
                egui::Button::new(egui::RichText::new("+ Nuevo").size(9.5).strong().color(MA_CYAN))
                    .fill(MA_KEY),
            )
            .on_hover_text("Abrir editor completo de grupos")
            .clicked()
        {
            let ids = target_fixture_ids(ctx);
            ctx.ma3_tools.open_new_group_editor(ids);
        }
    });

    // Active custom group quick-action strip (tracks exact selection match or last-clicked custom group)
    let active_custom = custom_groups
        .iter()
        .find(|g| {
            let valid = valid_group_fixture_ids(&g.fixture_ids, ctx.fixtures);
            matches_fixture_set(&valid, ctx.selected_fixture_ids)
        })
        .or_else(|| {
            ctx.ma3_tools
                .active_custom_group_id
                .as_deref()
                .and_then(|aid| custom_groups.iter().find(|g| g.id == aid))
        });
    if let Some(ag) = active_custom {
        let valid_ids = valid_group_fixture_ids(&ag.fixture_ids, ctx.fixtures);
        let group_col = parse_hex_color(&ag.color_hex, MA_CYAN);
        ui.add_space(3.0);
        egui::Frame::new()
            .fill(MA_VOID)
            .stroke(Stroke::new(1.0_f32, group_col))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(5, 3))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                    ui.label(
                        egui::RichText::new(&ag.name)
                            .size(9.5)
                            .strong()
                            .color(group_col),
                    );
                    if ui
                        .small_button("Editar")
                        .on_hover_text("Editar nombre, color, orden y focos")
                        .clicked()
                    {
                        ctx.ma3_tools.open_edit_group_editor(&ag.id);
                    }
                    if ui
                        .add_enabled(
                            !ctx.selected_fixture_ids.is_empty(),
                            egui::Button::new(egui::RichText::new("Sob.").size(9.5)),
                        )
                        .on_hover_text("Sobrescribir focos del grupo con la selección actual")
                        .clicked()
                    {
                        let sel = ctx.selected_fixture_ids.clone();
                        ctx.ma3_tools.overwrite_group_fixtures(&ag.id, sel);
                    }
                    if ui
                        .add_enabled(
                            !ctx.selected_fixture_ids.is_empty(),
                            egui::Button::new(egui::RichText::new("+Sum").size(9.5)),
                        )
                        .on_hover_text("Añadir (merge) la selección actual a este grupo")
                        .clicked()
                    {
                        let sel = ctx.selected_fixture_ids.clone();
                        ctx.ma3_tools.merge_group_fixtures(&ag.id, sel);
                    }
                    if ui
                        .small_button("Dup")
                        .on_hover_text("Duplicar este grupo")
                        .clicked()
                    {
                        if let Some(new_id) = ctx.ma3_tools.duplicate_group(&ag.id) {
                            ctx.ma3_tools.active_custom_group_id = Some(new_id);
                        }
                    }
                    let pos = custom_groups.iter().position(|g| g.id == ag.id).unwrap_or(0);
                    if ui
                        .add_enabled(
                            pos > 0,
                            egui::Button::new(egui::RichText::new("←").size(9.5)),
                        )
                        .on_hover_text("Mover grupo a la izquierda")
                        .clicked()
                    {
                        ctx.ma3_tools.move_group(&ag.id, -1);
                    }
                    if ui
                        .add_enabled(
                            pos + 1 < custom_groups.len(),
                            egui::Button::new(egui::RichText::new("→").size(9.5)),
                        )
                        .on_hover_text("Mover grupo a la derecha")
                        .clicked()
                    {
                        ctx.ma3_tools.move_group(&ag.id, 1);
                    }
                    if ui
                        .small_button("0%")
                        .on_hover_text("Apagar todos los focos del grupo")
                        .clicked()
                    {
                        let map = valid_ids.iter().map(|id| (id.clone(), 0u8)).collect();
                        *action = Some(WorkspaceAction::SetFixtureDimMap(map));
                    }
                    if ui
                        .small_button(egui::RichText::new("FL").color(MA_YELLOW))
                        .on_hover_text(format!(
                            "Encender grupo al tope de su master ({}%)",
                            ag.master_pct
                        ))
                        .clicked()
                    {
                        let dim = ((ag.master_pct.min(100) as f32 / 100.0) * 255.0).round() as u8;
                        let map = valid_ids.iter().map(|id| (id.clone(), dim)).collect();
                        *action = Some(WorkspaceAction::SetFixtureDimMap(map));
                    }

                    let mut dim_pct = (avg_dim_pct(&valid_ids, ctx) * 100.0).round();
                    let slider = ui.add_sized(
                        [62.0, 14.0],
                        egui::Slider::new(&mut dim_pct, 0.0..=100.0).show_value(false),
                    );
                    if slider.changed() {
                        let scaled =
                            ((dim_pct / 100.0) * (ag.master_pct.min(100) as f32 / 100.0) * 255.0)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                        let map = valid_ids.iter().map(|id| (id.clone(), scaled)).collect();
                        *action = Some(WorkspaceAction::SetFixtureDimMap(map));
                    }

                    let confirming =
                        ctx.ma3_tools.pending_delete_group_id.as_deref() == Some(ag.id.as_str());
                    if confirming {
                        let impact = ctx.ma3_tools.group_delete_impact(&ag.id);
                        let warn_txt = if impact.total() > 0 {
                            format!("¿Borrar (+{} ref)?", impact.total())
                        } else {
                            "¿Borrar?".to_string()
                        };
                        ui.label(egui::RichText::new(warn_txt).size(9.0).color(MA_RED));
                        if ui
                            .small_button(egui::RichText::new("Sí").color(MA_RED))
                            .clicked()
                        {
                            ctx.ma3_tools.delete_group(&ag.id);
                        }
                        if ui.small_button("No").clicked() {
                            ctx.ma3_tools.pending_delete_group_id = None;
                        }
                    } else if ui
                        .small_button(egui::RichText::new("Del").color(MA_RED))
                        .on_hover_text("Eliminar este grupo (con confirmación)")
                        .clicked()
                    {
                        ctx.ma3_tools.pending_delete_group_id = Some(ag.id.clone());
                    }
                });
            });
    }

    ui.add_space(4.0);

    let scroll_h = ui.available_height().max(24.0);
    let mut edit_group_id: Option<String> = None;
    let mut clone_auto: Option<(String, Vec<String>, String)> = None;
    let gap = 5.0_f32;
    let cols = ((avail_w + gap) / 88.0).floor().clamp(2.0, 8.0) as usize;
    let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(62.0, 128.0);
    let tile_h = 46.0_f32;

    egui::ScrollArea::vertical()
        .id_salt(format!("ws_groups_{widget_id}"))
        .max_height(scroll_h)
        .show(ui, |ui| {
            struct GroupTileItem {
                id: String,
                name: String,
                description: String,
                ids: Vec<String>,
                color_hex: String,
                master_pct: u8,
                is_custom: bool,
            }

            let mut items: Vec<GroupTileItem> = auto_groups
                .into_iter()
                .map(|(id, name, ids)| GroupTileItem {
                    id,
                    name,
                    description: String::new(),
                    ids,
                    color_hex: "#FACC15".to_string(),
                    master_pct: 100,
                    is_custom: false,
                })
                .collect();
            for g in &custom_groups {
                let valid = valid_group_fixture_ids(&g.fixture_ids, ctx.fixtures);
                items.push(GroupTileItem {
                    id: g.id.clone(),
                    name: g.name.clone(),
                    description: g.description.clone(),
                    ids: valid,
                    color_hex: g.color_hex.clone(),
                    master_pct: g.master_pct,
                    is_custom: true,
                });
            }

            if items.is_empty() {
                ui.label(
                    egui::RichText::new("Sin focos parcheados. Usa '+ Nuevo' para crear un grupo.")
                        .size(10.5)
                        .color(MA_DIM),
                );
                return;
            }

            egui::Grid::new(format!("ws_groups_grid_{widget_id}"))
                .spacing([gap, gap])
                .show(ui, |ui| {
                    for (idx, item) in items.iter().enumerate() {
                        let is_selected = matches_fixture_set(&item.ids, ctx.selected_fixture_ids);
                        let partial = !is_selected
                            && item.ids.iter().any(|id| ctx.selected_fixture_ids.contains(id));
                        let avg = avg_dim_pct(&item.ids, ctx);

                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click());
                        let p = ui.painter();
                        let accent = if item.is_custom {
                            parse_hex_color(&item.color_hex, MA_CYAN)
                        } else {
                            MA_YELLOW
                        };
                        let border = if is_selected {
                            MA_YELLOW
                        } else if partial {
                            accent
                        } else if resp.hovered() {
                            MA_BORDER_STRONG
                        } else if item.is_custom {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110)
                        } else {
                            MA_BORDER
                        };
                        p.rect(
                            rect,
                            CornerRadius::same(5),
                            if is_selected {
                                Color32::from_rgb(0x28, 0x25, 0x16)
                            } else if resp.hovered() {
                                MA_KEY_HOVER
                            } else {
                                MA_VOID
                            },
                            Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, border),
                            StrokeKind::Inside,
                        );
                        // Thin top color strip for custom groups
                        if item.is_custom {
                            p.rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                                    Vec2::new((rect.width() - 2.0).max(0.0), 2.5),
                                ),
                                CornerRadius::same(2),
                                accent,
                            );
                        }
                        p.text(
                            Pos2::new(rect.left() + 5.0, rect.top() + 10.0),
                            Align2::LEFT_CENTER,
                            format!("G{}", idx + 1),
                            FontId::monospace(8.5),
                            accent,
                        );
                        let top_right = if item.is_custom && item.master_pct < 100 {
                            format!("{} M{}%", item.ids.len(), item.master_pct)
                        } else {
                            format!("{}", item.ids.len())
                        };
                        p.text(
                            Pos2::new(rect.right() - 5.0, rect.top() + 10.0),
                            Align2::RIGHT_CENTER,
                            top_right,
                            FontId::monospace(8.0),
                            MA_MUTED,
                        );
                        let short: String = item.name.chars().take(13).collect();
                        p.text(
                            Pos2::new(rect.center().x, rect.center().y + 2.0),
                            Align2::CENTER_CENTER,
                            short,
                            FontId::proportional(10.0),
                            if is_selected { Color32::WHITE } else { MA_TEXT },
                        );
                        let bar = Rect::from_min_max(
                            Pos2::new(rect.left() + 4.0, rect.bottom() - 7.0),
                            Pos2::new(rect.right() - 4.0, rect.bottom() - 3.5),
                        );
                        p.rect_filled(
                            bar,
                            CornerRadius::same(2),
                            Color32::from_rgb(0x1E, 0x25, 0x31),
                        );
                        if avg > 0.01 {
                            p.rect_filled(
                                Rect::from_min_size(
                                    bar.min,
                                    Vec2::new(bar.width() * avg, bar.height()),
                                ),
                                CornerRadius::same(2),
                                accent,
                            );
                        }

                        let desc_line = if item.description.is_empty() {
                            String::new()
                        } else {
                            format!("\n{}", item.description)
                        };
                        let hint = if item.is_custom {
                            format!(
                                "{} ({} focos · Master {}%){desc_line}\nClic: seleccionar · Shift: sumar · Clic der.: editar",
                                item.name,
                                item.ids.len(),
                                item.master_pct
                            )
                        } else {
                            format!(
                                "{} ({} focos · auto)\nClic: seleccionar · Shift: sumar · Clic der.: clonar como editable",
                                item.name,
                                item.ids.len()
                            )
                        };
                        let grp_mact = if item.is_custom {
                            MidiAction::GroupIdSelect {
                                group_id: item.id.clone(),
                            }
                        } else {
                            MidiAction::GroupSelectIndex { index: idx }
                        };
                        paint_midi_learn_overlay(p, rect, &ctx.midi_learn, &grp_mact);
                        let resp = resp.on_hover_text(if ctx.midi_learn.active {
                            format!("{}\nClic para asignar MIDI", item.name)
                        } else {
                            hint
                        });
                        if resp.clicked() {
                            if ctx.midi_learn.active {
                                *action = Some(WorkspaceAction::ArmMidiLearn {
                                    action: grp_mact,
                                    label: format!("Grupo: {}", item.name),
                                });
                            } else {
                                ctx.ma3_tools.pending_delete_group_id = None;
                                if item.is_custom {
                                    ctx.ma3_tools.active_custom_group_id = Some(item.id.clone());
                                } else {
                                    ctx.ma3_tools.active_custom_group_id = None;
                                }
                                if shift_held {
                                    let mut next = ctx.selected_fixture_ids.clone();
                                    for id in &item.ids {
                                        if !next.contains(id) {
                                            next.push(id.clone());
                                        }
                                    }
                                    *action = Some(WorkspaceAction::SelectFixtures(next));
                                } else {
                                    *action = Some(WorkspaceAction::SelectFixtures(item.ids.clone()));
                                }
                            }
                        } else if resp.secondary_clicked() && !ctx.midi_learn.active {
                            if item.is_custom {
                                edit_group_id = Some(item.id.clone());
                            } else {
                                clone_auto = Some((
                                    format!("{} (copia)", item.name),
                                    item.ids.clone(),
                                    default_group_color(),
                                ));
                            }
                        }

                        if (idx + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

    if let Some(eid) = edit_group_id {
        ctx.ma3_tools.open_edit_group_editor(&eid);
    }
    if let Some((cname, cids, ccol)) = clone_auto {
        ctx.ma3_tools.clone_to_group_editor(&cname, cids, &ccol);
    }
}

/// Standalone root-level modal for creating, editing, reordering, duplicating, and safely deleting groups.
pub fn render_group_editor_modal(
    ctx: &egui::Context,
    ma3_tools: &mut Ma3ToolsState,
    fixtures: &[FixtureConfig],
    current_selection: &[String],
) -> Option<GroupEditorEvent> {
    if ma3_tools.group_editor.is_none() {
        return None;
    }

    let is_editing = ma3_tools
        .group_editor
        .as_ref()
        .and_then(|d| d.editing_id.as_ref())
        .is_some();
    let title = if is_editing {
        "Editar Grupo"
    } else {
        "Nuevo Grupo"
    };

    let mut open = true;
    let mut event: Option<GroupEditorEvent> = None;
    let mut should_save = false;
    let mut should_cancel = false;
    let mut duplicate_id: Option<String> = None;
    let mut delete_id: Option<String> = None;

    let impact = ma3_tools
        .group_editor
        .as_ref()
        .and_then(|d| d.editing_id.as_deref())
        .map(|id| ma3_tools.group_delete_impact(id))
        .unwrap_or_default();

    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(600.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let Some(draft) = ma3_tools.group_editor.as_mut() else {
                return;
            };

            egui::Grid::new("ma3_group_editor_form")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Nombre *:");
                    let name_resp = ui.add_sized(
                        [280.0, 22.0],
                        egui::TextEdit::singleline(&mut draft.name)
                            .hint_text("Ej. Wash Frontal, Contras, Spots..."),
                    );
                    if name_resp.changed() {
                        draft.error = None;
                    }
                    ui.end_row();

                    ui.label("Nota:");
                    ui.add_sized(
                        [280.0, 22.0],
                        egui::TextEdit::singleline(&mut draft.description)
                            .hint_text("Descripción opcional del grupo"),
                    );
                    ui.end_row();

                    ui.label("Color:");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (cname, hex) in GROUP_COLOR_PALETTE {
                            let c = parse_hex_color(hex, MA_CYAN);
                            let selected = draft.color_hex.eq_ignore_ascii_case(hex);
                            let (sr, sr_resp) =
                                ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                            ui.painter().rect(
                                sr,
                                CornerRadius::same(4),
                                c,
                                Stroke::new(
                                    if selected { 2.2_f32 } else { 1.0_f32 },
                                    if selected { Color32::WHITE } else { MA_BORDER },
                                ),
                                StrokeKind::Inside,
                            );
                            if sr_resp.on_hover_text(*cname).clicked() {
                                draft.color_hex = (*hex).to_string();
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Group Master:");
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut draft.master_pct, 0..=100).suffix("%"));
                        ui.label(
                            egui::RichText::new("Tope al lanzar FL / fader del grupo")
                                .size(9.5)
                                .color(MA_DIM),
                        );
                    });
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.separator();

            // Batch fixture selection presets
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                ui.label(
                    egui::RichText::new("Selección rápida:")
                        .size(10.0)
                        .strong()
                        .color(MA_MUTED),
                );
                if ui.small_button("Todos").clicked() {
                    draft.fixture_ids = fixtures.iter().map(|f| f.id.clone()).collect();
                }
                if ui.small_button("Ninguno").clicked() {
                    draft.fixture_ids.clear();
                }
                if ui.small_button("Impares").clicked() {
                    draft.fixture_ids = fixtures
                        .iter()
                        .filter(|f| f.number % 2 == 1)
                        .map(|f| f.id.clone())
                        .collect();
                }
                if ui.small_button("Pares").clicked() {
                    draft.fixture_ids = fixtures
                        .iter()
                        .filter(|f| f.number % 2 == 0)
                        .map(|f| f.id.clone())
                        .collect();
                }
                if ui.small_button("Izq").clicked() {
                    let mid = (STAGE_W as f64) * 0.5;
                    draft.fixture_ids = fixtures
                        .iter()
                        .filter(|f| fixture_stage_pos(f).x <= mid)
                        .map(|f| f.id.clone())
                        .collect();
                }
                if ui.small_button("Der").clicked() {
                    let mid = (STAGE_W as f64) * 0.5;
                    draft.fixture_ids = fixtures
                        .iter()
                        .filter(|f| fixture_stage_pos(f).x >= mid)
                        .map(|f| f.id.clone())
                        .collect();
                }
                if ui
                    .add_enabled(
                        !current_selection.is_empty(),
                        egui::Button::new(egui::RichText::new("Reemplazar con sel.").size(10.0)),
                    )
                    .clicked()
                {
                    draft.fixture_ids = dedup_preserve_order(current_selection.to_vec());
                }
                if ui
                    .add_enabled(
                        !current_selection.is_empty(),
                        egui::Button::new(egui::RichText::new("+ Sumar sel.").size(10.0)),
                    )
                    .clicked()
                {
                    for id in current_selection {
                        if !draft.fixture_ids.contains(id) {
                            draft.fixture_ids.push(id.clone());
                        }
                    }
                }
            });

            ui.add_space(6.0);

            // Two-column layout: Available fixtures (left) & Ordered group members (right)
            ui.columns(2, |cols| {
                cols[0].label(
                    egui::RichText::new(format!("Focos parcheados ({})", fixtures.len()))
                        .size(10.0)
                        .strong()
                        .color(MA_MUTED),
                );
                cols[0].add_space(2.0);
                egui::Frame::new()
                    .fill(MA_VOID)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(6))
                    .show(&mut cols[0], |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("group_editor_avail_fix")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                if fixtures.is_empty() {
                                    ui.label(
                                        egui::RichText::new("No hay focos en el patch.")
                                            .size(10.0)
                                            .color(MA_DIM),
                                    );
                                }
                                for f in fixtures {
                                    let mut checked = draft.fixture_ids.contains(&f.id);
                                    let label = if !f.zone_label.trim().is_empty() {
                                        format!("#{} {} · {}", f.number, f.name, f.zone_label.trim())
                                    } else {
                                        format!("#{} {}", f.number, f.name)
                                    };
                                    if ui.checkbox(&mut checked, label).changed() {
                                        if checked {
                                            if !draft.fixture_ids.contains(&f.id) {
                                                draft.fixture_ids.push(f.id.clone());
                                            }
                                        } else {
                                            draft.fixture_ids.retain(|id| id != &f.id);
                                        }
                                    }
                                }
                            });
                    });

                // Keep only fixtures that still exist when previewing count
                cols[1].label(
                    egui::RichText::new(format!(
                        "Orden de selección ({}) — afecta MAtricks/FX",
                        draft.fixture_ids.len()
                    ))
                    .size(10.0)
                    .strong()
                    .color(MA_CYAN),
                );
                cols[1].add_space(2.0);
                egui::Frame::new()
                    .fill(MA_VOID)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(6))
                    .show(&mut cols[1], |ui| {
                        let mut move_req: Option<(usize, isize)> = None;
                        let mut remove_idx: Option<usize> = None;
                        egui::ScrollArea::vertical()
                            .id_salt("group_editor_member_fix")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                if draft.fixture_ids.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Grupo vacío. Marca focos a la izquierda.")
                                            .size(10.0)
                                            .color(MA_DIM),
                                    );
                                }
                                let total = draft.fixture_ids.len();
                                for (i, fid) in draft.fixture_ids.iter().enumerate() {
                                    let label = fixtures
                                        .iter()
                                        .find(|f| &f.id == fid)
                                        .map(|f| format!("{}. #{} {}", i + 1, f.number, f.name))
                                        .unwrap_or_else(|| format!("{}. (foco eliminado)", i + 1));
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.label(
                                            egui::RichText::new(label).size(10.0).color(MA_TEXT),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button(egui::RichText::new("X").color(MA_RED))
                                                    .on_hover_text("Quitar del grupo")
                                                    .clicked()
                                                {
                                                    remove_idx = Some(i);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        i + 1 < total,
                                                        egui::Button::new(egui::RichText::new("↓").size(9.5)),
                                                    )
                                                    .on_hover_text("Bajar en el orden")
                                                    .clicked()
                                                {
                                                    move_req = Some((i, 1));
                                                }
                                                if ui
                                                    .add_enabled(
                                                        i > 0,
                                                        egui::Button::new(egui::RichText::new("↑").size(9.5)),
                                                    )
                                                    .on_hover_text("Subir en el orden")
                                                    .clicked()
                                                {
                                                    move_req = Some((i, -1));
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        if let Some((i, delta)) = move_req {
                            let target = (i as isize + delta) as usize;
                            if target < draft.fixture_ids.len() {
                                draft.fixture_ids.swap(i, target);
                            }
                        }
                        if let Some(ri) = remove_idx {
                            draft.fixture_ids.remove(ri);
                        }
                    });
            });

            if let Some(ref err) = draft.error {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(err).size(10.5).color(MA_RED));
            }

            ui.add_space(8.0);
            ui.separator();

            // Footer buttons
            ui.horizontal(|ui| {
                let save_label = if draft.editing_id.is_some() {
                    "Guardar cambios"
                } else {
                    "Crear grupo"
                };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(save_label).strong().color(Color32::BLACK),
                        )
                        .fill(MA_GREEN),
                    )
                    .clicked()
                {
                    should_save = true;
                }
                let edit_id_opt = draft.editing_id.clone();
                if let Some(eid) = edit_id_opt {
                    if ui.button("Duplicar").clicked() {
                        duplicate_id = Some(eid.clone());
                    }
                    if draft.confirm_delete {
                        let msg = if impact.total() > 0 {
                            format!(
                                "¿Borrar grupo + {} ref. ({} Layout, {} Timecode)?",
                                impact.total(),
                                impact.layout_tiles,
                                impact.timecode_events
                            )
                        } else {
                            "¿Seguro que deseas borrar este grupo?".to_string()
                        };
                        ui.label(egui::RichText::new(msg).size(9.5).color(MA_RED));
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Confirmar borrado")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(MA_RED),
                            )
                            .clicked()
                        {
                            delete_id = Some(eid);
                        }
                        if ui.button("No").clicked() {
                            draft.confirm_delete = false;
                        }
                    } else if ui
                        .button(egui::RichText::new("Eliminar").color(MA_RED))
                        .clicked()
                    {
                        draft.confirm_delete = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancelar").clicked() {
                        should_cancel = true;
                    }
                });
            });
        });

    if should_save {
        if let Ok((saved_id, is_new)) = ma3_tools.save_group_editor() {
            if let Some(g) = ma3_tools.data.groups.iter().find(|g| g.id == saved_id) {
                let valid = valid_group_fixture_ids(&g.fixture_ids, fixtures);
                event = Some(GroupEditorEvent::Saved {
                    name: g.name.clone(),
                    fixture_ids: valid,
                    is_new,
                });
            }
        }
    } else if let Some(did) = duplicate_id {
        if let Some(new_id) = ma3_tools.duplicate_group(&did) {
            let name = ma3_tools
                .data
                .groups
                .iter()
                .find(|g| g.id == new_id)
                .map(|g| g.name.clone())
                .unwrap_or_default();
            ma3_tools.open_edit_group_editor(&new_id);
            event = Some(GroupEditorEvent::Duplicated { name });
        }
    } else if let Some(del_id) = delete_id {
        let name = ma3_tools
            .data
            .groups
            .iter()
            .find(|g| g.id == del_id)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let removed = ma3_tools.delete_group(&del_id);
        event = Some(GroupEditorEvent::Deleted {
            name,
            removed_refs: removed.total(),
        });
    } else if !open || should_cancel {
        ma3_tools.group_editor = None;
    }

    event
}

/// 2. grandMA3 Live Fixture Sheet
pub fn render_fixture_sheet_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    _avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let any_fx = ctx.fx_instances.iter().any(|i| i.enabled);
    let any_scene = ctx.active_scene_id.is_some();

    // Header bar
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(egui::RichText::new("#").size(9.0).strong().color(MA_MUTED));
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Foco").size(9.0).strong().color(MA_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new("SRC").size(9.0).strong().color(MA_MUTED));
            ui.add_space(10.0);
            ui.label(egui::RichText::new("DMX").size(9.0).strong().color(MA_MUTED));
            if avail_w > 340.0 {
                ui.add_space(12.0);
                ui.label(egui::RichText::new("SH").size(9.0).strong().color(MA_MUTED));
                ui.add_space(10.0);
                ui.label(egui::RichText::new("UV").size(9.0).strong().color(MA_MUTED));
            }
            ui.add_space(12.0);
            ui.label(egui::RichText::new("COL").size(9.0).strong().color(MA_MUTED));
            ui.add_space(16.0);
            ui.label(egui::RichText::new("DIM").size(9.0).strong().color(MA_MUTED));
        });
    });
    ui.separator();

    let scroll_h = ui.available_height().max(24.0);
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_fixsheet_{widget_id}"))
        .max_height(scroll_h)
        .show(ui, |ui| {
            let row_w = (avail_w - 8.0).max(160.0);
            for (idx, f) in ctx.fixtures.iter().enumerate() {
                let v = ctx.blended_values.get(&f.id);
                let raw_dim = v.map(|x| x.dim).unwrap_or(0);
                let eff_dim = if ctx.blackout {
                    0
                } else {
                    ((raw_dim as f32) * (ctx.master_dimmer as f32 / 100.0)).round() as u8
                };
                let pct = ((eff_dim as f32 / 255.0) * 100.0).round() as u8;
                let (r, g, b, uv, sh) = v
                    .map(|x| (x.r, x.g, x.b, x.uv, x.shutter))
                    .unwrap_or((0, 0, 0, 0, 0));
                let is_sel = ctx.selected_fixture_ids.contains(&f.id)
                    || ctx.selected_fixture_id.as_deref() == Some(f.id.as_str());
                let (src_lbl, src_col) = if ctx.blackout {
                    ("BO", MA_RED)
                } else if any_fx && eff_dim > 0 {
                    ("FX", MA_CYAN)
                } else if any_scene && eff_dim > 0 {
                    ("ESC", MA_YELLOW)
                } else if eff_dim > 0 {
                    ("MAN", MA_GREEN)
                } else {
                    ("—", MA_DIM)
                };

                let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 21.0), Sense::click());
                let p = ui.painter();
                let bg = if is_sel {
                    Color32::from_rgb(0x18, 0x32, 0x3B)
                } else if resp.hovered() {
                    MA_KEY_HOVER
                } else if idx % 2 == 1 {
                    Color32::from_rgb(0x13, 0x19, 0x22)
                } else {
                    Color32::TRANSPARENT
                };
                p.rect_filled(rect, CornerRadius::same(3), bg);
                if is_sel {
                    p.rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0_f32, MA_CYAN), StrokeKind::Inside);
                }

                p.text(
                    Pos2::new(rect.left() + 5.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}", f.number),
                    FontId::monospace(9.5),
                    if is_sel { MA_CYAN } else { MA_MUTED },
                );
                let max_ch = if avail_w > 340.0 { 16 } else { 11 };
                let fname: String = f.name.chars().take(max_ch).collect();
                p.text(
                    Pos2::new(rect.left() + 26.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    fname,
                    FontId::proportional(9.8),
                    if is_sel { Color32::WHITE } else { MA_TEXT },
                );

                // Right-aligned telemetry columns
                let rx = rect.right();
                p.text(
                    Pos2::new(rx - 6.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    src_lbl,
                    FontId::monospace(8.5),
                    src_col,
                );
                p.text(
                    Pos2::new(rx - 36.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{:03}", f.start_address),
                    FontId::monospace(9.0),
                    MA_DIM,
                );
                let mut col_x = rx - 70.0;
                if avail_w > 340.0 {
                    p.text(
                        Pos2::new(col_x, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{sh:03}"),
                        FontId::monospace(8.8),
                        if sh > 0 { MA_AMBER } else { MA_DIM },
                    );
                    col_x -= 30.0;
                    p.text(
                        Pos2::new(col_x, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{uv:03}"),
                        FontId::monospace(8.8),
                        if uv > 0 { MA_PURPLE } else { MA_DIM },
                    );
                    col_x -= 30.0;
                }
                let swatch_r = Rect::from_center_size(Pos2::new(col_x - 8.0, rect.center().y), Vec2::new(14.0, 12.0));
                p.rect(
                    swatch_r,
                    CornerRadius::same(2),
                    Color32::from_rgb(r, g, b),
                    Stroke::new(1.0_f32, MA_BORDER_STRONG),
                    StrokeKind::Inside,
                );
                let dim_x = col_x - 28.0;
                let dim_bar = Rect::from_center_size(Pos2::new(dim_x - 24.0, rect.center().y), Vec2::new(34.0, 7.0));
                p.rect_filled(dim_bar, CornerRadius::same(2), MA_VOID);
                if pct > 0 {
                    p.rect_filled(
                        Rect::from_min_size(dim_bar.min, Vec2::new(dim_bar.width() * (pct as f32 / 100.0), dim_bar.height())),
                        CornerRadius::same(2),
                        if ctx.blackout { MA_RED } else { MA_YELLOW },
                    );
                }
                p.text(
                    Pos2::new(dim_x + 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{pct:3}%"),
                    FontId::monospace(9.0),
                    if pct > 0 { MA_YELLOW } else { MA_DIM },
                );

                if resp.on_hover_text(format!("Foco #{}: {} · Clic para seleccionar", f.number, f.name)).clicked() {
                    *action = Some(WorkspaceAction::SelectFixtures(vec![f.id.clone()]));
                }
            }
        });
}

/// 3. grandMA3 Xkeys / Quick Bumps (Momentary Hold + Live Busking Keys)
pub fn render_xkeys_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    struct BumpDef {
        id: &'static str,
        label: &'static str,
        col: Color32,
        dim: Option<u8>,
        rgb: Option<(u8, u8, u8, u8)>,
        shutter: Option<u8>,
    }

    const BUMPS: [BumpDef; 6] = [
        BumpDef { id: "blinder", label: "BLINDER\n(Hold)", col: Color32::from_rgb(255, 240, 200), dim: Some(255), rgb: Some((255, 244, 214, 0)), shutter: Some(0) },
        BumpDef { id: "strobe", label: "STROBE\n(Hold)", col: MA_YELLOW, dim: Some(255), rgb: Some((255, 255, 255, 0)), shutter: Some(245) },
        BumpDef { id: "flash", label: "FLASH\n(Hold)", col: MA_CYAN, dim: Some(255), rgb: None, shutter: Some(0) },
        BumpDef { id: "red", label: "RED BUMP\n(Hold)", col: MA_RED, dim: Some(255), rgb: Some((255, 20, 32, 0)), shutter: None },
        BumpDef { id: "cyan", label: "CYAN BUMP\n(Hold)", col: Color32::from_rgb(0, 229, 255), dim: Some(255), rgb: Some((0, 229, 255, 20)), shutter: None },
        BumpDef { id: "uv", label: "UV BUMP\n(Hold)", col: MA_PURPLE, dim: Some(255), rgb: Some((75, 28, 255, 255)), shutter: None },
    ];

    let cols = if avail_w > 340.0 { 4 } else { 3 };
    let gap = 5.0_f32;
    let total_keys = 12usize;
    let rows = (total_keys + cols - 1) / cols;
    let kw = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(46.0);
    let kh = ((avail_h - gap * (rows as f32 - 1.0)) / rows as f32).clamp(28.0, 58.0);

    let mut held_now: Option<&BumpDef> = None;
    let mut cell = 0usize;

    egui::Grid::new(format!("ws_xkeys_{widget_id}"))
        .spacing([gap, gap])
        .show(ui, |ui| {
            for b in &BUMPS {
                let is_active = ctx.ma3_tools.active_bump_id.as_deref() == Some(b.id);
                let fill = if is_active {
                    b.col
                } else {
                    Color32::from_rgba_unmultiplied(b.col.r(), b.col.g(), b.col.b(), 46)
                };
                let fg = if is_active { text_contrast(b.col) } else { MA_TEXT };
                let btn = egui::Button::new(egui::RichText::new(b.label).size(9.2).strong().color(fg))
                    .fill(fill)
                    .stroke(Stroke::new(if is_active { 1.8_f32 } else { 1.0_f32 }, b.col))
                    .min_size(Vec2::new(kw, kh));
                let resp = ui.add(btn);
                if resp.is_pointer_button_down_on() {
                    held_now = Some(b);
                }
                cell += 1;
                if cell % cols == 0 {
                    ui.end_row();
                }
            }

            // Static trigger / toggle keys
            let freeze_on = ctx.ma3_tools.freeze_active;
            let specials: [(&str, Color32, bool, u8); 6] = [
                ("BLACKOUT", MA_RED, ctx.blackout, 0),
                (if freeze_on { "FREEZE ON" } else { "FREEZE" }, MA_CYAN, freeze_on, 1),
                ("GO CUE", MA_GREEN, false, 2),
                ("BACK CUE", MA_TEXT, false, 3),
                ("OFF FX", MA_PURPLE, false, 4),
                ("OFF CL", MA_AMBER, false, 5),
            ];
            for (lbl, col, active, kind) in specials {
                let fill = if active {
                    col
                } else {
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36)
                };
                let fg = if active { text_contrast(col) } else { MA_TEXT };
                let btn = egui::Button::new(egui::RichText::new(lbl).size(9.5).strong().color(fg))
                    .fill(fill)
                    .stroke(Stroke::new(if active { 1.6_f32 } else { 1.0_f32 }, col))
                    .min_size(Vec2::new(kw, kh));
                if ui.add(btn).clicked() {
                    *action = Some(match kind {
                        0 => WorkspaceAction::ToggleBlackout,
                        1 => WorkspaceAction::ToggleFreeze,
                        2 => WorkspaceAction::CueActiveTransport("go".to_string()),
                        3 => WorkspaceAction::CueActiveTransport("back".to_string()),
                        4 => WorkspaceAction::StopAllFx,
                        _ => WorkspaceAction::CueActiveTransport("off".to_string()),
                    });
                }
                cell += 1;
                if cell % cols == 0 {
                    ui.end_row();
                }
            }
        });

    if let Some(b) = held_now {
        if ctx.ma3_tools.active_bump_id.as_deref() != Some(b.id) {
            *action = Some(WorkspaceAction::TriggerBump {
                id: b.id.to_string(),
                label: b.label.replace('\n', " "),
                dim: b.dim,
                rgb: b.rgb,
                shutter: b.shutter,
            });
        }
    } else if ctx.ma3_tools.active_bump_id.is_some() && action.is_none() {
        *action = Some(WorkspaceAction::ReleaseBump);
    }
}

/// 4. grandMA3 Position XY Pad & Presets
pub fn render_position_xy_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let ids = target_fixture_ids(ctx);
    let presets = ctx.ma3_tools.data.pos_presets.clone();
    let pad_w = if avail_w > 290.0 {
        (avail_w * 0.48).clamp(110.0, 220.0)
    } else {
        avail_w.max(100.0)
    };
    let pad_h = (avail_h - 6.0).clamp(84.0, 210.0);
    let mut del_preset: Option<String> = None;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // Interactive 2D Pan/Tilt XY pad
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(pad_w, pad_h), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect(
            rect,
            CornerRadius::same(6),
            MA_VOID,
            Stroke::new(1.0_f32, MA_BORDER_STRONG),
            StrokeKind::Inside,
        );
        // Grid lines
        for i in 1..4 {
            let f = i as f32 / 4.0;
            let col = if i == 2 { Color32::from_rgb(0x2E, 0x3A, 0x4C) } else { Color32::from_rgb(0x1E, 0x26, 0x32) };
            p.line_segment(
                [Pos2::new(rect.left() + f * rect.width(), rect.top()), Pos2::new(rect.left() + f * rect.width(), rect.bottom())],
                Stroke::new(1.0_f32, col),
            );
            p.line_segment(
                [Pos2::new(rect.left(), rect.top() + f * rect.height()), Pos2::new(rect.right(), rect.top() + f * rect.height())],
                Stroke::new(1.0_f32, col),
            );
        }
        p.text(Pos2::new(rect.left() + 5.0, rect.top() + 8.0), Align2::LEFT_CENTER, "PAN / TILT XY", FontId::monospace(8.5), MA_CYAN);

        // Draw existing fixture aim dots
        for f in ctx.fixtures {
            if ids.contains(&f.id) {
                let sp = fixture_stage_pos(f);
                let nx = (sp.aim_x as f32 / STAGE_W).clamp(0.0, 1.0);
                let ny = (sp.aim_y as f32 / STAGE_H).clamp(0.0, 1.0);
                let pt = Pos2::new(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                p.circle_filled(pt, 4.0, Color32::from_rgba_unmultiplied(MA_YELLOW.r(), MA_YELLOW.g(), MA_YELLOW.b(), 140));
            }
        }

        // Crosshair handle
        let cur = Pos2::new(
            rect.left() + ctx.ma3_tools.xy_aim.0.clamp(0.0, 1.0) * rect.width(),
            rect.top() + ctx.ma3_tools.xy_aim.1.clamp(0.0, 1.0) * rect.height(),
        );
        p.circle_stroke(cur, 8.0, Stroke::new(1.8_f32, MA_CYAN));
        p.circle_filled(cur, 3.0, MA_CYAN);

        if (resp.dragged() || resp.clicked()) && !ids.is_empty() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let nx = ((pos.x - rect.left()) / rect.width()).clamp(0.05, 0.95);
                let ny = ((pos.y - rect.top()) / rect.height()).clamp(0.05, 0.98);
                ctx.ma3_tools.xy_aim = (nx, ny);
                *action = Some(WorkspaceAction::ApplyAimBatch {
                    fixture_ids: ids.clone(),
                    aim_x: nx,
                    aim_y: ny,
                    fan: 0.0,
                });
            }
        }

        // Preset buttons on the right
        if avail_w > 290.0 {
            let side_w = (avail_w - pad_w - 8.0).max(96.0);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                ui.set_max_height(avail_h);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    ui.add_sized(
                        [(side_w - 42.0).max(40.0), 19.0],
                        egui::TextEdit::singleline(&mut ctx.ma3_tools.new_pos_name).hint_text("Nombre"),
                    );
                    if ui.add_sized([36.0, 19.0], egui::Button::new(egui::RichText::new("Save").size(8.8))).clicked() {
                        let raw = ctx.ma3_tools.new_pos_name.trim().to_string();
                        let name = if raw.is_empty() {
                            format!("Pos {}", ctx.ma3_tools.data.pos_presets.len() + 1)
                        } else {
                            raw
                        };
                        let (ax, ay) = ctx.ma3_tools.xy_aim;
                        ctx.ma3_tools.data.pos_presets.push(PositionPreset {
                            id: format!("pos-{}", now_ms()),
                            name,
                            aim_x: ax,
                            aim_y: ay,
                            fan: 0.0,
                        });
                        ctx.ma3_tools.new_pos_name.clear();
                        ctx.ma3_tools.dirty = true;
                    }
                });
                ui.add_space(4.0);
                let sh = ui.available_height().max(24.0);
                egui::ScrollArea::vertical()
                    .id_salt(format!("ws_pospre_{widget_id}"))
                    .max_height(sh)
                    .show(ui, |ui| {
                        let pcols = if side_w > 165.0 { 2 } else { 1 };
                        let bw = ((side_w - 4.0) / pcols as f32).max(46.0);
                        egui::Grid::new(format!("ws_pospre_g_{widget_id}"))
                            .spacing([4.0, 4.0])
                            .show(ui, |ui| {
                                for (i, pr) in presets.iter().enumerate() {
                                    let btn = egui::Button::new(egui::RichText::new(&pr.name).size(9.5).color(MA_TEXT))
                                        .fill(MA_KEY)
                                        .stroke(Stroke::new(1.0_f32, MA_BORDER_STRONG))
                                        .min_size(Vec2::new(bw, 24.0));
                                    let resp = ui.add(btn).on_hover_text("Clic: aplicar · Clic der.: borrar");
                                    if resp.clicked() && !ids.is_empty() {
                                        ctx.ma3_tools.xy_aim = (pr.aim_x, pr.aim_y);
                                        *action = Some(WorkspaceAction::ApplyAimBatch {
                                            fixture_ids: ids.clone(),
                                            aim_x: pr.aim_x,
                                            aim_y: pr.aim_y,
                                            fan: pr.fan,
                                        });
                                    } else if resp.secondary_clicked() && presets.len() > 1 {
                                        del_preset = Some(pr.id.clone());
                                    }
                                    if (i + 1) % pcols == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            });
        }
    });

    if let Some(pid) = del_preset {
        ctx.ma3_tools.data.pos_presets.retain(|p| p.id != pid);
        ctx.ma3_tools.dirty = true;
    }
}

/// 5. grandMA3 Smart View (auto-reads GDTF Channel Sets & Wheel Colors of selected fixture)
pub fn render_smart_view_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    _avail_w: f32,
    _avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let target_fix = ctx
        .selected_fixture_id
        .as_deref()
        .and_then(|id| ctx.fixtures.iter().find(|f| f.id == id))
        .or_else(|| ctx.fixtures.first());

    let Some(f) = target_fix else {
        ui.label(egui::RichText::new("Sin focos seleccionados.").size(10.5).color(MA_DIM));
        return;
    };

    ui.horizontal(|ui| {
        tiny_badge(ui, &format!("#{}", f.number), MA_CYAN);
        ui.label(egui::RichText::new(&f.name).size(10.5).strong().color(MA_TEXT));
    });
    ui.add_space(3.0);

    let Some((def, mode)) = resolve_fixture_mode(f, ctx.library) else {
        ui.label(
            egui::RichText::new("Este foco no tiene definición GDTF vinculada.\nUsa Patch / Net para asignarle un perfil.")
                .size(10.0)
                .color(MA_DIM),
        );
        return;
    };

    let scroll_h = ui.available_height().max(24.0);
    egui::ScrollArea::vertical()
        .id_salt(format!("ws_smart_{widget_id}"))
        .max_height(scroll_h)
        .show(ui, |ui| {
            let mut found_any = false;
            for ch in &mode.channels {
                for lc in &ch.logical_channels {
                    for cf in &lc.channel_functions {
                        if cf.channel_sets.is_empty() {
                            continue;
                        }
                        found_any = true;
                        ui.label(
                            egui::RichText::new(format!("{} (Ch {})", cf.name, ch.offset))
                                .size(9.5)
                                .strong()
                                .color(MA_YELLOW),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for cs in &cf.channel_sets {
                                let mid = (((cs.dmx_from as u16) + (cs.dmx_to as u16)) / 2) as u8;
                                let chip_col = cs
                                    .color_hex
                                    .as_deref()
                                    .map(|h| parse_hex_color(h, MA_KEY))
                                    .unwrap_or(MA_KEY);
                                let fg = if cs.color_hex.is_some() {
                                    text_contrast(chip_col)
                                } else {
                                    MA_TEXT
                                };
                                let cur_val = ctx
                                    .blended_values
                                    .get(&f.id)
                                    .and_then(|v| v.raw.as_ref())
                                    .and_then(|m| m.get(&ch.offset))
                                    .copied();
                                let is_active = cur_val
                                    .map(|cv| cv >= cs.dmx_from && cv <= cs.dmx_to)
                                    .unwrap_or(false);
                                let lbl: String = cs.name.chars().take(14).collect();
                                let btn = egui::Button::new(egui::RichText::new(lbl).size(9.0).color(fg))
                                    .fill(chip_col)
                                    .stroke(Stroke::new(
                                        if is_active { 1.6_f32 } else { 1.0_f32 },
                                        if is_active { MA_YELLOW } else { MA_BORDER_STRONG },
                                    ));
                                if ui
                                    .add(btn)
                                    .on_hover_text(format!("{} · DMX {}-{} (→ {})", cs.name, cs.dmx_from, cs.dmx_to, mid))
                                    .clicked()
                                {
                                    *action = Some(WorkspaceAction::PatchFixtureValues {
                                        fixture_ids: target_fixture_ids(ctx),
                                        dim: None,
                                        rgb: None,
                                        shutter: None,
                                        raw_updates: vec![(ch.offset, mid)],
                                    });
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
            }

            if !found_any && !def.wheels.is_empty() {
                for w in &def.wheels {
                    ui.label(egui::RichText::new(&w.name).size(9.5).strong().color(MA_CYAN));
                    ui.horizontal_wrapped(|ui| {
                        for sl in &w.slots {
                            let c = sl
                                .color_hex
                                .as_deref()
                                .map(|h| parse_hex_color(h, MA_KEY))
                                .unwrap_or(MA_KEY);
                            tiny_badge(ui, &sl.name, c);
                        }
                    });
                }
            } else if !found_any {
                ui.label(
                    egui::RichText::new("Sin Channel Sets discretos (gobos/ruedas) en este perfil GDTF.")
                        .size(10.0)
                        .color(MA_DIM),
                );
            }
        });
}

/// 6. grandMA3 MAtricks Module
pub fn render_matricks_module(
    ui: &mut egui::Ui,
    _widget_id: &str,
    _avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let mut cfg = ctx.ma3_tools.matricks;
    let ids = target_fixture_ids(ctx);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Grp").size(9.5).color(MA_MUTED));
            ui.add(egui::DragValue::new(&mut cfg.groups).range(0..=16).speed(0.1));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Blk").size(9.5).color(MA_MUTED));
            ui.add(egui::DragValue::new(&mut cfg.blocks).range(1..=16).speed(0.1));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Wng").size(9.5).color(MA_MUTED));
            ui.add(egui::DragValue::new(&mut cfg.wings).range(1..=8).speed(0.1));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Fase").size(9.5).color(MA_MUTED));
            ui.add(egui::DragValue::new(&mut cfg.phase_deg).range(0.0..=360.0).suffix("°").speed(2.0));
        });
        ui.checkbox(&mut cfg.invert, egui::RichText::new("Inv").size(9.5));
        if ui.small_button("Reset").clicked() {
            cfg = MatricksConfig::default();
        }
    });
    ctx.ma3_tools.matricks = cfg;

    // Live distribution preview strip
    let phases = compute_matricks_phases(ids.len().max(1), cfg);
    ui.add_space(4.0);
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(100.0), 18.0), Sense::hover());
    let bp = ui.painter();
    bp.rect_filled(bar_rect, CornerRadius::same(3), MA_VOID);
    if !phases.is_empty() {
        let sw = bar_rect.width() / phases.len() as f32;
        for (i, &ph) in phases.iter().enumerate() {
            let h = (bar_rect.height() - 4.0) * (0.2 + 0.8 * ph);
            let r = Rect::from_min_max(
                Pos2::new(bar_rect.left() + i as f32 * sw + 1.5, bar_rect.bottom() - 2.0 - h),
                Pos2::new(bar_rect.left() + (i + 1) as f32 * sw - 1.5, bar_rect.bottom() - 2.0),
            );
            bp.rect_filled(r, CornerRadius::same(2), MA_CYAN);
        }
    }

    ui.add_space(5.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        if ui.add(egui::Button::new(egui::RichText::new("Abanico Dim").size(9.5).strong()).fill(MA_KEY)).clicked() && !ids.is_empty() {
            let map: Vec<(String, u8)> = ids
                .iter()
                .zip(phases.iter())
                .map(|(id, &ph)| (id.clone(), (ph * 255.0).round().clamp(25.0, 255.0) as u8))
                .collect();
            *action = Some(WorkspaceAction::SetFixtureDimMap(map));
        }
        if ui.add(egui::Button::new(egui::RichText::new("Abanico Color").size(9.5).strong()).fill(MA_KEY)).clicked() && !ids.is_empty() {
            let span = cfg.phase_deg.max(30.0);
            let map: Vec<(String, u8, u8, u8, u8)> = ids
                .iter()
                .zip(phases.iter())
                .map(|(id, &ph)| {
                    let (r, g, b) = hsv_rgb(ph * span, 0.92, 1.0);
                    (id.clone(), r, g, b, 0)
                })
                .collect();
            *action = Some(WorkspaceAction::SetFixtureColorMap(map));
        }
        if ui.add(egui::Button::new(egui::RichText::new("Abanico Pos").size(9.5).strong()).fill(MA_KEY)).clicked() && !ids.is_empty() {
            let fan = (cfg.phase_deg / 360.0) * if cfg.invert { -0.5 } else { 0.5 };
            *action = Some(WorkspaceAction::ApplyAimBatch {
                fixture_ids: ids,
                aim_x: ctx.ma3_tools.xy_aim.0,
                aim_y: ctx.ma3_tools.xy_aim.1,
                fan,
            });
        }
        if ui
            .add(egui::Button::new(egui::RichText::new("Aplicar a FX").size(9.5).strong().color(Color32::BLACK)).fill(MA_CYAN))
            .clicked()
        {
            if let Some(inst) = ctx.fx_instances.iter().find(|i| i.enabled) {
                let mut upd = inst.clone();
                upd.phase_spread = cfg.phase_deg as f64;
                upd.phase = Some(cfg.phase_deg as f64);
                upd.fan = Some((cfg.phase_deg as f64 / 360.0) * if cfg.invert { -100.0 } else { 100.0 });
                *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
            }
        }
    });
}

/// 7. grandMA3 Attribute Encoder Bar
pub fn render_encoders_module(
    ui: &mut egui::Ui,
    _widget_id: &str,
    _avail_w: f32,
    _avail_h: f32,
    ctx: &WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let ids = target_fixture_ids(ctx);
    let sample = ids
        .first()
        .and_then(|id| ctx.blended_values.get(id))
        .cloned()
        .unwrap_or_default();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let lbl = if ids.len() == 1 {
            ctx.fixtures
                .iter()
                .find(|f| f.id == ids[0])
                .map(|f| format!("#{} {}", f.number, f.short_name))
                .unwrap_or_else(|| "1 foco".to_string())
        } else {
            format!("{} focos", ids.len())
        };
        tiny_badge(ui, &lbl, MA_CYAN);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("CLR").on_hover_text("Limpiar selección").clicked() {
                *action = Some(WorkspaceAction::SelectFixtures(Vec::new()));
            }
            if ui.small_button("HL").on_hover_text("Highlight 100% blanco").clicked() && !ids.is_empty() {
                *action = Some(WorkspaceAction::PatchFixtureValues {
                    fixture_ids: ids.clone(),
                    dim: Some(255),
                    rgb: Some((255, 246, 234, 0)),
                    shutter: Some(0),
                    raw_updates: Vec::new(),
                });
            }
            if ui.small_button("0%").clicked() && !ids.is_empty() {
                *action = Some(WorkspaceAction::PatchFixtureValues {
                    fixture_ids: ids.clone(),
                    dim: Some(0),
                    rgb: None,
                    shutter: None,
                    raw_updates: Vec::new(),
                });
            }
            if ui.small_button("50%").clicked() && !ids.is_empty() {
                *action = Some(WorkspaceAction::PatchFixtureValues {
                    fixture_ids: ids.clone(),
                    dim: Some(128),
                    rgb: None,
                    shutter: None,
                    raw_updates: Vec::new(),
                });
            }
            if ui.small_button("100%").clicked() && !ids.is_empty() {
                *action = Some(WorkspaceAction::PatchFixtureValues {
                    fixture_ids: ids.clone(),
                    dim: Some(255),
                    rgb: None,
                    shutter: None,
                    raw_updates: Vec::new(),
                });
            }
        });
    });

    ui.add_space(4.0);
    let mut dim = sample.dim as f32;
    let mut r = sample.r as f32;
    let mut g = sample.g as f32;
    let mut b = sample.b as f32;
    let mut uv = sample.uv as f32;
    let mut sh = sample.shutter as f32;
    let mut changed_dim = false;
    let mut changed_rgb = false;
    let mut changed_sh = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        let d_txt = format!("{}%", (dim / 255.0 * 100.0).round() as u8);
        if rotary_knob(ui, &mut dim, 0.0..=255.0, 42.0, MA_YELLOW, "Dim", &d_txt, 255.0).changed() {
            changed_dim = true;
        }
        let r_txt = format!("{r:.0}");
        if rotary_knob(ui, &mut r, 0.0..=255.0, 42.0, MA_RED, "R", &r_txt, 255.0).changed() {
            changed_rgb = true;
        }
        let g_txt = format!("{g:.0}");
        if rotary_knob(ui, &mut g, 0.0..=255.0, 42.0, MA_GREEN, "G", &g_txt, 255.0).changed() {
            changed_rgb = true;
        }
        let b_txt = format!("{b:.0}");
        if rotary_knob(ui, &mut b, 0.0..=255.0, 42.0, MA_CYAN, "B", &b_txt, 255.0).changed() {
            changed_rgb = true;
        }
        let u_txt = format!("{uv:.0}");
        if rotary_knob(ui, &mut uv, 0.0..=255.0, 42.0, MA_PURPLE, "UV", &u_txt, 0.0).changed() {
            changed_rgb = true;
        }
        let s_txt = format!("{sh:.0}");
        if rotary_knob(ui, &mut sh, 0.0..=255.0, 42.0, MA_AMBER, "Shut", &s_txt, 0.0).changed() {
            changed_sh = true;
        }
    });

    if !ids.is_empty() && (changed_dim || changed_rgb || changed_sh) {
        *action = Some(WorkspaceAction::PatchFixtureValues {
            fixture_ids: ids,
            dim: if changed_dim { Some(dim.round() as u8) } else { None },
            rgb: if changed_rgb {
                Some((r.round() as u8, g.round() as u8, b.round() as u8, uv.round() as u8))
            } else {
                None
            },
            shutter: if changed_sh { Some(sh.round() as u8) } else { None },
            raw_updates: Vec::new(),
        });
    }
}

/// 8. grandMA3 Macros Pool
pub fn render_macros_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let macros = ctx.ma3_tools.data.macros.clone();
    let mut del_id: Option<String> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let tw = (avail_w - 82.0).max(80.0);
        ui.add_sized(
            [tw, 20.0],
            egui::TextEdit::singleline(&mut ctx.ma3_tools.new_macro_name)
                .hint_text("Nombre (guarda escena actual)..."),
        );
        if ui
            .add_sized(
                [74.0, 20.0],
                egui::Button::new(egui::RichText::new("+ Snapshot").size(9.0).strong().color(Color32::BLACK))
                    .fill(MA_PINK),
            )
            .clicked()
        {
            let raw = ctx.ma3_tools.new_macro_name.trim().to_string();
            let name = if raw.is_empty() {
                format!("Macro {}", ctx.ma3_tools.data.macros.len() + 1)
            } else {
                raw
            };
            let mut steps = vec![
                MacroStep::Blackout(ctx.blackout),
                MacroStep::Master(ctx.master_dimmer),
                MacroStep::Bpm(ctx.global_bpm),
                MacroStep::FadeMs(ctx.fade_ms),
            ];
            if let Some(sc_id) = ctx.active_scene_id {
                steps.push(MacroStep::TriggerScene(sc_id.to_string()));
            }
            ctx.ma3_tools.data.macros.push(Ma3Macro {
                id: format!("mac-{}", now_ms()),
                name,
                color_hex: "#EC4899".to_string(),
                steps,
            });
            ctx.ma3_tools.new_macro_name.clear();
            ctx.ma3_tools.dirty = true;
        }
    });
    ui.add_space(4.0);

    let scroll_h = ui.available_height().max(24.0);
    let gap = 5.0_f32;
    let cols = ((avail_w + gap) / 96.0).floor().clamp(2.0, 6.0) as usize;
    let bw = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(62.0);

    egui::ScrollArea::vertical()
        .id_salt(format!("ws_macros_{widget_id}"))
        .max_height(scroll_h)
        .show(ui, |ui| {
            egui::Grid::new(format!("ws_macros_grid_{widget_id}"))
                .spacing([gap, gap])
                .show(ui, |ui| {
                    for (i, m) in macros.iter().enumerate() {
                        let col = parse_hex_color(&m.color_hex, MA_CYAN);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(bw, 40.0), Sense::click());
                        let p = ui.painter();
                        p.rect(
                            r,
                            CornerRadius::same(5),
                            if resp.hovered() {
                                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 88)
                            } else {
                                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 40)
                            },
                            Stroke::new(1.2_f32, col),
                            StrokeKind::Inside,
                        );
                        p.text(
                            Pos2::new(r.left() + 5.0, r.top() + 8.0),
                            Align2::LEFT_CENTER,
                            format!("M{}", i + 1),
                            FontId::monospace(8.5),
                            col,
                        );
                        p.text(
                            Pos2::new(r.right() - 5.0, r.top() + 8.0),
                            Align2::RIGHT_CENTER,
                            format!("{}p", m.steps.len()),
                            FontId::monospace(8.0),
                            MA_MUTED,
                        );
                        let short: String = m.name.chars().take(14).collect();
                        p.text(
                            Pos2::new(r.center().x, r.center().y + 5.0),
                            Align2::CENTER_CENTER,
                            short,
                            FontId::proportional(9.8),
                            Color32::WHITE,
                        );
                        let mac_mact = MidiAction::MacroIndex { index: i };
                        paint_midi_learn_overlay(p, r, &ctx.midi_learn, &mac_mact);
                        let resp = resp.on_hover_text(if ctx.midi_learn.active {
                            format!("{}\nClic para asignar MIDI", m.name)
                        } else {
                            format!("{}\nClic: ejecutar · Clic der.: borrar", m.name)
                        });
                        if resp.clicked() {
                            if ctx.midi_learn.active {
                                *action = Some(WorkspaceAction::ArmMidiLearn {
                                    action: mac_mact,
                                    label: format!("Macro: {}", m.name),
                                });
                            } else {
                                *action = Some(WorkspaceAction::RunMacro(m.id.clone()));
                            }
                        } else if resp.secondary_clicked() && !ctx.midi_learn.active {
                            del_id = Some(m.id.clone());
                        }
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

    if let Some(did) = del_id {
        ctx.ma3_tools.data.macros.retain(|m| m.id != did);
        ctx.ma3_tools.dirty = true;
    }
}

/// 9. grandMA3 Speed & Rate Masters
pub fn render_speed_masters_module(
    ui: &mut egui::Ui,
    _widget_id: &str,
    _avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let fader_h = (avail_h - 68.0).clamp(48.0, 145.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Global BPM Master
        ui.vertical(|ui| {
            let mut bpm = ctx.global_bpm as f32;
            let txt = format!("{bpm:.0}");
            if ma3_vslider(ui, &mut bpm, 40.0..=240.0, fader_h, 46.0, MA_CYAN, "BPM", &txt, 120.0).changed() {
                *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm(bpm.round() as f64)));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if ui.small_button("÷2").clicked() {
                    *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm((ctx.global_bpm * 0.5).clamp(40.0, 240.0))));
                }
                if ui.small_button("×2").clicked() {
                    *action = Some(WorkspaceAction::Fx(FxAction::SetGlobalBpm((ctx.global_bpm * 2.0).clamp(40.0, 240.0))));
                }
            });
            if ui.add_sized([46.0, 18.0], egui::Button::new(egui::RichText::new("TAP").size(8.5).strong().color(Color32::BLACK)).fill(MA_CYAN)).clicked() {
                *action = Some(WorkspaceAction::Fx(FxAction::TapBpm));
            }
        });

        // Rack Rate Masters: Move / Color / Beam
        for (rack, label, col) in [
            ("move", "Move", MA_CYAN),
            ("color", "Color", MA_PINK),
            ("beam", "Beam", MA_GREEN),
        ] {
            let rate = match rack {
                "move" => ctx.ma3_tools.rate_move,
                "color" => ctx.ma3_tools.rate_color,
                _ => ctx.ma3_tools.rate_beam,
            };
            let mut val = rate * 100.0;
            let mut next_rate: Option<f32> = None;

            ui.vertical(|ui| {
                let txt = format!("{val:.0}%");
                if ma3_vslider(ui, &mut val, 0.0..=200.0, fader_h, 46.0, col, label, &txt, 100.0).changed() {
                    next_rate = Some((val / 100.0).clamp(0.0, 2.5));
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if ui.small_button("1×").clicked() {
                        next_rate = Some(1.0);
                    }
                    if ui.small_button("0").clicked() {
                        next_rate = Some(0.0);
                    }
                });
            });

            if let Some(nr) = next_rate {
                *action = Some(WorkspaceAction::SetRackRate {
                    rack: rack.to_string(),
                    rate: nr,
                });
            }
        }

        // Fade Rate Master
        ui.vertical(|ui| {
            let mut fade_s = ctx.fade_ms as f32 / 1000.0;
            let txt = format!("{fade_s:.1}s");
            if ma3_vslider(ui, &mut fade_s, 0.0..=8.0, fader_h, 46.0, MA_YELLOW, "Fade", &txt, 1.5).changed() {
                *action = Some(WorkspaceAction::SetFadeMs((fade_s * 1000.0).round() as u32));
            }
            if ui.small_button("Snap").clicked() {
                *action = Some(WorkspaceAction::SetFadeMs(0));
            }
        });
    });
}

/// 10. grandMA3 Clock / Stopwatch / Countdown Timer
pub fn render_clock_module(
    ui: &mut egui::Ui,
    _widget_id: &str,
    _avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
) {
    let wall = format_wall_clock(now_ms(), ctx.ma3_tools.data.clock_utc_offset_hours);

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(wall)
                .size(28.0)
                .strong()
                .monospace()
                .color(MA_CYAN),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("+").on_hover_text("UTC +1h").clicked() {
                ctx.ma3_tools.data.clock_utc_offset_hours = (ctx.ma3_tools.data.clock_utc_offset_hours + 1).clamp(-12, 14);
                ctx.ma3_tools.dirty = true;
            }
            ui.label(
                egui::RichText::new(format!("UTC{:+}", ctx.ma3_tools.data.clock_utc_offset_hours))
                    .size(9.0)
                    .monospace()
                    .color(MA_MUTED),
            );
            if ui.small_button("−").on_hover_text("UTC -1h").clicked() {
                ctx.ma3_tools.data.clock_utc_offset_hours = (ctx.ma3_tools.data.clock_utc_offset_hours - 1).clamp(-12, 14);
                ctx.ma3_tools.dirty = true;
            }
        });
    });

    ui.separator();

    // Stopwatch
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("SHOW").size(9.0).strong().color(MA_MUTED));
        ui.label(
            egui::RichText::new(format_mmss_d(ctx.ma3_tools.stopwatch_ms))
                .size(16.0)
                .strong()
                .monospace()
                .color(if ctx.ma3_tools.stopwatch_running { MA_GREEN } else { MA_TEXT }),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("RST").clicked() {
                ctx.ma3_tools.stopwatch_running = false;
                ctx.ma3_tools.stopwatch_ms = 0;
            }
            let lbl = if ctx.ma3_tools.stopwatch_running { "PAUSE" } else { "START" };
            if ui.small_button(lbl).clicked() {
                ctx.ma3_tools.stopwatch_running = !ctx.ma3_tools.stopwatch_running;
            }
        });
    });

    ui.add_space(3.0);

    // Countdown
    let rem = ctx.ma3_tools.countdown_rem_ms;
    let cd_col = if rem == 0 {
        MA_RED
    } else if rem < 15_000 {
        MA_YELLOW
    } else {
        MA_TEXT
    };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("TIMER").size(9.0).strong().color(MA_MUTED));
        ui.label(
            egui::RichText::new(format_mmss(rem))
                .size(16.0)
                .strong()
                .monospace()
                .color(cd_col),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("RST").clicked() {
                ctx.ma3_tools.countdown_running = false;
                ctx.ma3_tools.countdown_rem_ms = ctx.ma3_tools.countdown_set_secs * 1000;
            }
            let lbl = if ctx.ma3_tools.countdown_running { "PAUSE" } else { "GO" };
            if ui.small_button(lbl).clicked() {
                if ctx.ma3_tools.countdown_rem_ms == 0 {
                    ctx.ma3_tools.countdown_rem_ms = ctx.ma3_tools.countdown_set_secs * 1000;
                }
                ctx.ma3_tools.countdown_running = !ctx.ma3_tools.countdown_running;
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
        for (lbl, secs) in [("30s", 30u64), ("1m", 60), ("3m", 180), ("5m", 300), ("10m", 600)] {
            if ui.small_button(lbl).clicked() {
                ctx.ma3_tools.countdown_running = false;
                ctx.ma3_tools.countdown_set_secs = secs;
                ctx.ma3_tools.countdown_rem_ms = secs * 1000;
            }
        }
    });
}

/// 11. grandMA3 Command Line + History
pub fn render_cmdline_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let mut submit = false;

    // Input row
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(egui::RichText::new("MA3 >").size(10.0).strong().monospace().color(MA_YELLOW));
        let tw = (avail_w - 110.0).max(80.0);
        let te = ui.add_sized(
            [tw, 22.0],
            egui::TextEdit::singleline(&mut ctx.ma3_tools.cmdline_input)
                .font(FontId::monospace(10.5))
                .hint_text("1 THRU 4 AT 80 · ALL CYAN · GO · BPM 128"),
        );
        if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            submit = true;
            te.request_focus();
        }
        if ui
            .add_sized(
                [54.0, 22.0],
                egui::Button::new(egui::RichText::new("PLEASE").size(8.8).strong().color(Color32::BLACK))
                    .fill(MA_YELLOW),
            )
            .clicked()
        {
            submit = true;
        }
    });

    // Quick softkeys
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
        for tok in ["ALL", "THRU", "AT", "FULL", "CYAN", "RED", "GO", "BACK", "OFF FX", "BO", "CLEAR", "HELP"] {
            if ui.small_button(tok).clicked() {
                if matches!(tok, "GO" | "BACK" | "OFF FX" | "BO" | "CLEAR" | "HELP") {
                    *action = Some(WorkspaceAction::ExecuteCli(tok.to_string()));
                } else {
                    if !ctx.ma3_tools.cmdline_input.is_empty() && !ctx.ma3_tools.cmdline_input.ends_with(' ') {
                        ctx.ma3_tools.cmdline_input.push(' ');
                    }
                    ctx.ma3_tools.cmdline_input.push_str(tok);
                    ctx.ma3_tools.cmdline_input.push(' ');
                }
            }
        }
    });

    if submit {
        let cmd = ctx.ma3_tools.cmdline_input.trim().to_string();
        if !cmd.is_empty() {
            *action = Some(WorkspaceAction::ExecuteCli(cmd));
            ctx.ma3_tools.cmdline_input.clear();
        }
    }

    ui.add_space(3.0);
    let log_h = ui.available_height().max(24.0);
    egui::Frame::new()
        .fill(MA_VOID)
        .stroke(Stroke::new(1.0_f32, MA_BORDER))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(format!("ws_cli_log_{widget_id}"))
                .max_height((log_h - 10.0).max(20.0))
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for (line, ok) in &ctx.ma3_tools.cmdline_log {
                        ui.label(
                            egui::RichText::new(line)
                                .size(9.5)
                                .monospace()
                                .color(if *ok { MA_TEXT } else { MA_RED }),
                        );
                    }
                });
        });
}

/// 12. grandMA3 Phaser / Wave Editor (interactive curve & steps editor)
pub fn render_phaser_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    let selected_id = ctx
        .ma3_tools
        .phaser_selected_fx_id
        .clone()
        .filter(|id| ctx.fx_instances.iter().any(|i| &i.id == id))
        .or_else(|| ctx.fx_instances.first().map(|i| i.id.clone()));

    let active_inst = selected_id
        .as_deref()
        .and_then(|id| ctx.fx_instances.iter().find(|i| i.id == id))
        .cloned();

    // Top row: layer picker + waveform selector
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
        if ctx.fx_instances.is_empty() {
            tiny_badge(ui, "MODO DEMO", MA_DIM);
        } else {
            let cur_name = active_inst.as_ref().map(|i| i.name.as_str()).unwrap_or("FX");
            egui::ComboBox::from_id_salt(format!("ws_phaser_fx_sel_{widget_id}"))
                .width(120.0)
                .selected_text(cur_name)
                .show_ui(ui, |ui| {
                    for inst in ctx.fx_instances {
                        if ui.selectable_label(selected_id.as_deref() == Some(inst.id.as_str()), &inst.name).clicked() {
                            ctx.ma3_tools.phaser_selected_fx_id = Some(inst.id.clone());
                            if let Some(ref st) = inst.steps {
                                if !st.is_empty() {
                                    ctx.ma3_tools.phaser_steps = st.iter().map(|&v| v as f32).collect();
                                }
                            }
                            ctx.ma3_tools.phaser_phase = inst.phase.unwrap_or(inst.phase_spread) as f32;
                        }
                    }
                });
        }

        let cur_wf = active_inst.as_ref().map(|i| i.waveform.as_str()).unwrap_or("sine");
        for wf in ["sine", "triangle", "square", "saw", "pulse"] {
            let sel = cur_wf == wf;
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(wf)
                            .size(8.8)
                            .color(if sel { Color32::BLACK } else { MA_TEXT }),
                    )
                    .fill(if sel { MA_CYAN } else { MA_KEY }),
                )
                .clicked()
            {
                if let Some(mut upd) = active_inst.clone() {
                    upd.waveform = wf.to_string();
                    *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
                }
            }
        }
    });

    ui.add_space(4.0);

    // Interactive step curve editor canvas
    let curve_h = (avail_h - 92.0).clamp(48.0, 125.0);
    let curve_w = (avail_w - 4.0).max(120.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(curve_w, curve_h), Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(5), MA_VOID, Stroke::new(1.0_f32, MA_BORDER_STRONG), StrokeKind::Inside);

    if ctx.ma3_tools.phaser_steps.len() < 4 {
        ctx.ma3_tools.phaser_steps = vec![0.1, 0.55, 1.0, 0.8, 0.35, 0.1, 0.6, 0.9];
    }
    let n = ctx.ma3_tools.phaser_steps.len();
    let mut step_changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let idx = (((pos.x - rect.left()) / rect.width()) * n as f32).floor().clamp(0.0, (n - 1) as f32) as usize;
            let val = ((rect.bottom() - pos.y) / rect.height()).clamp(0.0, 1.0);
            ctx.ma3_tools.phaser_steps[idx] = val;
            step_changed = true;
        }
    }

    let sw = rect.width() / n as f32;
    let mut pts = Vec::with_capacity(n);
    for (i, &val) in ctx.ma3_tools.phaser_steps.iter().enumerate() {
        let bx0 = rect.left() + i as f32 * sw + 2.0;
        let bx1 = rect.left() + (i + 1) as f32 * sw - 2.0;
        let by = rect.bottom() - val * (rect.height() - 6.0) - 3.0;
        p.rect_filled(
            Rect::from_min_max(Pos2::new(bx0, by), Pos2::new(bx1, rect.bottom() - 2.0)),
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 65),
        );
        pts.push(Pos2::new((bx0 + bx1) * 0.5, by));
    }
    p.add(Shape::line(pts.clone(), Stroke::new(2.0_f32, MA_GREEN)));
    for pt in pts {
        p.circle_filled(pt, 3.2, MA_YELLOW);
    }

    if step_changed {
        if let Some(mut upd) = active_inst.clone() {
            upd.steps = Some(ctx.ma3_tools.phaser_steps.iter().map(|&v| v as f64).collect());
            *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
        }
    }

    ui.add_space(4.0);

    // Bottom encoders: Phase / Size / Speed / Fade
    let mut phase = active_inst
        .as_ref()
        .map(|i| i.phase.unwrap_or(i.phase_spread) as f32)
        .unwrap_or(ctx.ma3_tools.phaser_phase);
    let mut size = active_inst.as_ref().map(|i| i.size as f32).unwrap_or(70.0);
    let mut spd = active_inst
        .as_ref()
        .map(|i| i.speed_pct.unwrap_or(100.0) as f32)
        .unwrap_or(100.0);
    let mut fade = active_inst
        .as_ref()
        .map(|i| i.fade.unwrap_or(50.0) as f32)
        .unwrap_or(50.0);
    let mut dirty_fx = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
        let ph_t = format!("{phase:.0}°");
        if rotary_knob(ui, &mut phase, 0.0..=360.0, 36.0, MA_CYAN, "Phase", &ph_t, 180.0).changed() {
            ctx.ma3_tools.phaser_phase = phase;
            dirty_fx = true;
        }
        let sz_t = format!("{size:.0}%");
        if rotary_knob(ui, &mut size, 0.0..=100.0, 36.0, MA_YELLOW, "Size", &sz_t, 70.0).changed() {
            dirty_fx = true;
        }
        let sp_t = format!("{spd:.0}%");
        if rotary_knob(ui, &mut spd, 10.0..=200.0, 36.0, MA_GREEN, "Speed", &sp_t, 100.0).changed() {
            dirty_fx = true;
        }
        let fd_t = format!("{fade:.0}%");
        if rotary_knob(ui, &mut fade, 0.0..=100.0, 36.0, MA_PINK, "Fade", &fd_t, 50.0).changed() {
            dirty_fx = true;
        }
    });

    if dirty_fx {
        if let Some(mut upd) = active_inst {
            upd.phase = Some(phase as f64);
            upd.phase_spread = phase as f64;
            upd.size = size as f64;
            upd.speed_pct = Some(spd as f64);
            upd.speed = (spd as f64 / 100.0 * 0.6).clamp(0.05, 4.0);
            upd.fade = Some(fade as f64);
            *action = Some(WorkspaceAction::Fx(FxAction::UpdateInstance(upd)));
        }
    }
}

/// 13. grandMA3 Free Layout View (fixtures + draggable quick-control tiles)
pub fn render_layout_view_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
    action: &mut Option<WorkspaceAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let edit = ctx.ma3_tools.layout_edit_mode;
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(if edit { "EDITANDO" } else { "Editar Layout" })
                        .size(9.0)
                        .strong()
                        .color(if edit { Color32::BLACK } else { MA_TEXT }),
                )
                .fill(if edit { MA_YELLOW } else { MA_KEY }),
            )
            .clicked()
        {
            ctx.ma3_tools.layout_edit_mode = !edit;
            ctx.ma3_tools.layout_drag_id = None;
        }
        if edit {
            ui.add_sized([76.0, 18.0], egui::TextEdit::singleline(&mut ctx.ma3_tools.new_layout_label).hint_text("Etiqueta"));
            egui::ComboBox::from_id_salt(format!("ws_layout_add_kind_{widget_id}"))
                .width(68.0)
                .selected_text(&ctx.ma3_tools.new_layout_kind)
                .show_ui(ui, |ui| {
                    for k in ["color", "group", "cue-go", "cue-back", "blackout", "full", "off-fx"] {
                        ui.selectable_value(&mut ctx.ma3_tools.new_layout_kind, k.to_string(), k);
                    }
                });
            if ctx.ma3_tools.new_layout_kind == "group" {
                let groups_snap = ctx.ma3_tools.data.groups.clone();
                if !groups_snap.iter().any(|g| g.id == ctx.ma3_tools.new_layout_target) {
                    if let Some(first) = groups_snap.first() {
                        ctx.ma3_tools.new_layout_target = first.id.clone();
                    }
                }
                let selected_grp_name = groups_snap
                    .iter()
                    .find(|g| g.id == ctx.ma3_tools.new_layout_target)
                    .map(|g| g.name.clone())
                    .unwrap_or_else(|| "Sin grupos".to_string());
                egui::ComboBox::from_id_salt(format!("ws_layout_add_grp_{widget_id}"))
                    .width(86.0)
                    .selected_text(selected_grp_name)
                    .show_ui(ui, |ui| {
                        for g in &groups_snap {
                            ui.selectable_value(
                                &mut ctx.ma3_tools.new_layout_target,
                                g.id.clone(),
                                &g.name,
                            );
                        }
                    });
            }
            if ui.small_button("+ Tile").clicked() {
                let target_group = if ctx.ma3_tools.new_layout_kind == "group" {
                    ctx.ma3_tools
                        .data
                        .groups
                        .iter()
                        .find(|g| g.id == ctx.ma3_tools.new_layout_target)
                        .cloned()
                } else {
                    None
                };
                if ctx.ma3_tools.new_layout_kind == "group" && target_group.is_none() {
                    // Nothing to attach yet until a custom group exists.
                } else {
                    let lbl = if !ctx.ma3_tools.new_layout_label.trim().is_empty() {
                        ctx.ma3_tools.new_layout_label.trim().to_string()
                    } else if let Some(ref g) = target_group {
                        g.name.clone()
                    } else {
                        ctx.ma3_tools.new_layout_kind.to_uppercase()
                    };
                    let tile_color = target_group
                        .as_ref()
                        .map(|g| g.color_hex.clone())
                        .unwrap_or_else(|| ctx.ma3_tools.new_layout_color.clone());
                    ctx.ma3_tools.data.layout_tiles.push(LayoutTile {
                        id: format!("lt-{}", now_ms()),
                        label: lbl,
                        kind: ctx.ma3_tools.new_layout_kind.clone(),
                        target_id: ctx.ma3_tools.new_layout_target.clone(),
                        x: 0.42,
                        y: 0.42,
                        w: 0.14,
                        h: 0.18,
                        color_hex: tile_color,
                    });
                    ctx.ma3_tools.new_layout_label.clear();
                    ctx.ma3_tools.dirty = true;
                }
            }
        } else {
            ui.label(egui::RichText::new("Focos + botones táctiles en un solo lienzo").size(9.0).color(MA_DIM));
        }
    });

    ui.add_space(3.0);
    let canvas_h = (avail_h - 28.0).max(72.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w.max(120.0), canvas_h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(6), MA_VOID, Stroke::new(1.0_f32, MA_BORDER_STRONG), StrokeKind::Inside);

    // Subtle grid
    for i in 1..6 {
        let f = i as f32 / 6.0;
        p.line_segment(
            [Pos2::new(rect.left() + f * rect.width(), rect.top()), Pos2::new(rect.left() + f * rect.width(), rect.bottom())],
            Stroke::new(0.8_f32, Color32::from_rgb(0x18, 0x20, 0x2B)),
        );
    }

    // Upper region: interactive live fixture icons
    let rig_h = canvas_h * 0.65;
    for f in ctx.fixtures {
        let sp = fixture_stage_pos(f);
        let fx = rect.left() + (sp.x as f32 / STAGE_W).clamp(0.06, 0.94) * rect.width();
        let fy = rect.top() + (sp.y as f32 / STAGE_H).clamp(0.14, 0.88) * rig_h;
        let fr = Rect::from_center_size(Pos2::new(fx, fy), Vec2::new(34.0, 26.0));
        let resp = ui.interact(fr, ui.id().with(("ws_layout_fix", widget_id, &f.id)), Sense::click());

        let v = ctx.blended_values.get(&f.id);
        let dim = if ctx.blackout { 0 } else { v.map(|x| x.dim).unwrap_or(0) };
        let col = v
            .map(|x| Color32::from_rgb(x.r.max(30), x.g.max(30), x.b.max(35)))
            .unwrap_or(Color32::from_rgb(42, 48, 58));
        let is_sel = ctx.selected_fixture_ids.contains(&f.id);
        let fp = ui.painter_at(rect);
        fp.rect(
            fr,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), if dim > 5 { 185 } else { 70 }),
            Stroke::new(if is_sel { 1.8_f32 } else { 1.0_f32 }, if is_sel { MA_YELLOW } else { MA_BORDER_STRONG }),
            StrokeKind::Inside,
        );
        fp.text(Pos2::new(fr.center().x, fr.top() + 7.0), Align2::CENTER_CENTER, format!("{}", f.number), FontId::monospace(8.5), Color32::WHITE);
        fp.text(Pos2::new(fr.center().x, fr.bottom() - 7.0), Align2::CENTER_CENTER, format!("{}%", (dim as f32 / 255.0 * 100.0).round() as u8), FontId::monospace(7.5), MA_YELLOW);

        if resp.on_hover_text(&f.name).clicked() {
            *action = Some(WorkspaceAction::SelectFixtures(vec![f.id.clone()]));
        }
    }

    // Draggable/clickable Layout View tiles
    let tiles_snap = ctx.ma3_tools.data.layout_tiles.clone();
    let mut moved: Option<(String, f32, f32)> = None;
    let mut remove_id: Option<String> = None;

    for tile in &tiles_snap {
        let tr = Rect::from_min_size(
            Pos2::new(rect.left() + tile.x * rect.width(), rect.top() + tile.y * rect.height()),
            Vec2::new((tile.w * rect.width()).max(36.0), (tile.h * rect.height()).max(22.0)),
        );
        let sense = if ctx.ma3_tools.layout_edit_mode {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let resp = ui.interact(tr, ui.id().with(("ws_layout_tile", widget_id, &tile.id)), sense);
        let col = parse_hex_color(&tile.color_hex, MA_CYAN);
        let tp = ui.painter_at(rect);
        tp.rect(
            tr,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), if resp.hovered() { 155 } else { 95 }),
            Stroke::new(if ctx.ma3_tools.layout_edit_mode { 1.4_f32 } else { 1.0_f32 }, col),
            StrokeKind::Inside,
        );
        tp.text(tr.center(), Align2::CENTER_CENTER, &tile.label, FontId::proportional(9.5), text_contrast(Color32::from_rgb(col.r(), col.g(), col.b())));

        if ctx.ma3_tools.layout_edit_mode {
            if resp.dragged() {
                let d = resp.drag_delta();
                let nx = (tile.x + d.x / rect.width()).clamp(0.01, (1.0 - tile.w).max(0.05));
                let ny = (tile.y + d.y / rect.height()).clamp(0.01, (1.0 - tile.h).max(0.05));
                moved = Some((tile.id.clone(), nx, ny));
            } else if resp.secondary_clicked() {
                remove_id = Some(tile.id.clone());
            }
        } else if resp.clicked() {
            *action = match tile.kind.as_str() {
                "color" => {
                    let c = parse_hex_color(&tile.target_id, col);
                    Some(WorkspaceAction::ApplySwatchAll { r: c.r(), g: c.g(), b: c.b(), uv: 0 })
                }
                "group" => ctx
                    .ma3_tools
                    .data
                    .groups
                    .iter()
                    .find(|g| g.id == tile.target_id)
                    .map(|g| {
                        WorkspaceAction::SelectFixtures(valid_group_fixture_ids(
                            &g.fixture_ids,
                            ctx.fixtures,
                        ))
                    }),
                "scene" => Some(WorkspaceAction::Scene(SceneViewAction::TriggerScene(tile.target_id.clone()))),
                "macro" => Some(WorkspaceAction::RunMacro(tile.target_id.clone())),
                "cue-go" => Some(WorkspaceAction::CueActiveTransport("go".to_string())),
                "cue-back" => Some(WorkspaceAction::CueActiveTransport("back".to_string())),
                "blackout" => Some(WorkspaceAction::ToggleBlackout),
                "full" => Some(WorkspaceAction::FullOnAll),
                "off-fx" => Some(WorkspaceAction::StopAllFx),
                _ => None,
            };
        }
    }

    if let Some((tid, nx, ny)) = moved {
        if let Some(t) = ctx.ma3_tools.data.layout_tiles.iter_mut().find(|t| t.id == tid) {
            t.x = nx;
            t.y = ny;
            ctx.ma3_tools.dirty = true;
        }
    }
    if let Some(rid) = remove_id {
        ctx.ma3_tools.data.layout_tiles.retain(|t| t.id != rid);
        ctx.ma3_tools.dirty = true;
    }
}

/// 14. grandMA3 Timecode / Agenda Player
pub fn render_timecode_module(
    ui: &mut egui::Ui,
    widget_id: &str,
    avail_w: f32,
    _avail_h: f32,
    ctx: &mut WorkspaceCtx<'_>,
) {
    // Transport row
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let playing = ctx.ma3_tools.tc_playing;
        ui.label(
            egui::RichText::new(format_mmss_d(ctx.ma3_tools.tc_pos_ms))
                .size(16.0)
                .strong()
                .monospace()
                .color(if playing { MA_GREEN } else { MA_CYAN }),
        );
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(if playing { "PAUSE" } else { "PLAY" })
                        .size(9.0)
                        .strong()
                        .color(Color32::BLACK),
                )
                .fill(if playing { MA_YELLOW } else { MA_GREEN }),
            )
            .clicked()
        {
            ctx.ma3_tools.tc_playing = !playing;
            if ctx.ma3_tools.tc_playing {
                ctx.ma3_tools.reset_timecode_fired();
            }
        }
        if ui.small_button("STOP").clicked() {
            ctx.ma3_tools.tc_playing = false;
            ctx.ma3_tools.tc_pos_ms = 0;
            ctx.ma3_tools.reset_timecode_fired();
        }
    });

    // Quick add event at current timecode position
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let tw = (avail_w - 135.0).max(60.0);
        ui.add_sized([tw, 19.0], egui::TextEdit::singleline(&mut ctx.ma3_tools.new_tc_label).hint_text("Evento aquí"));
        egui::ComboBox::from_id_salt(format!("ws_tc_add_kind_{widget_id}"))
            .width(68.0)
            .selected_text(&ctx.ma3_tools.new_tc_kind)
            .show_ui(ui, |ui| {
                for k in ["cue-go", "cue-back", "cue-off", "blackout", "off-fx", "macro", "scene", "group"] {
                    ui.selectable_value(&mut ctx.ma3_tools.new_tc_kind, k.to_string(), k);
                }
            });
        if ctx.ma3_tools.new_tc_kind == "group" {
            let groups_snap = ctx.ma3_tools.data.groups.clone();
            if !groups_snap.iter().any(|g| g.id == ctx.ma3_tools.new_tc_target) {
                if let Some(first) = groups_snap.first() {
                    ctx.ma3_tools.new_tc_target = first.id.clone();
                }
            }
            let sel_name = groups_snap
                .iter()
                .find(|g| g.id == ctx.ma3_tools.new_tc_target)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "Grupo".to_string());
            egui::ComboBox::from_id_salt(format!("ws_tc_add_grp_{widget_id}"))
                .width(74.0)
                .selected_text(sel_name)
                .show_ui(ui, |ui| {
                    for g in &groups_snap {
                        ui.selectable_value(
                            &mut ctx.ma3_tools.new_tc_target,
                            g.id.clone(),
                            &g.name,
                        );
                    }
                });
        }
        if ui.small_button("+ Cue").clicked() {
            let target = match ctx.ma3_tools.new_tc_kind.as_str() {
                "scene" => ctx.active_scene_id.unwrap_or("").to_string(),
                "macro" => ctx.ma3_tools.data.macros.first().map(|m| m.id.clone()).unwrap_or_default(),
                "group" => ctx.ma3_tools.new_tc_target.clone(),
                _ => String::new(),
            };
            if ctx.ma3_tools.new_tc_kind == "group"
                && !ctx.ma3_tools.data.groups.iter().any(|g| g.id == target)
            {
                // Skip creating an orphaned group event when no group is selected.
            } else {
                let lbl = if !ctx.ma3_tools.new_tc_label.trim().is_empty() {
                    ctx.ma3_tools.new_tc_label.trim().to_string()
                } else if ctx.ma3_tools.new_tc_kind == "group" {
                    ctx.ma3_tools
                        .data
                        .groups
                        .iter()
                        .find(|g| g.id == target)
                        .map(|g| format!("Grupo: {}", g.name))
                        .unwrap_or_else(|| "GROUP".to_string())
                } else {
                    ctx.ma3_tools.new_tc_kind.to_uppercase()
                };
                ctx.ma3_tools.data.timecode_events.push(TimecodeEvent {
                    id: format!("tc-{}", now_ms()),
                    time_ms: ctx.ma3_tools.tc_pos_ms,
                    label: lbl,
                    action_kind: ctx.ma3_tools.new_tc_kind.clone(),
                    target_id: target,
                    fired: false,
                });
                ctx.ma3_tools.data.timecode_events.sort_by_key(|e| e.time_ms);
                ctx.ma3_tools.new_tc_label.clear();
                ctx.ma3_tools.dirty = true;
            }
        }
    });

    ui.add_space(3.0);
    let mut del_id: Option<String> = None;
    let mut jump_ms: Option<u64> = None;
    let events_snap = ctx.ma3_tools.data.timecode_events.clone();
    let scroll_h = ui.available_height().max(24.0);

    egui::ScrollArea::vertical()
        .id_salt(format!("ws_tc_list_{widget_id}"))
        .max_height(scroll_h)
        .show(ui, |ui| {
            for ev in &events_snap {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let t_col = if ev.fired { MA_GREEN } else { MA_YELLOW };
                    if ui.selectable_label(false, egui::RichText::new(format_mmss_d(ev.time_ms)).size(9.5).monospace().color(t_col)).clicked() {
                        jump_ms = Some(ev.time_ms);
                    }
                    tiny_badge(ui, &ev.action_kind.to_uppercase(), infer_tc_col(&ev.action_kind));
                    ui.label(egui::RichText::new(&ev.label).size(9.5).color(if ev.fired { MA_DIM } else { MA_TEXT }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(egui::RichText::new("X").color(MA_RED)).clicked() {
                            del_id = Some(ev.id.clone());
                        }
                    });
                });
            }
        });

    if let Some(j) = jump_ms {
        ctx.ma3_tools.tc_pos_ms = j;
        ctx.ma3_tools.reset_timecode_fired();
    }
    if let Some(did) = del_id {
        ctx.ma3_tools.data.timecode_events.retain(|e| e.id != did);
        ctx.ma3_tools.dirty = true;
    }
}

fn infer_tc_col(kind: &str) -> Color32 {
    match kind {
        "cue-go" => MA_GREEN,
        "blackout" | "cue-off" => MA_RED,
        "macro" => MA_PINK,
        "scene" => MA_YELLOW,
        "group" => MA_CYAN,
        "off-fx" => MA_PURPLE,
        _ => MA_CYAN,
    }
}
