use crate::types::{FixtureConfig, FixtureValues, GdtfFixtureDefinition};
use crate::ui::ma3_tools::FixtureGroup;
use crate::ui::theme::{
    panel_frame, parse_hex_color, MA_AMBER, MA_BORDER, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY, MA_MUTED,
    MA_PURPLE, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{color_wheel_picker, ma3_vslider, rotary_knob, tiny_badge};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use std::collections::HashMap;

#[derive(Default, Clone)]
pub struct ManualChannelPatch {
    pub dim: Option<u8>,
    pub r: Option<u8>,
    pub g: Option<u8>,
    pub b: Option<u8>,
    pub uv: Option<u8>,
    pub shutter: Option<u8>,
    pub macro_color: Option<u8>,
    pub macro_speed: Option<u8>,
    pub raw_updates: Vec<(u16, u8)>,
    pub clear_all: bool,
}

impl ManualChannelPatch {
    pub fn is_empty(&self) -> bool {
        self.dim.is_none()
            && self.r.is_none()
            && self.g.is_none()
            && self.b.is_none()
            && self.uv.is_none()
            && self.shutter.is_none()
            && self.macro_color.is_none()
            && self.macro_speed.is_none()
            && self.raw_updates.is_empty()
            && !self.clear_all
    }
}

pub enum ManualAction {
    ApplyPatchSelected { ids: Vec<String>, patch: ManualChannelPatch },
    ApplySwatchSelected { ids: Vec<String>, r: u8, g: u8, b: u8, uv: u8 },
    SetAllDim(u8),
    OpenSaveScene,
    OpenGroupEditor(Option<String>),
}

const SWATCHES: [(&str, Color32, u8); 7] = [
    ("Neutro", Color32::from_rgb(255, 246, 234), 0),
    ("Cálido", Color32::from_rgb(255, 196, 120), 0),
    ("Ámbar", Color32::from_rgb(255, 152, 36), 0),
    ("Hielo", Color32::from_rgb(105, 185, 255), 20),
    ("Azul", Color32::from_rgb(28, 112, 255), 55),
    ("Noche UV", Color32::from_rgb(98, 56, 220), 180),
    ("Rojo", Color32::from_rgb(255, 38, 52), 0),
];

#[allow(clippy::too_many_arguments)]
pub fn show_manual_view(
    ui: &mut egui::Ui,
    fixtures: &[FixtureConfig],
    groups: &[FixtureGroup],
    values: &HashMap<String, FixtureValues>,
    library: &[GdtfFixtureDefinition],
    selected_fixture_id: &mut Option<String>,
    selected_fixture_ids: &mut Vec<String>,
    selection_anchor_id: &mut Option<String>,
) -> Option<ManualAction> {
    let mut action = None;

    // Keep selection valid & non-empty when fixtures exist
    selected_fixture_ids.retain(|id| fixtures.iter().any(|f| &f.id == id));
    if selected_fixture_ids.is_empty() {
        if let Some(ref sid) = selected_fixture_id {
            if fixtures.iter().any(|f| &f.id == sid) {
                selected_fixture_ids.push(sid.clone());
            }
        }
    }
    if selected_fixture_ids.is_empty() {
        if let Some(first) = fixtures.first() {
            selected_fixture_ids.push(first.id.clone());
            *selected_fixture_id = Some(first.id.clone());
            *selection_anchor_id = Some(first.id.clone());
        }
    }
    if selected_fixture_id
        .as_deref()
        .map(|sid| !selected_fixture_ids.iter().any(|x| x == sid))
        .unwrap_or(true)
    {
        *selected_fixture_id = selected_fixture_ids.first().cloned();
    }

    let sel_count = selected_fixture_ids.len();

    egui::ScrollArea::vertical()
        .id_salt("manual_view_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ── 1. SELECCIÓN DE FOCOS / FIXTURES (Shift / Ctrl Multi-Select) ──
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("SELECCIÓN DE FOCOS / FIXTURES")
                            .size(10.5)
                            .strong()
                            .color(MA_MUTED),
                    );
                    let sel_badge = if sel_count > 1 {
                        format!("{sel_count} seleccionados")
                    } else {
                        "1 seleccionado".to_string()
                    };
                    tiny_badge(
                        ui,
                        &sel_badge,
                        if sel_count > 1 { MA_CYAN } else { MA_DIM },
                    );
                    ui.label(
                        egui::RichText::new("Ctrl: añadir/quitar · Shift: rango")
                            .size(9.5)
                            .color(MA_DIM),
                    );
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

                    if fixture_action_tile(ui, "Selec.\nTodos", MA_CYAN, Vec2::new(72.0, 44.0)).clicked() {
                        *selected_fixture_ids = fixtures.iter().map(|f| f.id.clone()).collect();
                        *selected_fixture_id = selected_fixture_ids.first().cloned();
                        *selection_anchor_id = selected_fixture_ids.first().cloned();
                    }
                    if fixture_action_tile(ui, "Todos FULL", MA_YELLOW, Vec2::new(82.0, 44.0)).clicked() {
                        action = Some(ManualAction::SetAllDim(255));
                    }
                    if fixture_action_tile(ui, "Apagar\nTodos", MA_MUTED, Vec2::new(78.0, 44.0)).clicked() {
                        action = Some(ManualAction::SetAllDim(0));
                    }

                    let (ctrl_held, shift_held) =
                        ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));

                    for (idx, f) in fixtures.iter().enumerate() {
                        let is_sel = selected_fixture_ids.iter().any(|id| id == &f.id);
                        let is_primary = selected_fixture_id.as_deref() == Some(f.id.as_str());
                        let fval = values.get(&f.id);
                        let is_lit = fval.map(|v| v.dim > 0).unwrap_or(false);
                        let dot_col = fval
                            .map(|v| Color32::from_rgb(v.r, v.g, v.b))
                            .unwrap_or(MA_DIM);
                        if fixture_selector_card(ui, f, is_sel, is_primary, is_lit, dot_col).clicked() {
                            if shift_held {
                                let anchor_idx = selection_anchor_id
                                    .as_deref()
                                    .and_then(|aid| fixtures.iter().position(|fx| fx.id == aid))
                                    .unwrap_or(idx);
                                let lo = anchor_idx.min(idx);
                                let hi = anchor_idx.max(idx);
                                if !ctrl_held {
                                    selected_fixture_ids.clear();
                                }
                                for fx in &fixtures[lo..=hi] {
                                    if !selected_fixture_ids.iter().any(|x| x == &fx.id) {
                                        selected_fixture_ids.push(fx.id.clone());
                                    }
                                }
                                *selected_fixture_id = Some(f.id.clone());
                            } else if ctrl_held {
                                if let Some(pos) = selected_fixture_ids.iter().position(|x| x == &f.id) {
                                    if selected_fixture_ids.len() > 1 {
                                        selected_fixture_ids.remove(pos);
                                    }
                                } else {
                                    selected_fixture_ids.push(f.id.clone());
                                }
                                *selected_fixture_id = Some(f.id.clone());
                                *selection_anchor_id = Some(f.id.clone());
                            } else {
                                selected_fixture_ids.clear();
                                selected_fixture_ids.push(f.id.clone());
                                *selected_fixture_id = Some(f.id.clone());
                                *selection_anchor_id = Some(f.id.clone());
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                    ui.label(
                        egui::RichText::new("GRUPOS:")
                            .size(9.5)
                            .strong()
                            .color(MA_MUTED),
                    );
                    let shift_held = ui.input(|i| i.modifiers.shift);
                    for g in groups {
                        let valid_ids: Vec<String> = g
                            .fixture_ids
                            .iter()
                            .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                            .cloned()
                            .collect();
                        let is_active = !valid_ids.is_empty()
                            && valid_ids.len() == selected_fixture_ids.len()
                            && valid_ids.iter().all(|id| selected_fixture_ids.contains(id));
                        let col = parse_hex_color(&g.color_hex, MA_CYAN);
                        let resp = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{} ({})", g.name, valid_ids.len()))
                                        .size(9.5)
                                        .strong()
                                        .color(if is_active { Color32::BLACK } else { MA_TEXT }),
                                )
                                .fill(if is_active { col } else { MA_VOID })
                                .stroke(Stroke::new(1.0_f32, col)),
                            )
                            .on_hover_text(
                                "Clic: seleccionar grupo · Shift: sumar · Clic der.: editar",
                            );
                        if resp.clicked() {
                            if shift_held {
                                for id in &valid_ids {
                                    if !selected_fixture_ids.contains(id) {
                                        selected_fixture_ids.push(id.clone());
                                    }
                                }
                            } else if !valid_ids.is_empty() {
                                *selected_fixture_ids = valid_ids;
                            }
                            *selected_fixture_id = selected_fixture_ids.first().cloned();
                            *selection_anchor_id = selected_fixture_ids.first().cloned();
                        } else if resp.secondary_clicked() {
                            action = Some(ManualAction::OpenGroupEditor(Some(g.id.clone())));
                        }
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("+ Grupo")
                                    .size(9.5)
                                    .strong()
                                    .color(MA_CYAN),
                            )
                            .fill(MA_KEY),
                        )
                        .on_hover_text("Crear un nuevo grupo con la selección actual")
                        .clicked()
                    {
                        action = Some(ManualAction::OpenGroupEditor(None));
                    }
                });
            });

            ui.add_space(6.0);

            // ── 2. QUICK COLOR SWATCHES (ONLY selected fixtures) ──
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("QUICK COLOR SWATCHES (Teatrales)")
                            .size(10.5)
                            .strong()
                            .color(MA_MUTED),
                    );
                    let target_lbl = if sel_count == 1 {
                        "Solo 1 foco sel.".to_string()
                    } else {
                        format!("Solo {sel_count} focos sel.")
                    };
                    tiny_badge(ui, &target_lbl, MA_CYAN);
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(7.0, 5.0);
                    for (label, color, uv) in SWATCHES {
                        if swatch_chip_button(ui, label, color).clicked() {
                            action = Some(ManualAction::ApplySwatchSelected {
                                ids: selected_fixture_ids.clone(),
                                r: color.r(),
                                g: color.g(),
                                b: color.b(),
                                uv,
                            });
                        }
                    }
                });
            });

            ui.add_space(6.0);

            let Some(fid) = selected_fixture_id.clone() else {
                ui.label(egui::RichText::new("No hay focos parcheados.").color(MA_DIM));
                return;
            };
            let Some(fixture) = fixtures.iter().find(|f| f.id == fid) else {
                return;
            };

            let mut cur = values
                .get(&fixture.id)
                .cloned()
                .unwrap_or_else(FixtureValues::off);
            let mut patch = ManualChannelPatch::default();

            // ── 3. CENTRAL PROGRAMMER: Color Wheel + RGB Sliders + PERFECTLY ALIGNED Vertical Faders ──
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let heading = if sel_count > 1 {
                        format!("{}  (+{} más)", fixture.name, sel_count - 1)
                    } else {
                        fixture.name.clone()
                    };
                    ui.label(egui::RichText::new(heading).size(14.5).strong().color(MA_CYAN));
                    let addr_txt = format!(
                        "U{} · DMX {}",
                        fixture.universe.unwrap_or(0),
                        fixture.start_address
                    );
                    ui.label(egui::RichText::new(addr_txt).color(MA_MUTED).monospace().size(11.5));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save_btn = egui::Button::new(
                            egui::RichText::new("Guardar Escena (+)")
                                .size(11.0)
                                .strong()
                                .color(Color32::BLACK),
                        )
                        .fill(MA_YELLOW)
                        .stroke(Stroke::new(1.0_f32, MA_YELLOW))
                        .min_size(Vec2::new(128.0, 24.0));
                        if ui.add(save_btn).clicked() {
                            action = Some(ManualAction::OpenSaveScene);
                        }

                        ui.separator();

                        let mut rgb = [cur.r, cur.g, cur.b];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            cur.r = rgb[0];
                            cur.g = rgb[1];
                            cur.b = rgb[2];
                            patch.r = Some(rgb[0]);
                            patch.g = Some(rgb[1]);
                            patch.b = Some(rgb[2]);
                        }
                        ui.label(egui::RichText::new("HEX / RGB").color(MA_DIM).size(10.5));
                    });
                });
                ui.separator();

                let fader_h = 166.0_f32;
                let avail_w = ui.available_width();
                let show_horizontal_split = avail_w >= 620.0;

                if show_horizontal_split {
                    ui.horizontal_top(|ui| {
                        // Left: GPU Color Wheel + RGB mini sliders
                        ui.allocate_ui_with_layout(
                            Vec2::new(186.0, fader_h + 74.0),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(186.0);
                                ui.set_max_width(186.0);
                                ui.add_space(4.0);
                                if color_wheel_picker(ui, &mut cur.r, &mut cur.g, &mut cur.b, 148.0) {
                                    patch.r = Some(cur.r);
                                    patch.g = Some(cur.g);
                                    patch.b = Some(cur.b);
                                }
                                ui.add_space(6.0);
                                if rgb_mini_bar(ui, "R", &mut cur.r, MA_RED) {
                                    patch.r = Some(cur.r);
                                }
                                if rgb_mini_bar(ui, "G", &mut cur.g, MA_GREEN) {
                                    patch.g = Some(cur.g);
                                }
                                if rgb_mini_bar(ui, "B", &mut cur.b, MA_CYAN) {
                                    patch.b = Some(cur.b);
                                }
                            },
                        );

                        ui.add_space(8.0);

                        // Right: Perfectly aligned row of fixed-height vertical fader strips
                        egui::ScrollArea::horizontal()
                            .id_salt("manual_main_faders_h")
                            .show(ui, |ui| {
                                draw_channel_strips_row(ui, &mut cur, &mut patch, fader_h);
                            });
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if color_wheel_picker(ui, &mut cur.r, &mut cur.g, &mut cur.b, 128.0) {
                                patch.r = Some(cur.r);
                                patch.g = Some(cur.g);
                                patch.b = Some(cur.b);
                            }
                            ui.vertical(|ui| {
                                if rgb_mini_bar(ui, "R", &mut cur.r, MA_RED) {
                                    patch.r = Some(cur.r);
                                }
                                if rgb_mini_bar(ui, "G", &mut cur.g, MA_GREEN) {
                                    patch.g = Some(cur.g);
                                }
                                if rgb_mini_bar(ui, "B", &mut cur.b, MA_CYAN) {
                                    patch.b = Some(cur.b);
                                }
                            });
                        });
                        ui.add_space(6.0);
                        egui::ScrollArea::horizontal()
                            .id_salt("manual_main_faders_narrow")
                            .show(ui, |ui| {
                                draw_channel_strips_row(ui, &mut cur, &mut patch, 140.0);
                            });
                    });
                }
            });

            ui.add_space(6.0);

            // ── 4. EXTENDED GDTF CHANNELS ──
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("EXTENDED GDTF CHANNELS")
                            .size(10.5)
                            .strong()
                            .color(MA_MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(egui::RichText::new("Clear Programmer").color(MA_MUTED))
                            .clicked()
                        {
                            patch.clear_all = true;
                        }
                    });
                });
                ui.add_space(4.0);

                let ext_channels: Vec<(u16, String, String, u8)> = fixture
                    .fixture_def_id
                    .as_deref()
                    .and_then(|id| library.iter().find(|d| d.id == id))
                    .and_then(|def| {
                        fixture
                            .mode_id
                            .as_deref()
                            .and_then(|mid| def.modes.iter().find(|m| m.id == mid))
                            .or_else(|| def.modes.first())
                    })
                    .map(|mode| {
                        mode.channels
                            .iter()
                            .filter(|ch| {
                                !matches!(
                                    ch.primary_attribute(),
                                    "Dimmer"
                                        | "ColorAdd_R"
                                        | "ColorAdd_G"
                                        | "ColorAdd_B"
                                        | "ColorAdd_UV"
                                        | "Shutter1"
                                        | "Shutter1Strobe"
                                        | "ColorMacro1"
                                        | "ColorMacro1Rate"
                                )
                            })
                            .map(|ch| {
                                (
                                    ch.offset,
                                    ch.name.clone(),
                                    ch.primary_attribute().to_string(),
                                    ch.default_value,
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                if ext_channels.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Este foco no define canales GDTF extendidos (Pan/Tilt/Zoom/Iris/Frost/Gobo/Prism). Crea o importa un perfil en F6 Patch / Net.",
                        )
                        .size(11.5)
                        .color(MA_DIM),
                    );
                } else {
                    egui::ScrollArea::horizontal()
                        .id_salt("manual_ext_gdtf_scroll")
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                for (offset, name, attr, def_val) in ext_channels {
                                    let is_pt = matches!(attr.as_str(), "Pan" | "Tilt");
                                    let mut rv = cur
                                        .raw
                                        .as_ref()
                                        .and_then(|m| m.get(&offset).copied())
                                        .unwrap_or(def_val) as f32;
                                    let short_name: String = name.chars().take(10).collect();
                                    let accent = match attr.as_str() {
                                        "Pan" | "Tilt" => MA_CYAN,
                                        "Zoom" | "Focus" | "Focus1" => MA_YELLOW,
                                        "Iris" | "Frost" | "Frost1" => MA_GREEN,
                                        "Gobo1" | "Prism1" => MA_PURPLE,
                                        _ => MA_AMBER,
                                    };
                                    let active = (rv - def_val as f32).abs() > 0.5;
                                    let pct_txt = format!("{}%", (rv / 255.0 * 100.0).round() as u8);
                                    let card_h = 174.0_f32;
                                    let card_w = if is_pt { 136.0_f32 } else { 70.0_f32 };

                                    let (bg, border) = uniform_strip_colors(accent, active, true);
                                    egui::Frame::new()
                                        .fill(bg)
                                        .stroke(Stroke::new(1.2_f32, border))
                                        .corner_radius(CornerRadius::same(7))
                                        .inner_margin(egui::Margin::same(7))
                                        .show(ui, |ui| {
                                            ui.set_min_size(Vec2::new(card_w - 14.0, card_h - 14.0));
                                            ui.set_max_size(Vec2::new(card_w - 14.0, card_h - 14.0));
                                            ui.vertical_centered(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&short_name)
                                                        .size(10.5)
                                                        .strong()
                                                        .color(MA_TEXT),
                                                );
                                                if is_pt {
                                                    ui.horizontal(|ui| {
                                                        let kr = rotary_knob(
                                                            ui,
                                                            &mut rv,
                                                            0.0..=255.0,
                                                            58.0,
                                                            accent,
                                                            &short_name,
                                                            &pct_txt,
                                                            def_val as f32,
                                                        );
                                                        let sr = ma3_vslider(
                                                            ui,
                                                            &mut rv,
                                                            0.0..=255.0,
                                                            104.0,
                                                            42.0,
                                                            accent,
                                                            "",
                                                            &pct_txt,
                                                            def_val as f32,
                                                        );
                                                        if kr.changed() || sr.changed() {
                                                            patch.raw_updates.push((offset, rv.round() as u8));
                                                        }
                                                    });
                                                } else {
                                                    let sr = ma3_vslider(
                                                        ui,
                                                        &mut rv,
                                                        0.0..=255.0,
                                                        104.0,
                                                        44.0,
                                                        accent,
                                                        "",
                                                        &pct_txt,
                                                        def_val as f32,
                                                    );
                                                    if sr.changed() {
                                                        patch.raw_updates.push((offset, rv.round() as u8));
                                                    }
                                                }
                                            });
                                        });
                                }
                            });
                        });
                }
            });

            if !patch.is_empty() && action.is_none() {
                action = Some(ManualAction::ApplyPatchSelected {
                    ids: selected_fixture_ids.clone(),
                    patch,
                });
            }
        });

    action
}

