use crate::types::{CueList, FxPreset, Ma3FaderSlot, ScenePreset};
use crate::ui::theme::{
    panel_frame, tinted_frame, MA_AMBER, MA_BLUE, MA_BORDER, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY,
    MA_MUTED, MA_PINK, MA_PURPLE, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{flash_button, ma3_vslider, tiny_badge};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, Vec2,
};

pub enum CuesAction {
    Transport { cue_list_id: String, action: String, index: Option<usize> },
    FaderLive { fader_id: String, level: u8, flash: bool },
    SetFaderTarget { fader_id: String, target_type: String, target_id: Option<String>, label: String },
    SetMixMode(String),
    AddCueFromScene { cue_list_id: String, scene_id: String },
    DeleteCue { cue_list_id: String, cue_id: String },
}

pub fn show_cues_view(
    ui: &mut egui::Ui,
    cue_lists: &[CueList],
    active_cl_id: &mut String,
    faders: &[Ma3FaderSlot],
    scenes: &[ScenePreset],
    fx_presets: &[FxPreset],
    mix_mode: &str,
    new_cue_scene_id: &mut String,
) -> Option<CuesAction> {
    let mut action = None;

    // ── Top CueList Control Bar (Global Mix Rule + Transport + Add Cue) ──
    panel_frame().inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Global Mix Rule:").size(11.0).color(MA_MUTED));
            for (m, lbl) in [
                ("htp-dim-ltp-rest", "HTP Dim + LTP Resto"),
                ("ltp-strict", "LTP Estricto"),
                ("exclusive", "Exclusivo"),
            ] {
                let active = mix_mode == m;
                let btn = egui::Button::new(
                    egui::RichText::new(lbl)
                        .size(11.0)
                        .color(if active { Color32::WHITE } else { MA_MUTED }),
                )
                .fill(if active { Color32::from_rgb(0x2B, 0x35, 0x47) } else { MA_KEY })
                .stroke(Stroke::new(1.0_f32, if active { MA_YELLOW } else { MA_BORDER }));
                if ui.add(btn).clicked() {
                    action = Some(CuesAction::SetMixMode(m.to_string()));
                }
            }

            if let Some(cl) = cue_lists
                .iter()
                .find(|c| c.id.as_str() == active_cl_id.as_str())
                .or_else(|| cue_lists.first())
            {
                *active_cl_id = cl.id.clone();

                if cue_lists.len() > 1 {
                    ui.separator();
                    let cur_name = cl.name.clone();
                    egui::ComboBox::from_id_salt("cuelist_picker_top")
                        .width(140.0)
                        .selected_text(cur_name)
                        .show_ui(ui, |ui| {
                            for c in cue_lists {
                                ui.selectable_value(active_cl_id, c.id.clone(), &c.name);
                            }
                        });
                }

                ui.separator();
                let back_btn = egui::Button::new(
                    egui::RichText::new("<< BACK (B)").size(11.0).strong().color(MA_TEXT),
                )
                .fill(MA_KEY)
                .stroke(Stroke::new(1.0_f32, MA_BORDER));
                if ui.add(back_btn).clicked() {
                    action = Some(CuesAction::Transport {
                        cue_list_id: cl.id.clone(),
                        action: "back".to_string(),
                        index: None,
                    });
                }

                let go_btn = egui::Button::new(
                    egui::RichText::new("GO > (G)").size(11.0).strong().color(Color32::WHITE),
                )
                .fill(Color32::from_rgb(0x16, 0x5B, 0x34))
                .stroke(Stroke::new(1.2_f32, MA_GREEN));
                if ui.add(go_btn).clicked() {
                    action = Some(CuesAction::Transport {
                        cue_list_id: cl.id.clone(),
                        action: "go".to_string(),
                        index: None,
                    });
                }

                let pause_btn = egui::Button::new(
                    egui::RichText::new("|| PAUSE").size(11.0).strong().color(Color32::WHITE),
                )
                .fill(Color32::from_rgb(0x18, 0x3A, 0x61))
                .stroke(Stroke::new(1.0_f32, MA_BLUE));
                if ui.add(pause_btn).clicked() {
                    action = Some(CuesAction::Transport {
                        cue_list_id: cl.id.clone(),
                        action: "pause".to_string(),
                        index: None,
                    });
                }

                let off_btn = egui::Button::new(
                    egui::RichText::new("OFF").size(11.0).strong().color(Color32::WHITE),
                )
                .fill(Color32::from_rgb(0x52, 0x1E, 0x24))
                .stroke(Stroke::new(1.0_f32, MA_RED));
                if ui.add(off_btn).clicked() {
                    action = Some(CuesAction::Transport {
                        cue_list_id: cl.id.clone(),
                        action: "off".to_string(),
                        index: None,
                    });
                }

                // Right: Add Cue from Scene
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("+ Añadir Cue").size(11.0).strong())
                                .fill(MA_KEY)
                                .stroke(Stroke::new(1.0_f32, MA_BORDER)),
                        )
                        .clicked()
                        && !new_cue_scene_id.is_empty()
                    {
                        action = Some(CuesAction::AddCueFromScene {
                            cue_list_id: cl.id.clone(),
                            scene_id: new_cue_scene_id.clone(),
                        });
                    }
                    if new_cue_scene_id.is_empty() {
                        if let Some(first) = scenes.first() {
                            *new_cue_scene_id = first.id.clone();
                        }
                    }
                    let sel_name = scenes
                        .iter()
                        .find(|s| s.id.as_str() == new_cue_scene_id.as_str())
                        .map(|s| s.name.as_str())
                        .unwrap_or("Escena...");
                    egui::ComboBox::from_id_salt("add_cue_scene_combo")
                        .width(126.0)
                        .selected_text(sel_name)
                        .show_ui(ui, |ui| {
                            for s in scenes {
                                ui.selectable_value(new_cue_scene_id, s.id.clone(), &s.name);
                            }
                        });
                });
            }
        });
    });

    ui.add_space(6.0);

    // ── Cue Table Panel ──
    let table_max_h = (ui.available_height() * 0.36).clamp(115.0, 210.0);
    panel_frame().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        if let Some(cl) = cue_lists
            .iter()
            .find(|c| c.id.as_str() == active_cl_id.as_str())
            .or_else(|| cue_lists.first())
        {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(cl.name.to_uppercase())
                        .size(11.5)
                        .strong()
                        .color(MA_YELLOW),
                );
                let st_col = match cl.status.as_str() {
                    "playing" => MA_GREEN,
                    "paused" => MA_AMBER,
                    _ => MA_MUTED,
                };
                tiny_badge(ui, &cl.status.to_uppercase(), st_col);
                let count_txt = format!("{} cues", cl.cues.len());
                ui.label(egui::RichText::new(count_txt).size(10.5).color(MA_DIM));
            });
            ui.add_space(4.0);

            // Column headers (exact budget including 7-column item_spacing + frame padding)
            let avail_w = (ui.available_width() - 28.0).max(460.0);
            let col_id = 38.0;
            let col_fade = 54.0;
            let col_delay = 54.0;
            let col_trig = 72.0;
            let col_status = 104.0;
            let col_act = 56.0;
            let spacing_total = 6.0 * 7.0;
            let col_name = (avail_w - col_id - col_fade - col_delay - col_trig - col_status - col_act - spacing_total).max(100.0);

            egui::Frame::new()
                .fill(MA_VOID)
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([col_id, 16.0], egui::Label::new(egui::RichText::new("ID").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_name, 16.0], egui::Label::new(egui::RichText::new("Name").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_fade, 16.0], egui::Label::new(egui::RichText::new("Fade (s)").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_delay, 16.0], egui::Label::new(egui::RichText::new("Delay (s)").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_trig, 16.0], egui::Label::new(egui::RichText::new("Trigger").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_status, 16.0], egui::Label::new(egui::RichText::new("Status").size(10.5).strong().color(MA_MUTED)));
                        ui.add_sized([col_act, 16.0], egui::Label::new(egui::RichText::new("Actions").size(10.5).strong().color(MA_MUTED)));
                    });
                });

            ui.add_space(2.0);

            egui::ScrollArea::vertical()
                .id_salt("cue_table_rows_scroll")
                .max_height(table_max_h)
                .show(ui, |ui| {
                    let active_idx = cl.active_cue_index;
                    for (idx, cue) in cl.cues.iter().enumerate() {
                        let is_cur = active_idx == idx as i32 && cl.status != "stopped";
                        let is_prev = cl.status != "stopped" && active_idx > 0 && idx as i32 == active_idx - 1;
                        let is_next = cl.status != "stopped" && idx as i32 == active_idx + 1;

                        let row_bg = if is_cur {
                            Color32::from_rgb(0x16, 0x39, 0x26)
                        } else if idx % 2 == 1 {
                            Color32::from_rgb(0x16, 0x1C, 0x26)
                        } else {
                            Color32::from_rgb(0x19, 0x20, 0x2B)
                        };
                        let row_stroke = if is_cur {
                            Stroke::new(1.2_f32, MA_GREEN)
                        } else {
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(45, 55, 72, 110))
                        };

                        egui::Frame::new()
                            .fill(row_bg)
                            .stroke(row_stroke)
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let num_txt = format!("{:.1}", cue.number);
                                    ui.add_sized(
                                        [col_id, 22.0],
                                        egui::Label::new(
                                            egui::RichText::new(num_txt)
                                                .monospace()
                                                .size(11.5)
                                                .color(if is_cur { Color32::WHITE } else { MA_MUTED }),
                                        ),
                                    );
                                    if ui
                                        .add_sized(
                                            [col_name, 22.0],
                                            egui::Button::new(
                                                egui::RichText::new(&cue.name)
                                                    .size(12.0)
                                                    .strong()
                                                    .color(if is_cur { Color32::WHITE } else { MA_TEXT }),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        action = Some(CuesAction::Transport {
                                            cue_list_id: cl.id.clone(),
                                            action: "jump".to_string(),
                                            index: Some(idx),
                                        });
                                    }

                                    let fade_txt = format!("{:.1}s", cue.fade_ms as f32 / 1000.0);
                                    ui.add_sized(
                                        [col_fade, 22.0],
                                        egui::Label::new(egui::RichText::new(fade_txt).monospace().size(11.0).color(MA_MUTED)),
                                    );
                                    let delay_txt = format!("{:.1}s", cue.delay_ms as f32 / 1000.0);
                                    ui.add_sized(
                                        [col_delay, 22.0],
                                        egui::Label::new(egui::RichText::new(delay_txt).monospace().size(11.0).color(MA_MUTED)),
                                    );

                                    // Colored Trigger badge
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_trig, 22.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            let t_col = match cue.trigger.to_lowercase().as_str() {
                                                "follow" => MA_YELLOW,
                                                "go" | "auto" => MA_GREEN,
                                                "loop" => MA_PURPLE,
                                                _ => MA_AMBER,
                                            };
                                            tiny_badge(ui, &cue.trigger.to_uppercase(), t_col);
                                        },
                                    );

                                    // Status badge + progress strip on active row
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_status, 22.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            if is_cur {
                                                tiny_badge(ui, "ACTIVE / CURRENT", MA_GREEN);
                                            } else if is_prev {
                                                tiny_badge(ui, "PREVIOUS", MA_MUTED);
                                            } else if is_next {
                                                tiny_badge(ui, "NEXT", MA_CYAN);
                                            }
                                        },
                                    );

                                    // Action buttons
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(col_act, 22.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button(egui::RichText::new(">").strong().color(MA_GREEN))
                                                .on_hover_text("Lanzar Cue")
                                                .clicked()
                                            {
                                                action = Some(CuesAction::Transport {
                                                    cue_list_id: cl.id.clone(),
                                                    action: "jump".to_string(),
                                                    index: Some(idx),
                                                });
                                            }
                                            if ui
                                                .small_button(egui::RichText::new("X").strong().color(MA_RED))
                                                .on_hover_text("Eliminar Cue")
                                                .clicked()
                                            {
                                                action = Some(CuesAction::DeleteCue {
                                                    cue_list_id: cl.id.clone(),
                                                    cue_id: cue.id.clone(),
                                                });
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(2.0);
                    }
                });
        }
    });

    ui.add_space(6.0);

    // ── Bottom Color-Framed MA3 Hardware Fader Wing ──
    panel_frame().inner_margin(egui::Margin::same(8)).show(ui, |ui| {
        let wing_h = ui.available_height().max(220.0);
        // Reserve exact chrome inside each fader card: title(16) + vslider extra(36) + badge(20) + Flash(23) + Go/||(20) + Combo(22) + paddings/spacing(32) = ~169
        let fader_h = (wing_h - 178.0).clamp(76.0, 168.0);
        let strip_w = 100.0_f32;
        let strip_h = fader_h + 158.0;

        egui::ScrollArea::horizontal()
            .id_salt("ma3_faders_wing_scroll")
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    for fd in faders {
                        let (accent, cat_lbl) = match fd.target_type.as_str() {
                            "cuelist" => (MA_AMBER, "CUELIST"),
                            "fx" => (MA_PINK, "FX"),
                            "scene" => {
                                if fd.slot_index % 2 == 0 {
                                    (MA_BLUE, "ESCENA")
                                } else {
                                    (MA_YELLOW, "ESCENA")
                                }
                            }
                            _ => (MA_MUTED, "VACIO"),
                        };
                        let is_active = fd.active || fd.flash || fd.level > 0;

                        ui.allocate_ui_with_layout(
                            Vec2::new(strip_w, strip_h),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(strip_w);
                                ui.set_max_width(strip_w);
                                tinted_frame(accent, is_active).show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        let short_lbl: String = fd.label.chars().take(12).collect();
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(short_lbl)
                                                    .size(10.0)
                                                    .strong()
                                                    .color(MA_TEXT),
                                            )
                                            .truncate(),
                                        );

                                        let mut lvl = fd.level as f32;
                                        let lvl_txt = format!("{}%", lvl.round() as u8);
                                        let vresp = ma3_vslider(
                                            ui,
                                            &mut lvl,
                                            0.0..=100.0,
                                            fader_h,
                                            54.0,
                                            accent,
                                            "",
                                            &lvl_txt,
                                            0.0,
                                        );

                                        tiny_badge(ui, cat_lbl, accent);
                                        ui.add_space(2.0);

                                        let (held, _) = flash_button(
                                            ui,
                                            "Flash",
                                            Vec2::new(80.0, 22.0),
                                            accent,
                                            fd.flash,
                                        );

                                        let new_lvl = lvl.round() as u8;
                                        if vresp.changed() || held != fd.flash {
                                            action = Some(CuesAction::FaderLive {
                                                fader_id: fd.id.clone(),
                                                level: new_lvl,
                                                flash: held,
                                            });
                                        }

                                        ui.add_space(2.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            if draw_mini_key(ui, "Go", Vec2::new(38.0, 19.0), MA_GREEN).clicked() {
                                                if fd.target_type == "cuelist" {
                                                    if let Some(ref tid) = fd.target_id {
                                                        action = Some(CuesAction::Transport {
                                                            cue_list_id: tid.clone(),
                                                            action: "go".to_string(),
                                                            index: None,
                                                        });
                                                    }
                                                } else {
                                                    action = Some(CuesAction::FaderLive {
                                                        fader_id: fd.id.clone(),
                                                        level: 100,
                                                        flash: false,
                                                    });
                                                }
                                            }
                                            if draw_mini_key(ui, "||", Vec2::new(38.0, 19.0), MA_MUTED).clicked() {
                                                if fd.target_type == "cuelist" {
                                                    if let Some(ref tid) = fd.target_id {
                                                        action = Some(CuesAction::Transport {
                                                            cue_list_id: tid.clone(),
                                                            action: "pause".to_string(),
                                                            index: None,
                                                        });
                                                    }
                                                } else {
                                                    action = Some(CuesAction::FaderLive {
                                                        fader_id: fd.id.clone(),
                                                        level: 0,
                                                        flash: false,
                                                    });
                                                }
                                            }
                                        });

                                        ui.add_space(2.0);
                                        egui::ComboBox::from_id_salt(format!("fd_target_{}", fd.id))
                                            .width(80.0)
                                            .selected_text("Asignar")
                                            .show_ui(ui, |ui| {
                                                for s in scenes {
                                                    if ui
                                                        .selectable_label(
                                                            fd.target_id.as_deref() == Some(s.id.as_str()),
                                                            format!("Esc: {}", s.name),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some(CuesAction::SetFaderTarget {
                                                            fader_id: fd.id.clone(),
                                                            target_type: "scene".to_string(),
                                                            target_id: Some(s.id.clone()),
                                                            label: s.name.clone(),
                                                        });
                                                    }
                                                }
                                                for p in fx_presets {
                                                    if ui
                                                        .selectable_label(
                                                            fd.target_id.as_deref() == Some(p.id.as_str()),
                                                            format!("FX: {}", p.name),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some(CuesAction::SetFaderTarget {
                                                            fader_id: fd.id.clone(),
                                                            target_type: "fx".to_string(),
                                                            target_id: Some(p.id.clone()),
                                                            label: p.name.clone(),
                                                        });
                                                    }
                                                }
                                                for cl in cue_lists {
                                                    if ui
                                                        .selectable_label(
                                                            fd.target_id.as_deref() == Some(cl.id.as_str()),
                                                            format!("CL: {}", cl.name),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some(CuesAction::SetFaderTarget {
                                                            fader_id: fd.id.clone(),
                                                            target_type: "cuelist".to_string(),
                                                            target_id: Some(cl.id.clone()),
                                                            label: cl.name.clone(),
                                                        });
                                                    }
                                                }
                                            });
                                    });
                                });
                            },
                        );
                    }
                });
            });
    });

    action
}

fn draw_mini_key(ui: &mut egui::Ui, label: &str, size: Vec2, accent: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if resp.hovered() {
            Color32::from_rgb(0x2B, 0x35, 0x45)
        } else {
            MA_KEY
        };
        p.rect(
            rect,
            CornerRadius::same(4),
            fill,
            Stroke::new(1.0_f32, if resp.hovered() { accent } else { MA_BORDER }),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.5),
            if resp.hovered() { accent } else { MA_TEXT },
        );
    }
    resp
}
