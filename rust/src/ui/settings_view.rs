use crate::dmx::DMX_UNIVERSE_SIZE;
use crate::types::{
    now_ms, ArtNetConfig, ArtNetStatus, FixtureConfig, GdtfChannelFunction, GdtfDmxChannel,
    GdtfDmxMode, GdtfFixtureDefinition, GdtfLogicalChannel, GdtfPhysical, GdtfShareItem,
    ProjectSummary,
};
use crate::ui::brand::{draw_ds_hero_title, draw_neon_brand_line, BrandAssets};
use crate::ui::theme::{
    panel_frame, MA_BORDER, MA_CYAN, MA_DIM, MA_GREEN, MA_KEY, MA_MUTED, MA_PURPLE, MA_RED,
    MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::tiny_badge;
use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Vec2};
use uuid::Uuid;

pub enum SettingsAction {
    SaveArtNet(ArtNetConfig),
    TestArtNet,
    UpdateFixture(FixtureConfig),
    AddFixture(FixtureConfig),
    DeleteFixture(String),
    SaveGdtfProfile(GdtfFixtureDefinition),
    DeleteGdtfProfile(String),
    GdtfShareLogin { user: String, password: String },
    GdtfShareLogout,
    GdtfShareRefreshList,
    GdtfShareImport { rid: i64 },
    SaveProject,
    SaveProjectAs { name: String },
    NewProject { name: String },
    OpenProject(String),
    DeleteProject(String),
}