fn uniform_strip_colors(accent: Color32, active: bool, use_tint: bool) -> (Color32, Color32) {
    if use_tint {
        let fill = if active {
            Color32::from_rgb(
                (0x17_u16 + (accent.r() as u16) / 14).min(0x36) as u8,
                (0x1C_u16 + (accent.g() as u16) / 14).min(0x3C) as u8,
                (0x24_u16 + (accent.b() as u16) / 14).min(0x46) as u8,
            )
        } else {
            Color32::from_rgb(0x17, 0x1D, 0x26)
        };
        let border = if active {
            accent
        } else {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)
        };
        (fill, border)
    } else {
        let fill = if active {
            Color32::from_rgb(0x22, 0x2B, 0x38)
        } else {
            Color32::from_rgb(0x1C, 0x23, 0x2E)
        };
        let border = if active { MA_AMBER } else { MA_BORDER };
        (fill, border)
    }
}

/// Renders all 8 primary fader strips inside `horizontal_top` with identical
/// frame padding, stroke width, and fixed pixel height so every fader aligns cleanly.
fn draw_channel_strips_row(
    ui: &mut egui::Ui,
    cur: &mut FixtureValues,
    patch: &mut ManualChannelPatch,
    fader_h: f32,
) {
    let strip_w = 66.0_f32;
    let strip_h = fader_h + 70.0;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        let mut dim = cur.dim as f32;
        let dim_pct = format!("{}%", (dim / 255.0 * 100.0).round() as u8);
        if strip_card_aligned(ui, "DIM", &dim_pct, Color32::WHITE, cur.dim > 0, &mut dim, fader_h, strip_w, strip_h, true) {
            cur.dim = dim.round() as u8;
            patch.dim = Some(cur.dim);
        }

        let mut r = cur.r as f32;
        let r_pct = format!("{}%", (r / 255.0 * 100.0).round() as u8);
        if strip_card_aligned(ui, "R", &r_pct, MA_RED, cur.r > 0, &mut r, fader_h, strip_w, strip_h, true) {
            cur.r = r.round() as u8;
            patch.r = Some(cur.r);
        }

        let mut g = cur.g as f32;
        let g_pct = format!("{}%", (g / 255.0 * 100.0).round() as u8);
        if strip_card_aligned(ui, "G", &g_pct, MA_GREEN, cur.g > 0, &mut g, fader_h, strip_w, strip_h, true) {
            cur.g = g.round() as u8;
            patch.g = Some(cur.g);
        }

        let mut b = cur.b as f32;
        let b_pct = format!("{}%", (b / 255.0 * 100.0).round() as u8);
        if strip_card_aligned(ui, "B", &b_pct, MA_CYAN, cur.b > 0, &mut b, fader_h, strip_w, strip_h, true) {
            cur.b = b.round() as u8;
            patch.b = Some(cur.b);
        }

        let mut uv = cur.uv as f32;
        let uv_pct = format!("{}%", (uv / 255.0 * 100.0).round() as u8);
        if strip_card_aligned(ui, "UV", &uv_pct, MA_PURPLE, cur.uv > 0, &mut uv, fader_h, strip_w, strip_h, true) {
            cur.uv = uv.round() as u8;
            patch.uv = Some(cur.uv);
        }

        let mut sh = cur.shutter as f32;
        let sh_txt = format!("{}", cur.shutter);
        if strip_card_aligned(ui, "SH", &sh_txt, MA_AMBER, cur.shutter > 0, &mut sh, fader_h, strip_w, strip_h, false) {
            cur.shutter = sh.round() as u8;
            patch.shutter = Some(cur.shutter);
        }

        let mut mc = cur.macro_color as f32;
        let mc_txt = if cur.macro_color == 0 {
            "Off".to_string()
        } else {
            format!("{}", cur.macro_color)
        };
        if strip_card_aligned(ui, "MC", &mc_txt, Color32::from_rgb(0x94, 0xA3, 0xB8), cur.macro_color > 0, &mut mc, fader_h, strip_w, strip_h, false) {
            cur.macro_color = mc.round() as u8;
            patch.macro_color = Some(cur.macro_color);
        }

        let mut ms = cur.macro_speed as f32;
        let ms_txt = if cur.macro_speed == 0 {
            "Off".to_string()
        } else {
            format!("{}", cur.macro_speed)
        };
        if strip_card_aligned(ui, "MS", &ms_txt, Color32::from_rgb(0x94, 0xA3, 0xB8), cur.macro_speed > 0, &mut ms, fader_h, strip_w, strip_h, false) {
            cur.macro_speed = ms.round() as u8;
            patch.macro_speed = Some(cur.macro_speed);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn strip_card_aligned(
    ui: &mut egui::Ui,
    title: &str,
    bottom_txt: &str,
    accent: Color32,
    active: bool,
    val: &mut f32,
    fader_h: f32,
    strip_w: f32,
    strip_h: f32,
    use_tint: bool,
) -> bool {
    let mut changed = false;
    let (fill, border) = uniform_strip_colors(accent, active, use_tint);
    let inner_w = strip_w - 14.0;
    let inner_h = strip_h - 14.0;

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.2_f32, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::same(7))
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(inner_w, inner_h));
            ui.set_max_size(Vec2::new(inner_w, inner_h));
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.add_sized(
                    [inner_w, 16.0],
                    egui::Label::new(
                        egui::RichText::new(title)
                            .size(11.0)
                            .strong()
                            .color(if active { accent } else { MA_TEXT }),
                    ),
                );
                let resp = ma3_vslider(ui, val, 0.0..=255.0, fader_h, 42.0, accent, "", "", 0.0);
                if resp.changed() {
                    changed = true;
                }
                let pill_rect = Rect::from_min_size(
                    Pos2::new(ui.cursor().left() + (inner_w - 44.0) * 0.5, ui.cursor().top()),
                    Vec2::new(44.0, 18.0),
                );
                ui.allocate_exact_size(Vec2::new(inner_w, 18.0), Sense::hover());
                let p = ui.painter();
                p.rect(
                    pill_rect,
                    CornerRadius::same(4),
                    MA_VOID,
                    Stroke::new(1.0_f32, MA_BORDER),
                    StrokeKind::Inside,
                );
                p.text(
                    pill_rect.center(),
                    Align2::CENTER_CENTER,
                    bottom_txt,
                    FontId::monospace(10.0),
                    MA_TEXT,
                );
            });
        });
    changed
}

fn fixture_action_tile(ui: &mut egui::Ui, label: &str, accent: Color32, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            Color32::from_rgb(0x28, 0x32, 0x42)
        } else {
            MA_KEY
        };
        p.rect(
            rect,
            CornerRadius::same(6),
            fill,
            Stroke::new(1.0_f32, if resp.hovered() { accent } else { MA_BORDER }),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(10.5),
            if resp.hovered() { accent } else { MA_TEXT },
        );
    }
    resp
}

fn fixture_selector_card(
    ui: &mut egui::Ui,
    f: &FixtureConfig,
    selected: bool,
    primary: bool,
    is_lit: bool,
    dot_col: Color32,
) -> egui::Response {
    let size = Vec2::new(112.0, 44.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if primary {
            Color32::from_rgb(0x16, 0x2F, 0x3D)
        } else if selected {
            Color32::from_rgb(0x15, 0x26, 0x34)
        } else if resp.hovered() {
            Color32::from_rgb(0x24, 0x2D, 0x3B)
        } else {
            Color32::from_rgb(0x1B, 0x22, 0x2D)
        };
        let border = if primary {
            MA_CYAN
        } else if selected {
            Color32::from_rgb(0x38, 0x98, 0xCC)
        } else if resp.hovered() {
            Color32::from_rgb(0x47, 0x55, 0x69)
        } else {
            MA_BORDER
        };
        if selected {
            p.rect_filled(
                rect.expand(1.5),
                CornerRadius::same(7),
                Color32::from_rgba_unmultiplied(
                    MA_CYAN.r(),
                    MA_CYAN.g(),
                    MA_CYAN.b(),
                    if primary { 38 } else { 22 },
                ),
            );
        }
        p.rect(
            rect,
            CornerRadius::same(6),
            fill,
            Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
            StrokeKind::Inside,
        );
        let title: String = f.name.chars().take(13).collect();
        p.text(
            Pos2::new(rect.left() + 8.0, rect.top() + 14.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(11.0),
            if selected { Color32::WHITE } else { MA_TEXT },
        );
        let dmx_txt = format!("DMX {}", f.start_address);
        p.text(
            Pos2::new(rect.left() + 8.0, rect.bottom() - 12.0),
            Align2::LEFT_CENTER,
            dmx_txt,
            FontId::monospace(9.5),
            if selected { MA_CYAN } else { MA_DIM },
        );
        if is_lit {
            let dot_p = Pos2::new(rect.right() - 10.0, rect.bottom() - 12.0);
            p.circle_filled(dot_p, 4.0, dot_col);
        }
    }
    resp
}

fn swatch_chip_button(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    let size = Vec2::new(92.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            Color32::from_rgb(0x28, 0x32, 0x42)
        } else {
            Color32::from_rgb(0x1C, 0x23, 0x2E)
        };
        p.rect(
            rect,
            CornerRadius::same(6),
            fill,
            Stroke::new(1.0_f32, if resp.hovered() { color } else { MA_BORDER }),
            StrokeKind::Inside,
        );
        p.text(
            Pos2::new(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            MA_TEXT,
        );
        let chip = Rect::from_center_size(Pos2::new(rect.right() - 14.0, rect.center().y), Vec2::splat(16.0));
        p.rect(
            chip,
            CornerRadius::same(3),
            color,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 90)),
            StrokeKind::Inside,
        );
    }
    resp
}