pub struct SettingsFormState {
    pub artnet_draft: ArtNetConfig,
    pub initialized: bool,
    pub new_project_name: String,
    pub sub_tab: SettingsSubTab,
    // Fixture editor draft
    pub editing_fixture: Option<FixtureConfig>,
    pub creating_fixture: bool,
    // GDTF Library editor draft
    pub editing_gdtf: Option<GdtfFixtureDefinition>,
    pub editing_gdtf_mode_idx: usize,
    // GDTF Share browser state
    pub share_user: String,
    pub share_pass: String,
    pub share_query: String,
    pub share_logged_in: bool,
    pub share_username: Option<String>,
    pub share_busy: bool,
    pub share_status_msg: Option<(String, bool)>,
    pub share_results: Vec<GdtfShareItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSubTab {
    ArtNetAndDmx,
    Patch,
    GdtfLibrary,
    GdtfShare,
    Projects,
}

const GDTF_ATTRIBUTES: [&str; 24] = [
    "Dimmer",
    "ColorAdd_R",
    "ColorAdd_G",
    "ColorAdd_B",
    "ColorAdd_W",
    "ColorAdd_A",
    "ColorAdd_UV",
    "ColorMacro1",
    "ColorMacro1Rate",
    "Shutter1",
    "Shutter1Strobe",
    "Pan",
    "Tilt",
    "Zoom",
    "Iris",
    "Focus1",
    "Frost1",
    "Gobo1",
    "Gobo1Pos",
    "Gobo1WheelSpin",
    "Prism1",
    "Prism1Pos",
    "Control1",
    "NoFeature",
];

const GDTF_CATEGORIES: [&str; 8] = [
    "par",
    "moving-head",
    "wash",
    "beam",
    "spot",
    "strobe",
    "bar",
    "other",
];

const STAGE_POSITIONS: [&str; 5] = [
    "left-lateral",
    "left-inner",
    "center",
    "right-inner",
    "right-lateral",
];

impl Default for SettingsFormState {
    fn default() -> Self {
        Self {
            artnet_draft: ArtNetConfig::default(),
            initialized: false,
            new_project_name: String::new(),
            sub_tab: SettingsSubTab::ArtNetAndDmx,
            editing_fixture: None,
            creating_fixture: false,
            editing_gdtf: None,
            editing_gdtf_mode_idx: 0,
            share_user: String::new(),
            share_pass: String::new(),
            share_query: String::new(),
            share_logged_in: false,
            share_username: None,
            share_busy: false,
            share_status_msg: None,
            share_results: Vec::new(),
        }
    }
}

fn new_blank_gdtf_channel(offset: u16, attr: &str) -> GdtfDmxChannel {
    GdtfDmxChannel {
        id: format!("ch-{}-{}", offset, &Uuid::new_v4().to_string()[..4]),
        offset,
        fine_offset: None,
        ultra_offset: None,
        name: attr.to_string(),
        geometry: "Beam".to_string(),
        default_value: 0,
        highlight_value: if attr == "Dimmer" { 255 } else { 0 },
        logical_channels: vec![GdtfLogicalChannel {
            id: format!("lc-{}", &Uuid::new_v4().to_string()[..6]),
            attribute: attr.to_string(),
            snap: None,
            master: if attr == "Dimmer" { Some("Grand".to_string()) } else { None },
            mib_fade: None,
            channel_functions: vec![GdtfChannelFunction {
                id: format!("cf-{}", &Uuid::new_v4().to_string()[..6]),
                name: attr.to_string(),
                attribute: attr.to_string(),
                dmx_from: 0,
                dmx_to: 255,
                physical_from: 0.0,
                physical_to: 1.0,
                wheel_name: None,
                channel_sets: Vec::new(),
            }],
        }],
    }
}

fn new_blank_gdtf_profile() -> GdtfFixtureDefinition {
    let now = now_ms();
    GdtfFixtureDefinition {
        id: format!("gdtf-custom-{now}"),
        fixture_type_id: Uuid::new_v4().to_string(),
        name: "Nuevo Perfil GDTF".to_string(),
        short_name: "NEW GDTF".to_string(),
        manufacturer: "Custom".to_string(),
        description: String::new(),
        category: "moving-head".to_string(),
        source: "custom".to_string(),
        revision: Some("1.0".to_string()),
        gdtf_version: "1.2".to_string(),
        physical: GdtfPhysical {
            weight_kg: 4.5,
            power_w: 150.0,
            luminous_flux_lm: 5000.0,
            width_mm: 240.0,
            height_mm: 320.0,
            depth_mm: 200.0,
            beam_angle_deg: 25.0,
            pan_range_deg: 540.0,
            tilt_range_deg: 270.0,
        },
        wheels: Vec::new(),
        modes: vec![GdtfDmxMode {
            id: format!("mode-{}", &Uuid::new_v4().to_string()[..6]),
            name: "Standard".to_string(),
            description: None,
            channels: vec![
                new_blank_gdtf_channel(1, "Dimmer"),
                new_blank_gdtf_channel(2, "ColorAdd_R"),
                new_blank_gdtf_channel(3, "ColorAdd_G"),
                new_blank_gdtf_channel(4, "ColorAdd_B"),
            ],
        }],
        created_at: now,
        updated_at: now,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_settings_view(
    ui: &mut egui::Ui,
    brand: &BrandAssets,
    form: &mut SettingsFormState,
    artnet_status: &ArtNetStatus,
    dmx_buffer: &[u8; DMX_UNIVERSE_SIZE],
    fixtures: &[FixtureConfig],
    library: &[GdtfFixtureDefinition],
    projects: &[ProjectSummary],
    active_project_id: Option<&str>,
    active_project_name: &str,
) -> Option<SettingsAction> {
    if !form.initialized {
        form.artnet_draft = artnet_status.config.clone();
        form.initialized = true;
    }

    let mut action = None;

    // ── DESKONTROLLED STAGES Brand Banner ──
    let banner = egui::Frame::new()
        .fill(MA_VOID)
        .stroke(Stroke::new(1.0_f32, MA_BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                brand.show_stacked(ui, 82.0, 78.0);
                ui.vertical(|ui| {
                    draw_ds_hero_title(ui, 20.0);
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new("Art-Net 4 DMX  ·  Wolfmix W1 FX  ·  CueLists  ·  Faders MA3  ·  GDTF Share")
                            .size(11.0)
                            .color(MA_MUTED),
                    );
                });
            });
        });
    let brect = banner.response.rect;
    draw_neon_brand_line(
        ui.painter(),
        brect.left() + 1.0,
        brect.right() - 1.0,
        brect.bottom() - 2.0,
        2.0,
    );
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut form.sub_tab, SettingsSubTab::ArtNetAndDmx, "Art-Net & DMX 512");
        ui.selectable_value(&mut form.sub_tab, SettingsSubTab::Patch, "Patch / Focos");
        ui.selectable_value(&mut form.sub_tab, SettingsSubTab::GdtfLibrary, "Biblioteca GDTF");
        ui.selectable_value(&mut form.sub_tab, SettingsSubTab::GdtfShare, "gdtf-share.com");
        ui.selectable_value(&mut form.sub_tab, SettingsSubTab::Projects, "Proyectos (.edmx.json)");
    });
    ui.separator();

    match form.sub_tab {
        SettingsSubTab::ArtNetAndDmx => {
            ui.columns(2, |cols| {
                // Art-Net config panel
                panel_frame().show(&mut cols[0], |ui| {
                    ui.heading(egui::RichText::new("Salida Art-Net 4 UDP").size(14.5).color(MA_YELLOW));
                    ui.separator();

                    egui::Grid::new("artnet_cfg_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Salida activa:");
                            ui.checkbox(&mut form.artnet_draft.enabled, "Emitir paquetes ArtDmx");
                            ui.end_row();

                            ui.label("Keepalive (1 Hz):");
                            ui.checkbox(&mut form.artnet_draft.keepalive, "Mantener enlace DMX");
                            ui.end_row();

                            ui.label("Interfaz de red:");
                            egui::ComboBox::from_id_salt("nic_select")
                                .selected_text(&form.artnet_draft.interface_ip)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut form.artnet_draft.interface_ip,
                                        "0.0.0.0".to_string(),
                                        "Automática (0.0.0.0)",
                                    );
                                    for iface in &artnet_status.interfaces {
                                        ui.selectable_value(
                                            &mut form.artnet_draft.interface_ip,
                                            iface.address.clone(),
                                            format!("{} ({})", iface.name, iface.address),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("IP destino:");
                            ui.text_edit_singleline(&mut form.artnet_draft.target_ip);
                            ui.end_row();

                            ui.label("Puerto UDP:");
                            let mut p = form.artnet_draft.port as u32;
                            if ui.add(egui::DragValue::new(&mut p).range(1..=65535)).changed() {
                                form.artnet_draft.port = p as u16;
                            }
                            ui.end_row();

                            ui.label("Universo:");
                            let mut u = form.artnet_draft.universe as u32;
                            if ui.add(egui::DragValue::new(&mut u).range(0..=32767)).changed() {
                                form.artnet_draft.universe = u as u16;
                            }
                            ui.end_row();
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Aplicar Art-Net")
                                        .color(Color32::BLACK)
                                        .strong(),
                                )
                                .fill(MA_YELLOW),
                            )
                            .clicked()
                        {
                            action = Some(SettingsAction::SaveArtNet(form.artnet_draft.clone()));
                        }
                        if ui.button("Enviar trama de prueba").clicked() {
                            action = Some(SettingsAction::TestArtNet);
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "Modo: {} · Paquetes: {} · Seq: {}",
                            artnet_status.last_mode.to_uppercase(),
                            artnet_status.packets_sent,
                            artnet_status.sequence
                        ))
                        .monospace()
                        .size(11.5)
                        .color(if artnet_status.last_mode == "live" {
                            MA_GREEN
                        } else {
                            MA_MUTED
                        }),
                    );
                    if let Some(ref err) = artnet_status.last_error {
                        ui.label(
                            egui::RichText::new(format!("Error: {err}"))
                                .color(MA_RED)
                                .size(11.0),
                        );
                    }

                    if !artnet_status.lan_urls.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Sincronización móvil Wi-Fi ({} clientes):",
                                artnet_status.connected_clients
                            ))
                            .size(11.5)
                            .strong(),
                        );
                        for url in &artnet_status.lan_urls {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(url)
                                        .monospace()
                                        .color(MA_CYAN)
                                        .size(11.0),
                                );
                                if ui.small_button("Copiar").clicked() {
                                    ui.ctx().copy_text(url.clone());
                                }
                            });
                        }
                    }
                });

                // Live 32x16 DMX 512 Heatmap Matrix
                panel_frame().show(&mut cols[1], |ui| {
                    ui.heading(egui::RichText::new("Matriz DMX 512 en Vivo").size(14.5).color(MA_CYAN));
                    ui.label(
                        egui::RichText::new("Pasa el ratón por cualquier celda para inspeccionar el canal.")
                            .size(11.0)
                            .color(MA_MUTED),
                    );
                    ui.separator();

                    let cols_n = 32usize;
                    let rows_n = 16usize;
                    let avail_w = ui.available_width().max(260.0);
                    let cell = (avail_w / cols_n as f32).clamp(8.0, 22.0);
                    let mat_size = Vec2::new(cell * cols_n as f32, cell * rows_n as f32);
                    let (rect, resp) = ui.allocate_exact_size(mat_size, Sense::hover());

                    let painter = ui.painter_at(rect);
                    painter.rect(
                        rect,
                        CornerRadius::same(4),
                        MA_VOID,
                        Stroke::new(1.0_f32, MA_BORDER),
                        StrokeKind::Inside,
                    );

                    for r in 0..rows_n {
                        for c in 0..cols_n {
                            let idx = r * cols_n + c;
                            let val = dmx_buffer[idx];
                            let x = rect.left() + c as f32 * cell;
                            let y = rect.top() + r as f32 * cell;
                            let cr = Rect::from_min_size(
                                egui::pos2(x + 1.0, y + 1.0),
                                Vec2::splat(cell - 2.0),
                            );
                            let col = if val == 0 {
                                Color32::from_rgb(0x1B, 0x1B, 0x1E)
                            } else {
                                let t = val as f32 / 255.0;
                                Color32::from_rgb(
                                    (38.0 + t * 206.0) as u8,
                                    (120.0 + t * 75.0) as u8,
                                    (220.0 - t * 180.0) as u8,
                                )
                            };
                            painter.rect_filled(cr, CornerRadius::same(1), col);
                        }
                    }

                    if let Some(hp) = resp.hover_pos() {
                        let hc = (((hp.x - rect.left()) / cell) as usize).min(cols_n - 1);
                        let hr = (((hp.y - rect.top()) / cell) as usize).min(rows_n - 1);
                        let ch_idx = hr * cols_n + hc;
                        let val = dmx_buffer[ch_idx];
                        let ch_num = ch_idx + 1;
                        let pct = (val as f32 / 255.0 * 100.0).round() as i32;
                        resp.on_hover_text(format!("CH {ch_num:03} = {val} ({pct}%)"));
                    }
                });
            });
        }

        // ── PATCH / FIXTURES (Create, Full Edit with GDTF Profile & Mode, Delete) ──
        SettingsSubTab::Patch => {
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(egui::RichText::new("Patch de Focos").size(14.5).color(MA_YELLOW));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("+ Nuevo foco")
                                        .color(Color32::BLACK)
                                        .strong(),
                                )
                                .fill(MA_YELLOW),
                            )
                            .clicked()
                        {
                            let next_num = fixtures.iter().map(|f| f.number).max().unwrap_or(0) + 1;
                            let next_addr = (fixtures
                                .iter()
                                .map(|f| f.start_address + 8)
                                .max()
                                .unwrap_or(1))
                            .min(504);
                            let default_def = library.first();
                            form.editing_fixture = Some(FixtureConfig {
                                id: format!("fix-{}", now_ms()),
                                number: next_num,
                                name: format!("Fixture {next_num}"),
                                short_name: format!("F{next_num}"),
                                zone_label: "Escenario".to_string(),
                                position: "center".to_string(),
                                start_address: next_addr,
                                universe: Some(artnet_status.config.universe),
                                fixture_def_id: default_def.map(|d| d.id.clone()),
                                mode_id: default_def
                                    .and_then(|d| d.modes.first())
                                    .map(|m| m.id.clone()),
                                stage_pos: None,
                            });
                            form.creating_fixture = true;
                        }
                    });
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("patch_list_scroll")
                    .max_height(if form.editing_fixture.is_some() { 260.0 } else { 480.0 })
                    .show(ui, |ui| {
                        egui::Grid::new("patch_grid")
                            .striped(true)
                            .num_columns(7)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("#").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Nombre").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Perfil GDTF").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Modo").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("DMX").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Univ.").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Acciones").color(MA_MUTED).strong());
                                ui.end_row();

                                for f in fixtures {
                                    ui.label(egui::RichText::new(format!("{}", f.number)).monospace());
                                    ui.label(egui::RichText::new(&f.name).strong().color(MA_TEXT));
                                    let def_opt = f
                                        .fixture_def_id
                                        .as_deref()
                                        .and_then(|id| library.iter().find(|d| d.id == id));
                                    let def_name = def_opt
                                        .map(|d| d.name.as_str())
                                        .unwrap_or("Genérico 8CH");
                                    ui.label(egui::RichText::new(def_name).color(MA_CYAN).size(11.0));
                                    let mode_name = def_opt
                                        .and_then(|d| {
                                            f.mode_id
                                                .as_deref()
                                                .and_then(|mid| d.modes.iter().find(|m| m.id == mid))
                                                .or_else(|| d.modes.first())
                                        })
                                        .map(|m| format!("{} ({}ch)", m.name, m.channels.len()))
                                        .unwrap_or_else(|| "-".to_string());
                                    ui.label(egui::RichText::new(mode_name).monospace().size(10.5).color(MA_MUTED));
                                    ui.label(egui::RichText::new(format!("{}", f.start_address)).monospace());
                                    ui.label(egui::RichText::new(format!("{}", f.universe.unwrap_or(0))).monospace());
                                    ui.horizontal(|ui| {
                                        if ui
                                            .small_button(egui::RichText::new("Editar").color(MA_CYAN))
                                            .clicked()
                                        {
                                            form.editing_fixture = Some(f.clone());
                                            form.creating_fixture = false;
                                        }
                                        if fixtures.len() > 1
                                            && ui
                                                .small_button(egui::RichText::new("X").color(MA_RED))
                                                .clicked()
                                        {
                                            action = Some(SettingsAction::DeleteFixture(f.id.clone()));
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });

                // Inline detailed Fixture Creator / Editor
                if let Some(ref mut draft) = form.editing_fixture.clone() {
                    ui.add_space(8.0);
                    let mut close_editor = false;
                    let mut save_editor = false;
                    egui::Frame::new()
                        .fill(MA_VOID)
                        .stroke(Stroke::new(1.2_f32, MA_CYAN))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            let hdr = if form.creating_fixture {
                                "CREAR NUEVO FOCO / FIXTURE"
                            } else {
                                "EDITAR FOCO / FIXTURE"
                            };
                            ui.label(egui::RichText::new(hdr).strong().color(MA_CYAN).size(12.0));
                            ui.separator();

                            egui::Grid::new("fixture_editor_grid")
                                .num_columns(4)
                                .spacing([10.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Nombre:");
                                    ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(170.0));
                                    ui.label("Corto:");
                                    ui.add(egui::TextEdit::singleline(&mut draft.short_name).desired_width(80.0));
                                    ui.end_row();

                                    ui.label("Número #:");
                                    ui.add(egui::DragValue::new(&mut draft.number).range(1..=999));
                                    ui.label("Zona:");
                                    ui.add(egui::TextEdit::singleline(&mut draft.zone_label).desired_width(140.0));
                                    ui.end_row();

                                    ui.label("Dirección DMX:");
                                    let mut addr = draft.start_address as u32;
                                    if ui.add(egui::DragValue::new(&mut addr).range(1..=512)).changed() {
                                        draft.start_address = addr as u16;
                                    }
                                    ui.label("Universo:");
                                    let mut uni = draft.universe.unwrap_or(0) as u32;
                                    if ui.add(egui::DragValue::new(&mut uni).range(0..=32767)).changed() {
                                        draft.universe = Some(uni as u16);
                                    }
                                    ui.end_row();

                                    ui.label("Perfil GDTF:");
                                    let def_sel_name = draft
                                        .fixture_def_id
                                        .as_deref()
                                        .and_then(|id| library.iter().find(|d| d.id == id))
                                        .map(|d| d.name.as_str())
                                        .unwrap_or("Seleccionar...");
                                    egui::ComboBox::from_id_salt("fix_ed_def")
                                        .width(200.0)
                                        .selected_text(def_sel_name)
                                        .show_ui(ui, |ui| {
                                            for def in library {
                                                let sel = draft.fixture_def_id.as_deref() == Some(def.id.as_str());
                                                if ui
                                                    .selectable_label(sel, format!("{} · {}", def.manufacturer, def.name))
                                                    .clicked()
                                                {
                                                    draft.fixture_def_id = Some(def.id.clone());
                                                    draft.mode_id = def.modes.first().map(|m| m.id.clone());
                                                }
                                            }
                                        });

                                    ui.label("Modo DMX:");
                                    let modes_opt = draft
                                        .fixture_def_id
                                        .as_deref()
                                        .and_then(|id| library.iter().find(|d| d.id == id))
                                        .map(|d| d.modes.as_slice());
                                    let cur_mode_lbl = modes_opt
                                        .and_then(|ms| {
                                            draft
                                                .mode_id
                                                .as_deref()
                                                .and_then(|mid| ms.iter().find(|m| m.id == mid))
                                                .or_else(|| ms.first())
                                        })
                                        .map(|m| format!("{} ({}ch)", m.name, m.channels.len()))
                                        .unwrap_or_else(|| "-".to_string());
                                    egui::ComboBox::from_id_salt("fix_ed_mode")
                                        .width(150.0)
                                        .selected_text(cur_mode_lbl)
                                        .show_ui(ui, |ui| {
                                            if let Some(ms) = modes_opt {
                                                for m in ms {
                                                    let sel = draft.mode_id.as_deref() == Some(m.id.as_str());
                                                    if ui
                                                        .selectable_label(sel, format!("{} ({}ch)", m.name, m.channels.len()))
                                                        .clicked()
                                                    {
                                                        draft.mode_id = Some(m.id.clone());
                                                    }
                                                }
                                            }
                                        });
                                    ui.end_row();

                                    ui.label("Posición rig:");
                                    egui::ComboBox::from_id_salt("fix_ed_pos")
                                        .width(140.0)
                                        .selected_text(&draft.position)
                                        .show_ui(ui, |ui| {
                                            for p in STAGE_POSITIONS {
                                                if ui.selectable_label(draft.position == p, p).clicked() {
                                                    draft.position = p.to_string();
                                                }
                                            }
                                        });
                                    ui.label("");
                                    ui.label("");
                                    ui.end_row();
                                });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(if form.creating_fixture {
                                                "Crear Foco"
                                            } else {
                                                "Guardar Cambios"
                                            })
                                            .color(Color32::BLACK)
                                            .strong(),
                                        )
                                        .fill(MA_GREEN),
                                    )
                                    .clicked()
                                {
                                    save_editor = true;
                                }
                                if ui.button("Cancelar").clicked() {
                                    close_editor = true;
                                }
                            });
                        });
                    if save_editor {
                        action = Some(if form.creating_fixture {
                            SettingsAction::AddFixture(draft.clone())
                        } else {
                            SettingsAction::UpdateFixture(draft.clone())
                        });
                        form.editing_fixture = None;
                        form.creating_fixture = false;
                    } else if close_editor {
                        form.editing_fixture = None;
                        form.creating_fixture = false;
                    } else {
                        form.editing_fixture = Some(draft.clone());
                    }
                }
            });
        }

        // ── FULL GDTF PROFILE LIBRARY EDITOR ──
        SettingsSubTab::GdtfLibrary => {
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("Biblioteca de Perfiles GDTF")
                            .size(14.5)
                            .color(MA_YELLOW),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("+ Nuevo perfil GDTF")
                                        .color(Color32::BLACK)
                                        .strong(),
                                )
                                .fill(MA_YELLOW),
                            )
                            .clicked()
                        {
                            form.editing_gdtf = Some(new_blank_gdtf_profile());
                            form.editing_gdtf_mode_idx = 0;
                        }
                    });
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("gdtf_lib_list")
                    .max_height(if form.editing_gdtf.is_some() { 160.0 } else { 420.0 })
                    .show(ui, |ui| {
                        egui::Grid::new("gdtf_lib_grid")
                            .striped(true)
                            .num_columns(6)
                            .spacing([10.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Fabricante").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Modelo").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Categoría").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Modos").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Origen").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Acciones").color(MA_MUTED).strong());
                                ui.end_row();

                                for def in library {
                                    ui.label(&def.manufacturer);
                                    ui.label(egui::RichText::new(&def.name).strong().color(MA_TEXT));
                                    ui.label(egui::RichText::new(&def.category).size(10.5).color(MA_CYAN));
                                    let ch_sum = def
                                        .modes
                                        .first()
                                        .map(|m| m.channels.len())
                                        .unwrap_or(0);
                                    ui.label(
                                        egui::RichText::new(format!("{} ({}ch)", def.modes.len(), ch_sum))
                                            .monospace()
                                            .size(10.5),
                                    );
                                    let src_col = match def.source.as_str() {
                                        "gdtf-share" => MA_GREEN,
                                        "custom" => MA_PURPLE,
                                        _ => MA_DIM,
                                    };
                                    tiny_badge(ui, &def.source, src_col);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .small_button(egui::RichText::new("Editar").color(MA_CYAN))
                                            .clicked()
                                        {
                                            form.editing_gdtf = Some(def.clone());
                                            form.editing_gdtf_mode_idx = 0;
                                        }
                                        if def.source != "builtin"
                                            && ui
                                                .small_button(egui::RichText::new("X").color(MA_RED))
                                                .clicked()
                                        {
                                            action = Some(SettingsAction::DeleteGdtfProfile(def.id.clone()));
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });

                // Complete GDTF Specification Editor
                if let Some(mut def) = form.editing_gdtf.clone() {
                    ui.add_space(8.0);
                    let mut save_def = false;
                    let mut close_def = false;
                    egui::Frame::new()
                        .fill(MA_VOID)
                        .stroke(Stroke::new(1.2_f32, MA_PURPLE))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("EDITOR GDTF — {}", def.name))
                                        .strong()
                                        .color(MA_PURPLE)
                                        .size(12.5),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Cerrar").clicked() {
                                        close_def = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Guardar Perfil GDTF")
                                                    .color(Color32::BLACK)
                                                    .strong(),
                                            )
                                            .fill(MA_GREEN),
                                        )
                                        .clicked()
                                    {
                                        save_def = true;
                                    }
                                });
                            });
                            ui.separator();

                            egui::ScrollArea::vertical()
                                .id_salt("gdtf_editor_body")
                                .max_height(330.0)
                                .show(ui, |ui| {
                                    // Metadata
                                    egui::Grid::new("gdtf_meta_grid")
                                        .num_columns(4)
                                        .spacing([10.0, 5.0])
                                        .show(ui, |ui| {
                                            ui.label("Nombre:");
                                            ui.add(egui::TextEdit::singleline(&mut def.name).desired_width(180.0));
                                            ui.label("Nombre corto:");
                                            ui.add(egui::TextEdit::singleline(&mut def.short_name).desired_width(100.0));
                                            ui.end_row();

                                            ui.label("Fabricante:");
                                            ui.add(egui::TextEdit::singleline(&mut def.manufacturer).desired_width(160.0));
                                            ui.label("Categoría:");
                                            egui::ComboBox::from_id_salt("gdtf_ed_cat")
                                                .selected_text(&def.category)
                                                .show_ui(ui, |ui| {
                                                    for c in GDTF_CATEGORIES {
                                                        if ui.selectable_label(def.category == c, c).clicked() {
                                                            def.category = c.to_string();
                                                        }
                                                    }
                                                });
                                            ui.end_row();

                                            ui.label("Versión GDTF:");
                                            ui.add(egui::TextEdit::singleline(&mut def.gdtf_version).desired_width(60.0));
                                            ui.label("Descripción:");
                                            ui.add(egui::TextEdit::singleline(&mut def.description).desired_width(220.0));
                                            ui.end_row();
                                        });

                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new("ESPECIFICACIONES FÍSICAS")
                                            .size(10.0)
                                            .strong()
                                            .color(MA_MUTED),
                                    );
                                    egui::Grid::new("gdtf_phys_grid")
                                        .num_columns(6)
                                        .spacing([8.0, 4.0])
                                        .show(ui, |ui| {
                                            ui.label("Peso (kg):");
                                            ui.add(egui::DragValue::new(&mut def.physical.weight_kg).speed(0.1));
                                            ui.label("Potencia (W):");
                                            ui.add(egui::DragValue::new(&mut def.physical.power_w).speed(1.0));
                                            ui.label("Flujo (lm):");
                                            ui.add(egui::DragValue::new(&mut def.physical.luminous_flux_lm).speed(50.0));
                                            ui.end_row();

                                            ui.label("Ancho (mm):");
                                            ui.add(egui::DragValue::new(&mut def.physical.width_mm).speed(1.0));
                                            ui.label("Alto (mm):");
                                            ui.add(egui::DragValue::new(&mut def.physical.height_mm).speed(1.0));
                                            ui.label("Fondo (mm):");
                                            ui.add(egui::DragValue::new(&mut def.physical.depth_mm).speed(1.0));
                                            ui.end_row();

                                            ui.label("Beam (°):");
                                            ui.add(egui::DragValue::new(&mut def.physical.beam_angle_deg).range(0.0..=180.0));
                                            ui.label("Pan (°):");
                                            ui.add(egui::DragValue::new(&mut def.physical.pan_range_deg).range(0.0..=720.0));
                                            ui.label("Tilt (°):");
                                            ui.add(egui::DragValue::new(&mut def.physical.tilt_range_deg).range(0.0..=540.0));
                                            ui.end_row();
                                        });

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("MODOS DMX Y CANALES")
                                                .size(10.0)
                                                .strong()
                                                .color(MA_MUTED),
                                        );
                                        if ui.small_button("+ Modo DMX").clicked() {
                                            let mnum = def.modes.len() + 1;
                                            def.modes.push(GdtfDmxMode {
                                                id: format!("mode-{}", &Uuid::new_v4().to_string()[..6]),
                                                name: format!("Mode {mnum}"),
                                                description: None,
                                                channels: vec![new_blank_gdtf_channel(1, "Dimmer")],
                                            });
                                            form.editing_gdtf_mode_idx = def.modes.len() - 1;
                                        }
                                    });

                                    if def.modes.is_empty() {
                                        def.modes.push(GdtfDmxMode {
                                            id: format!("mode-{}", &Uuid::new_v4().to_string()[..6]),
                                            name: "Standard".to_string(),
                                            description: None,
                                            channels: Vec::new(),
                                        });
                                    }
                                    if form.editing_gdtf_mode_idx >= def.modes.len() {
                                        form.editing_gdtf_mode_idx = 0;
                                    }

                                    ui.horizontal_wrapped(|ui| {
                                        for (mi, m) in def.modes.iter().enumerate() {
                                            let sel = mi == form.editing_gdtf_mode_idx;
                                            let lbl = format!("{} ({}ch)", m.name, m.channels.len());
                                            if ui.selectable_label(sel, lbl).clicked() {
                                                form.editing_gdtf_mode_idx = mi;
                                            }
                                        }
                                    });

                                    let mode_idx = form.editing_gdtf_mode_idx;
                                    let can_rm_mode = def.modes.len() > 1;
                                    let mut rm_mode = false;
                                    if let Some(mode) = def.modes.get_mut(mode_idx) {
                                        ui.horizontal(|ui| {
                                            ui.label("Nombre modo:");
                                            ui.add(egui::TextEdit::singleline(&mut mode.name).desired_width(140.0));
                                            if ui.small_button("+ Añadir canal").clicked() {
                                                let next_off = mode
                                                    .channels
                                                    .iter()
                                                    .map(|c| c.offset)
                                                    .max()
                                                    .unwrap_or(0)
                                                    + 1;
                                                mode.channels.push(new_blank_gdtf_channel(next_off, "NoFeature"));
                                            }
                                            if can_rm_mode
                                                && ui
                                                    .small_button(egui::RichText::new("Eliminar modo").color(MA_RED))
                                                    .clicked()
                                            {
                                                rm_mode = true;
                                            }
                                        });

                                        let mut rm_ch: Option<usize> = None;
                                        egui::Grid::new(format!("gdtf_ch_grid_{mode_idx}"))
                                            .striped(true)
                                            .num_columns(7)
                                            .spacing([6.0, 4.0])
                                            .show(ui, |ui| {
                                                ui.label(egui::RichText::new("Off").size(10.0).color(MA_MUTED));
                                                ui.label(egui::RichText::new("Fine").size(10.0).color(MA_MUTED));
                                                ui.label(egui::RichText::new("Nombre").size(10.0).color(MA_MUTED));
                                                ui.label(egui::RichText::new("Atributo GDTF").size(10.0).color(MA_MUTED));
                                                ui.label(egui::RichText::new("Def").size(10.0).color(MA_MUTED));
                                                ui.label(egui::RichText::new("HL").size(10.0).color(MA_MUTED));
                                                ui.label("");
                                                ui.end_row();

                                                for (ci, ch) in mode.channels.iter_mut().enumerate() {
                                                    let mut off_v = ch.offset as u32;
                                                    if ui.add(egui::DragValue::new(&mut off_v).range(1..=512)).changed() {
                                                        ch.offset = off_v as u16;
                                                    }
                                                    let mut fine_v = ch.fine_offset.unwrap_or(0) as u32;
                                                    if ui
                                                        .add(egui::DragValue::new(&mut fine_v).range(0..=512))
                                                        .on_hover_text("0 = 8-bit")
                                                        .changed()
                                                    {
                                                        ch.fine_offset = if fine_v == 0 {
                                                            None
                                                        } else {
                                                            Some(fine_v as u16)
                                                        };
                                                    }
                                                    ui.add(egui::TextEdit::singleline(&mut ch.name).desired_width(110.0));
                                                    let cur_attr = ch
                                                        .logical_channels
                                                        .first()
                                                        .map(|l| l.attribute.clone())
                                                        .unwrap_or_else(|| "NoFeature".to_string());
                                                    let mut chosen_attr = cur_attr.clone();
                                                    egui::ComboBox::from_id_salt(format!("gdtf_attr_{mode_idx}_{ci}"))
                                                        .width(126.0)
                                                        .selected_text(&cur_attr)
                                                        .show_ui(ui, |ui| {
                                                            for a in GDTF_ATTRIBUTES {
                                                                if ui.selectable_label(cur_attr == a, a).clicked() {
                                                                    chosen_attr = a.to_string();
                                                                }
                                                            }
                                                        });
                                                    if chosen_attr != cur_attr {
                                                        if let Some(lc) = ch.logical_channels.first_mut() {
                                                            lc.attribute = chosen_attr.clone();
                                                            if let Some(cf) = lc.channel_functions.first_mut() {
                                                                cf.attribute = chosen_attr.clone();
                                                            }
                                                        } else {
                                                            ch.logical_channels.push(GdtfLogicalChannel {
                                                                id: format!("lc-{}", &Uuid::new_v4().to_string()[..6]),
                                                                attribute: chosen_attr.clone(),
                                                                snap: None,
                                                                master: None,
                                                                mib_fade: None,
                                                                channel_functions: Vec::new(),
                                                            });
                                                        }
                                                    }
                                                    ui.add(egui::DragValue::new(&mut ch.default_value).range(0..=255));
                                                    ui.add(egui::DragValue::new(&mut ch.highlight_value).range(0..=255));
                                                    if ui.small_button(egui::RichText::new("X").color(MA_RED)).clicked() {
                                                        rm_ch = Some(ci);
                                                    }
                                                    ui.end_row();
                                                }
                                            });
                                        if let Some(ri) = rm_ch {
                                            mode.channels.remove(ri);
                                        }
                                    }
                                    if rm_mode {
                                        def.modes.remove(mode_idx);
                                        form.editing_gdtf_mode_idx = 0;
                                    }
                                });
                        });

                    if save_def {
                        def.updated_at = now_ms();
                        if def.source == "builtin" {
                            def.id = format!("gdtf-custom-{}", now_ms());
                            def.source = "custom".to_string();
                        }
                        action = Some(SettingsAction::SaveGdtfProfile(def));
                        form.editing_gdtf = None;
                    } else if close_def {
                        form.editing_gdtf = None;
                    } else {
                        form.editing_gdtf = Some(def);
                    }
                }
            });
        }

        // ── REAL GDTF-SHARE.COM ONLINE CATALOG & IMPORTER ──
        SettingsSubTab::GdtfShare => {
            panel_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("Catálogo Online gdtf-share.com")
                            .size(14.5)
                            .color(MA_CYAN),
                    );
                    if form.share_logged_in {
                        let lbl = format!(
                            "Conectado: {}",
                            form.share_username.as_deref().unwrap_or("usuario")
                        );
                        tiny_badge(ui, &lbl, MA_GREEN);
                    } else {
                        tiny_badge(ui, "Sin sesión", MA_DIM);
                    }
                });
                ui.separator();

                if !form.share_logged_in {
                    ui.label(
                        egui::RichText::new(
                            "Inicia sesión con tu cuenta gratuita de gdtf-share.com para buscar y descargar archivos .gdtf directamente en tu biblioteca.",
                        )
                        .size(11.0)
                        .color(MA_MUTED),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Usuario:");
                        ui.add(egui::TextEdit::singleline(&mut form.share_user).desired_width(170.0));
                        ui.label("Contraseña:");
                        ui.add(
                            egui::TextEdit::singleline(&mut form.share_pass)
                                .password(true)
                                .desired_width(160.0),
                        );
                        let can_login = !form.share_busy
                            && !form.share_user.trim().is_empty()
                            && !form.share_pass.is_empty();
                        if ui
                            .add_enabled(
                                can_login,
                                egui::Button::new(
                                    egui::RichText::new(if form.share_busy {
                                        "Conectando..."
                                    } else {
                                        "Iniciar sesión"
                                    })
                                    .color(Color32::BLACK)
                                    .strong(),
                                )
                                .fill(MA_CYAN),
                            )
                            .clicked()
                        {
                            action = Some(SettingsAction::GdtfShareLogin {
                                user: form.share_user.trim().to_string(),
                                password: form.share_pass.clone(),
                            });
                            form.share_pass.clear();
                        }
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Buscar:");
                        ui.add(
                            egui::TextEdit::singleline(&mut form.share_query)
                                .desired_width(240.0)
                                .hint_text("Ej. Chauvet, Robe, Sharpy, PAR..."),
                        );
                        if ui
                            .add_enabled(
                                !form.share_busy,
                                egui::Button::new(
                                    egui::RichText::new(if form.share_busy {
                                        "Cargando..."
                                    } else {
                                        "Actualizar catálogo"
                                    })
                                    .strong(),
                                )
                                .fill(MA_KEY),
                            )
                            .clicked()
                        {
                            action = Some(SettingsAction::GdtfShareRefreshList);
                        }
                        if ui.button("Cerrar sesión").clicked() {
                            action = Some(SettingsAction::GdtfShareLogout);
                        }
                    });
                }

                if let Some((ref msg, is_err)) = form.share_status_msg {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(msg)
                            .size(11.0)
                            .color(if is_err { MA_RED } else { MA_GREEN }),
                    );
                }

                if form.share_logged_in {
                    ui.add_space(6.0);
                    let q = form.share_query.trim().to_lowercase();
                    let matches: Vec<&GdtfShareItem> = form
                        .share_results
                        .iter()
                        .filter(|item| {
                            if q.is_empty() {
                                true
                            } else {
                                item.fixture.to_lowercase().contains(&q)
                                    || item.manufacturer.to_lowercase().contains(&q)
                            }
                        })
                        .take(80)
                        .collect();

                    ui.label(
                        egui::RichText::new(format!(
                            "Mostrando {} de {} fixtures disponibles (máx. 80 por búsqueda)",
                            matches.len(),
                            form.share_results.len()
                        ))
                        .size(10.5)
                        .color(MA_DIM),
                    );
                    ui.add_space(4.0);

                    egui::ScrollArea::vertical()
                        .id_salt("gdtf_share_table")
                        .max_height(360.0)
                        .show(ui, |ui| {
                            egui::Grid::new("gdtf_share_grid")
                                .striped(true)
                                .num_columns(5)
                                .spacing([10.0, 5.0])
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("Fabricante").color(MA_MUTED).strong());
                                    ui.label(egui::RichText::new("Fixture").color(MA_MUTED).strong());
                                    ui.label(egui::RichText::new("Modos").color(MA_MUTED).strong());
                                    ui.label(egui::RichText::new("Rev.").color(MA_MUTED).strong());
                                    ui.label("");
                                    ui.end_row();

                                    for item in matches {
                                        ui.label(&item.manufacturer);
                                        ui.label(egui::RichText::new(&item.fixture).strong().color(MA_TEXT));
                                        let modes_txt = if item.modes.is_empty() {
                                            "-".to_string()
                                        } else {
                                            item.modes
                                                .iter()
                                                .take(3)
                                                .map(|m| format!("{}ch", m.dmxfootprint))
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        };
                                        ui.label(egui::RichText::new(modes_txt).monospace().size(10.5).color(MA_MUTED));
                                        ui.label(egui::RichText::new(&item.revision).size(10.0).color(MA_DIM));
                                        if ui
                                            .add_enabled(
                                                !form.share_busy,
                                                egui::Button::new(
                                                    egui::RichText::new("Importar")
                                                        .size(10.5)
                                                        .color(Color32::BLACK)
                                                        .strong(),
                                                )
                                                .fill(MA_GREEN),
                                            )
                                            .clicked()
                                        {
                                            action = Some(SettingsAction::GdtfShareImport { rid: item.rid });
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                }
            });
        }

        SettingsSubTab::Projects => {
            panel_frame().show(ui, |ui| {
                ui.heading(
                    egui::RichText::new(format!("Proyecto activo: {active_project_name}"))
                        .size(14.5)
                        .color(MA_YELLOW),
                );
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Guardar cambios")
                                    .color(Color32::BLACK)
                                    .strong(),
                            )
                            .fill(MA_GREEN),
                        )
                        .clicked()
                    {
                        action = Some(SettingsAction::SaveProject);
                    }
                    ui.separator();
                    ui.label("Nombre:");
                    ui.add(
                        egui::TextEdit::singleline(&mut form.new_project_name)
                            .desired_width(200.0)
                            .hint_text("Ej. Gala Teatro..."),
                    );
                    if ui.button("Guardar como copia").clicked()
                        && !form.new_project_name.trim().is_empty()
                    {
                        action = Some(SettingsAction::SaveProjectAs {
                            name: form.new_project_name.trim().to_string(),
                        });
                        form.new_project_name.clear();
                    }
                    if ui.button("Nuevo proyecto").clicked() {
                        let name = if form.new_project_name.trim().is_empty() {
                            "Nuevo proyecto".to_string()
                        } else {
                            form.new_project_name.trim().to_string()
                        };
                        action = Some(SettingsAction::NewProject { name });
                        form.new_project_name.clear();
                    }
                });

                ui.add_space(8.0);
                ui.separator();

                if projects.is_empty() {
                    ui.label(egui::RichText::new("No hay proyectos guardados aún.").color(MA_DIM));
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("projects_grid")
                            .striped(true)
                            .num_columns(5)
                            .spacing([14.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Nombre").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Focos").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("Escenas").color(MA_MUTED).strong());
                                ui.label(egui::RichText::new("FX").color(MA_MUTED).strong());
                                ui.label("");
                                ui.end_row();

                                for p in projects {
                                    let is_cur = active_project_id == Some(p.id.as_str());
                                    ui.label(
                                        egui::RichText::new(&p.name)
                                            .strong()
                                            .color(if is_cur { MA_GREEN } else { MA_TEXT }),
                                    );
                                    ui.label(format!("{}", p.fixture_count));
                                    ui.label(format!("{}", p.scene_count));
                                    ui.label(format!("{}", p.fx_count));
                                    ui.horizontal(|ui| {
                                        if ui.button("Abrir").clicked() {
                                            action = Some(SettingsAction::OpenProject(p.id.clone()));
                                        }
                                        if ui
                                            .small_button(egui::RichText::new("X").color(MA_RED))
                                            .clicked()
                                        {
                                            action = Some(SettingsAction::DeleteProject(p.id.clone()));
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                }
            });
        }
    }

    action
}