fn rgb_mini_bar(ui: &mut egui::Ui, label: &str, val: &mut u8, accent: Color32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(10.5).strong().color(accent).monospace());
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(118.0, 14.0), Sense::click_and_drag());
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                *val = (t * 255.0).round() as u8;
                changed = true;
            }
        }
        let p = ui.painter();
        let bar = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 6.0));
        p.rect_filled(bar, CornerRadius::same(3), MA_VOID);
        let norm = *val as f32 / 255.0;
        let fill_rect = Rect::from_min_max(
            bar.left_top(),
            Pos2::new(bar.left() + bar.width() * norm, bar.bottom()),
        );
        p.rect_filled(fill_rect, CornerRadius::same(3), accent);
        let knob_x = bar.left() + bar.width() * norm;
        p.circle_filled(Pos2::new(knob_x, bar.center().y), 5.0, Color32::from_rgb(0x3B, 0x47, 0x59));
        p.circle_stroke(Pos2::new(knob_x, bar.center().y), 5.0, Stroke::new(1.2_f32, accent));

        let pct = (*val as f32 / 255.0 * 100.0).round() as u8;
        let txt = format!("{pct}");
        egui::Frame::new()
            .fill(MA_VOID)
            .stroke(Stroke::new(1.0_f32, MA_BORDER))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(egui::Margin::symmetric(5, 1))
            .show(ui, |ui| {
                ui.set_min_width(24.0);
                ui.label(egui::RichText::new(txt).size(9.5).monospace().color(MA_TEXT));
            });
    });
    changed
}
