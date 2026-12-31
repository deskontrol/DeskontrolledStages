use crate::dmx::{resolve_fixture_gdtf, DMX_UNIVERSE_SIZE};
use crate::state::DmxTestOverride;
use crate::types::{now_ms, ArtNetStatus, FixtureConfig, GdtfFixtureDefinition};
use crate::ui::theme::{
    stages_font, DS_CYAN, MA_AMBER, MA_BORDER, MA_BORDER_STRONG, MA_CYAN, MA_DIM, MA_GREEN,
    MA_KEY, MA_KEY_HOVER, MA_MUTED, MA_PANEL, MA_RED, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::status_led;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Vec2,
};
use std::collections::BTreeSet;

pub enum DmxTestAction {
    /// Push full raw DMX override + sweep settings immediately to the Tokio engine.
    ApplyTestOutput(DmxTestOverride),
    /// Stop test override and restore live show DMX immediately.
    ExitTestMode,
    /// Navigate directly to F6 Patch / Net to adjust Art-Net IP or enable output.
    OpenNetworkSettings,
}

#[derive(Debug, Clone)]
pub struct DmxTestUiState {
    pub active: bool,
    pub universe: u16,
    pub universe_initialized: bool,
    pub channels: [u8; DMX_UNIVERSE_SIZE],
    pub bank_size: usize,
    pub bank_index: usize,
    pub jump_channel: u16,
    pub test_level: u8,
    pub button_momentary: bool,
    pub held_button_ch: Option<usize>,
    pub sweep_running: bool,
    pub sweep_start_ch: u16,
    pub sweep_end_ch: u16,
    pub sweep_interval_ms: u32,
    pub sweep_keep_previous: bool,
    pub sweep_loop: bool,
    pub sweep_follow_bank: bool,
    pub sweep_current_ch: Option<u16>,
    pub last_step_ms: i64,
}

impl Default for DmxTestUiState {
    fn default() -> Self {
        Self {
            active: false,
            universe: 0,
            universe_initialized: false,
            channels: [0u8; DMX_UNIVERSE_SIZE],
            bank_size: 32,
            bank_index: 0,
            jump_channel: 1,
            test_level: 255,
            button_momentary: false,
            held_button_ch: None,
            sweep_running: false,
            sweep_start_ch: 1,
            sweep_end_ch: 64,
            sweep_interval_ms: 350,
            sweep_keep_previous: false,
            sweep_loop: true,
            sweep_follow_bank: true,
            sweep_current_ch: None,
            last_step_ms: 0,
        }
    }
}

impl DmxTestUiState {
    pub fn sync_initial_universe(&mut self, default_universe: u16) {
        if !self.universe_initialized {
            self.universe = default_universe.min(32767);
            self.universe_initialized = true;
        }
    }

    pub fn to_override(&self) -> DmxTestOverride {
        DmxTestOverride {
            active: self.active,
            universe: self.universe,
            channels: self.channels,
            sweep_running: self.sweep_running,
            sweep_start_ch: self.sweep_start_ch,
            sweep_end_ch: self.sweep_end_ch,
            sweep_interval_ms: self.sweep_interval_ms,
            sweep_keep_previous: self.sweep_keep_previous,
            sweep_loop: self.sweep_loop,
            sweep_current_ch: self.sweep_current_ch,
            test_level: self.test_level,
            last_step_ms: self.last_step_ms,
        }
    }

    pub fn sync_from_override(&mut self, ov: &DmxTestOverride) {
        self.active = ov.active;
        self.channels = ov.channels;
        self.sweep_running = ov.sweep_running;
        self.sweep_current_ch = ov.sweep_current_ch;
        self.last_step_ms = ov.last_step_ms;
        if self.sweep_running && self.sweep_follow_bank {
            if let Some(ch) = ov.sweep_current_ch {
                self.ensure_bank_for_channel(ch);
            }
        }
    }

    pub fn normalized_sweep_range(&self) -> (u16, u16) {
        let a = self.sweep_start_ch.clamp(1, DMX_UNIVERSE_SIZE as u16);
        let b = self.sweep_end_ch.clamp(1, DMX_UNIVERSE_SIZE as u16);
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    }

    pub fn active_channel_count(&self) -> usize {
        self.channels.iter().filter(|&&v| v > 0).count()
    }

    pub fn ensure_bank_for_channel(&mut self, ch_1based: u16) {
        let idx = ch_1based.saturating_sub(1).min(511) as usize;
        let bs = self.bank_size.max(1);
        self.bank_index = idx / bs;
    }

    pub fn reset_all(&mut self) {
        self.channels = [0u8; DMX_UNIVERSE_SIZE];
        self.sweep_running = false;
        self.sweep_current_ch = None;
        self.held_button_ch = None;
    }

    pub fn start_sweep(&mut self, now: i64) {
        let (start, end) = self.normalized_sweep_range();
        self.active = true;
        self.sweep_running = true;
        self.last_step_ms = now;
        let ch = match self.sweep_current_ch {
            Some(c) if c >= start && c <= end => c,
            _ => start,
        };
        if !self.sweep_keep_previous {
            self.channels = [0u8; DMX_UNIVERSE_SIZE];
        }
        self.channels[(ch - 1) as usize] = self.test_level.max(1);
        self.sweep_current_ch = Some(ch);
        if self.sweep_follow_bank {
            self.ensure_bank_for_channel(ch);
        }
    }

    pub fn stop_sweep(&mut self) {
        self.sweep_running = false;
    }

    pub fn step_sweep_delta(&mut self, delta: i32, now: i64) -> bool {
        let (start, end) = self.normalized_sweep_range();
        let next_ch = match self.sweep_current_ch {
            Some(cur) if cur >= start && cur <= end => {
                let span = (end - start + 1) as i32;
                let rel = (cur - start) as i32;
                let next_rel = (rel + delta).rem_euclid(span);
                start + next_rel as u16
            }
            _ => {
                if delta >= 0 {
                    start
                } else {
                    end
                }
            }
        };
        self.active = true;
        if !self.sweep_keep_previous {
            if let Some(prev) = self.sweep_current_ch {
                if prev >= 1 && prev <= DMX_UNIVERSE_SIZE as u16 {
                    self.channels[(prev - 1) as usize] = 0;
                }
            }
        }
        self.channels[(next_ch - 1) as usize] = self.test_level.max(1);
        self.sweep_current_ch = Some(next_ch);
        self.last_step_ms = now;
        if self.sweep_follow_bank {
            self.ensure_bank_for_channel(next_ch);
        }
        true
    }

    /// Advances the automated DMX channel sweep. Returns `true` when channel output changed
    /// and a fresh Art-Net frame should be transmitted immediately.
    pub fn tick(&mut self, now: i64) -> bool {
        if !self.sweep_running {
            return false;
        }
        let interval = self.sweep_interval_ms.clamp(50, 10_000) as i64;
        if now.saturating_sub(self.last_step_ms) < interval {
            return false;
        }
        self.last_step_ms = now;
        let (start, end) = self.normalized_sweep_range();
        let prev_ch = self.sweep_current_ch;

        let next_ch = match prev_ch {
            Some(cur) if cur >= start && cur < end => cur + 1,
            Some(cur) if cur >= end => {
                if self.sweep_loop {
                    if self.sweep_keep_previous {
                        self.channels = [0u8; DMX_UNIVERSE_SIZE];
                    }
                    start
                } else {
                    self.sweep_running = false;
                    return false;
                }
            }
            _ => start,
        };

        if !self.sweep_keep_previous {
            if let Some(prev) = prev_ch {
                if prev >= 1 && prev <= DMX_UNIVERSE_SIZE as u16 && prev != next_ch {
                    self.channels[(prev - 1) as usize] = 0;
                }
            }
        }
        self.channels[(next_ch - 1) as usize] = self.test_level.max(1);
        self.sweep_current_ch = Some(next_ch);
        if self.sweep_follow_bank {
            self.ensure_bank_for_channel(next_ch);
        }
        true
    }
}

fn short_attr_tag(attr: &str) -> &'static str {
    match attr {
        "Dimmer" => "D",
        "ColorAdd_R" => "R",
        "ColorAdd_G" => "G",
        "ColorAdd_B" => "B",
        "ColorAdd_UV" => "UV",
        "ColorAdd_W" => "W",
        "Shutter1" | "Shutter1Strobe" => "ST",
        "Pan" => "P",
        "Tilt" => "T",
        "Zoom" => "Z",
        "Focus1" => "F",
        "ColorMacro1" => "CM",
        "ColorMacro1Rate" => "CR",
        "Gobo1" => "GB",
        "Prism1" => "PR",
        _ => "CH",
    }
}

fn build_channel_fixture_hints(
    fixtures: &[FixtureConfig],
    library: &[GdtfFixtureDefinition],
    universe: u16,
    fallback_universe: u16,
) -> Vec<Option<String>> {
    let mut hints: Vec<Option<String>> = vec![None; DMX_UNIVERSE_SIZE];
    for f in fixtures {
        let f_uni = f.universe.unwrap_or(fallback_universe);
        if f_uni != universe {
            continue;
        }
        let base = f.start_address.saturating_sub(1) as usize;
        let short: String = f.short_name.chars().take(4).collect();
        if !library.is_empty() && f.fixture_def_id.is_some() {
            if let Some((_, mode)) = resolve_fixture_gdtf(f, library) {
                if !mode.channels.is_empty() {
                    for ch in &mode.channels {
                        let idx = base + ch.offset.saturating_sub(1) as usize;
                        if idx < DMX_UNIVERSE_SIZE && hints[idx].is_none() {
                            hints[idx] = Some(format!("{short}·{}", short_attr_tag(ch.primary_attribute())));
                        }
                    }
                    continue;
                }
            }
        }
        let legacy = ["D", "R", "G", "B", "UV", "ST", "CM", "CR"];
        for (off, tag) in legacy.iter().enumerate() {
            let idx = base + off;
            if idx < DMX_UNIVERSE_SIZE && hints[idx].is_none() {
                hints[idx] = Some(format!("{short}·{tag}"));
            }
        }
    }
    hints
}

fn dmx_strip_vslider(
    ui: &mut egui::Ui,
    value: &mut u8,
    width: f32,
    height: f32,
    accent: Color32,
) -> Response {
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(width.max(24.0), height.max(64.0)), Sense::click_and_drag());
    let pad_y = 6.0_f32;
    let track_top = rect.top() + pad_y;
    let track_bottom = rect.bottom() - pad_y;
    let track_h = (track_bottom - track_top).max(20.0);
    let cx = rect.center().x;

    let mut changed = false;
    if resp.double_clicked() {
        *value = 0;
        changed = true;
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let fine = ui.input(|i| i.modifiers.shift);
            if fine && resp.dragged() {
                let dy = -resp.drag_delta().y;
                let step = (dy / (track_h * 2.5)) * 255.0;
                *value = (*value as f32 + step).round().clamp(0.0, 255.0) as u8;
            } else {
                let t = ((track_bottom - pos.y) / track_h).clamp(0.0, 1.0);
                *value = (t * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            changed = true;
        }
    }
    if changed {
        resp.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let slot_rect = Rect::from_min_max(
            Pos2::new(cx - 5.0, track_top),
            Pos2::new(cx + 5.0, track_bottom),
        );
        p.rect(
            slot_rect,
            CornerRadius::same(3),
            Color32::from_rgb(0x0B, 0x0F, 0x16),
            Stroke::new(1.0_f32, MA_BORDER),
            StrokeKind::Inside,
        );

        // Hardware ladder tick marks (0, 25, 50, 75, 100%)
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let ty = track_bottom - t * track_h;
            let half = if i == 2 { 10.0 } else { 7.5 };
            p.line_segment(
                [Pos2::new(cx - half, ty), Pos2::new(cx + half, ty)],
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(MA_MUTED.r(), MA_MUTED.g(), MA_MUTED.b(), 90),
                ),
            );
        }

        let norm = *value as f32 / 255.0;
        let thumb_y = track_bottom - norm * track_h;

        if norm > 0.004 {
            let fill_rect = Rect::from_min_max(
                Pos2::new(cx - 3.5, thumb_y),
                Pos2::new(cx + 3.5, track_bottom - 1.0),
            );
            p.rect_filled(
                fill_rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210),
            );
        }

        // Tactile hardware fader cap
        let cap_h = 11.0_f32;
        let cap_w = (width - 8.0).clamp(20.0, 32.0);
        let cap_rect = Rect::from_center_size(Pos2::new(cx, thumb_y), Vec2::new(cap_w, cap_h));
        let cap_fill = if resp.dragged() {
            Color32::from_rgb(0x47, 0x55, 0x69)
        } else if resp.hovered() {
            Color32::from_rgb(0x36, 0x41, 0x52)
        } else {
            Color32::from_rgb(0x27, 0x30, 0x3E)
        };
        p.rect(
            cap_rect,
            CornerRadius::same(3),
            cap_fill,
            Stroke::new(1.0_f32, if *value > 0 { accent } else { MA_BORDER_STRONG }),
            StrokeKind::Inside,
        );
        p.line_segment(
            [
                Pos2::new(cap_rect.left() + 3.0, thumb_y),
                Pos2::new(cap_rect.right() - 3.0, thumb_y),
            ],
            Stroke::new(1.6_f32, if *value > 0 { accent } else { Color32::WHITE }),
        );
    }

    resp
}

pub fn show_dmx_test_view(
    ui: &mut egui::Ui,
    state: &mut DmxTestUiState,
    artnet_status: &ArtNetStatus,
    fixtures: &[FixtureConfig],
    library: &[GdtfFixtureDefinition],
) -> Option<DmxTestAction> {
    state.sync_initial_universe(artnet_status.config.universe);
    let mut action: Option<DmxTestAction> = None;
    let mut dirty_output = false;
    let now = now_ms();

    // Collect distinct universes (always include current Art-Net config & any patched fixture universes)
    let mut quick_unis: BTreeSet<u16> = BTreeSet::new();
    for u in 0..4u16 {
        quick_unis.insert(u);
    }
    quick_unis.insert(artnet_status.config.universe);
    for f in fixtures {
        if let Some(u) = f.universe {
            quick_unis.insert(u);
        }
    }

    let active_count = state.active_channel_count();
    let hints = build_channel_fixture_hints(
        fixtures,
        library,
        state.universe,
        artnet_status.config.universe,
    );

    // ── Header + Universe Selector + Reset Bar ──
    egui::Frame::new()
        .fill(MA_PANEL)
        .stroke(Stroke::new(
            1.2_f32,
            if state.active { MA_AMBER } else { MA_BORDER_STRONG },
        ))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);

                ui.label(
                    egui::RichText::new("TEST DMX 512")
                        .font(stages_font(14.5))
                        .color(if state.active { MA_YELLOW } else { DS_CYAN }),
                );

                // Test output ON/OFF toggle
                let out_lbl = if state.active {
                    "● SALIDA TEST ACTIVA"
                } else {
                    "SALIDA TEST EN PAUSA"
                };
                let out_btn = egui::Button::new(
                    egui::RichText::new(out_lbl)
                        .size(10.5)
                        .strong()
                        .color(if state.active { Color32::BLACK } else { MA_TEXT }),
                )
                .fill(if state.active { MA_YELLOW } else { MA_KEY })
                .stroke(Stroke::new(
                    1.2_f32,
                    if state.active { MA_YELLOW } else { MA_BORDER_STRONG },
                ))
                .min_size(Vec2::new(152.0, 26.0));
                if ui
                    .add(out_btn)
                    .on_hover_text("Mientras está activo, envía estos 512 canales al universo elegido sin modificar tus escenas ni tu parche.")
                    .clicked()
                {
                    if state.active {
                        state.active = false;
                        state.sweep_running = false;
                        action = Some(DmxTestAction::ExitTestMode);
                    } else {
                        state.active = true;
                        dirty_output = true;
                    }
                }

                ui.separator();

                // Universe selector
                ui.label(egui::RichText::new("Universo:").size(11.0).strong().color(MA_CYAN));
                if ui
                    .add_sized([24.0, 24.0], egui::Button::new("−"))
                    .on_hover_text("Universo anterior")
                    .clicked()
                    && state.universe > 0
                {
                    state.universe -= 1;
                    if state.active {
                        dirty_output = true;
                    }
                }
                let uni_resp = ui.add(
                    egui::DragValue::new(&mut state.universe)
                        .range(0..=32767)
                        .speed(0.25)
                        .prefix("U"),
                );
                if uni_resp.changed() && state.active {
                    dirty_output = true;
                }
                if ui
                    .add_sized([24.0, 24.0], egui::Button::new("+"))
                    .on_hover_text("Siguiente universo")
                    .clicked()
                    && state.universe < 32767
                {
                    state.universe += 1;
                    if state.active {
                        dirty_output = true;
                    }
                }
                for u in quick_unis.iter().take(6) {
                    let sel = state.universe == *u;
                    let is_main = *u == artnet_status.config.universe;
                    let lbl = if is_main {
                        format!("U{u}*")
                    } else {
                        format!("U{u}")
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(lbl)
                                    .size(9.8)
                                    .strong()
                                    .color(if sel { Color32::BLACK } else { MA_CYAN }),
                            )
                            .fill(if sel { MA_CYAN } else { MA_VOID })
                            .stroke(Stroke::new(1.0_f32, if sel { MA_CYAN } else { MA_BORDER }))
                            .min_size(Vec2::new(34.0, 22.0)),
                        )
                        .on_hover_text(if is_main {
                            "Universo principal configurado en F6 Patch / Net"
                        } else {
                            "Cambiar universo de prueba"
                        })
                        .clicked()
                    {
                        state.universe = *u;
                        if state.active {
                            dirty_output = true;
                        }
                    }
                }

                ui.separator();

                // Active channels readout + Art-Net status
                ui.label(
                    egui::RichText::new(format!("{active_count}/512 > 0"))
                        .size(10.5)
                        .monospace()
                        .strong()
                        .color(if active_count > 0 { MA_GREEN } else { MA_DIM }),
                );
                let led_col = match artnet_status.last_mode.as_str() {
                    "live" => MA_GREEN,
                    "error" => MA_RED,
                    _ => MA_MUTED,
                };
                let net_txt = if artnet_status.config.enabled {
                    format!(
                        "Art-Net {} → {}:{}",
                        artnet_status.last_mode.to_uppercase(),
                        artnet_status.config.target_ip,
                        artnet_status.config.port
                    )
                } else {
                    "Art-Net en simulación".to_string()
                };
                status_led(ui, artnet_status.last_mode == "live", led_col, &net_txt);
                if !artnet_status.config.enabled
                    && ui
                        .small_button(egui::RichText::new("Configurar F6").size(9.5).color(MA_CYAN))
                        .clicked()
                {
                    action = Some(DmxTestAction::OpenNetworkSettings);
                }

                // Right-aligned primary actions: FULL RANGO + RESET + Volver
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if state.active
                        && ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Volver a consola")
                                        .size(10.0)
                                        .color(MA_TEXT),
                                )
                                .fill(MA_KEY)
                                .stroke(Stroke::new(1.0_f32, MA_BORDER_STRONG))
                                .min_size(Vec2::new(108.0, 26.0)),
                            )
                            .on_hover_text("Desactiva el modo test y restaura la salida DMX del show")
                            .clicked()
                    {
                        state.active = false;
                        state.sweep_running = false;
                        action = Some(DmxTestAction::ExitTestMode);
                    }

                    let reset_btn = egui::Button::new(
                        egui::RichText::new("RESET (0)")
                            .size(10.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(0x99, 0x1B, 0x1B))
                    .stroke(Stroke::new(1.2_f32, MA_RED))
                    .min_size(Vec2::new(88.0, 26.0));
                    if ui
                        .add(reset_btn)
                        .on_hover_text("Pone los 512 canales a 0 y detiene el barrido")
                        .clicked()
                    {
                        state.reset_all();
                        dirty_output = true;
                    }

                    let full_btn = egui::Button::new(
                        egui::RichText::new("FULL RANGO")
                            .size(10.0)
                            .strong()
                            .color(MA_YELLOW),
                    )
                    .fill(Color32::from_rgb(0x2B, 0x25, 0x16))
                    .stroke(Stroke::new(1.0_f32, MA_YELLOW))
                    .min_size(Vec2::new(88.0, 26.0));
                    if ui
                        .add(full_btn)
                        .on_hover_text("Pone todos los canales del rango de barrido al nivel de prueba")
                        .clicked()
                    {
                        let (a, b) = state.normalized_sweep_range();
                        for ch in a..=b {
                            state.channels[(ch - 1) as usize] = state.test_level.max(1);
                        }
                        state.active = true;
                        dirty_output = true;
                    }
                });
            });
        });

    ui.add_space(6.0);

    // ── Sweep / Chase Automation Strip ──
    let (sweep_start, sweep_end) = state.normalized_sweep_range();
    let sweep_span = (sweep_end - sweep_start + 1).max(1);
    egui::Frame::new()
        .fill(Color32::from_rgb(0x13, 0x1A, 0x25))
        .stroke(Stroke::new(
            1.0_f32,
            if state.sweep_running { MA_GREEN } else { MA_BORDER },
        ))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 5.0);

                ui.label(
                    egui::RichText::new("BARRIDO:")
                        .size(10.5)
                        .strong()
                        .color(if state.sweep_running { MA_GREEN } else { MA_CYAN }),
                );

                // Play / Pause / Stop
                let play_lbl = if state.sweep_running { "PAUSAR" } else { "INICIAR" };
                let play_btn = egui::Button::new(
                    egui::RichText::new(play_lbl)
                        .size(10.2)
                        .strong()
                        .color(Color32::BLACK),
                )
                .fill(if state.sweep_running { MA_YELLOW } else { MA_GREEN })
                .min_size(Vec2::new(74.0, 24.0));
                if ui.add(play_btn).clicked() {
                    if state.sweep_running {
                        state.stop_sweep();
                        dirty_output = true;
                    } else {
                        state.start_sweep(now);
                        dirty_output = true;
                    }
                }
                if ui
                    .add_sized([28.0, 24.0], egui::Button::new("←"))
                    .on_hover_text("Paso anterior")
                    .clicked()
                {
                    if state.step_sweep_delta(-1, now) {
                        dirty_output = true;
                    }
                }
                if ui
                    .add_sized([28.0, 24.0], egui::Button::new("→"))
                    .on_hover_text("Siguiente paso")
                    .clicked()
                {
                    if state.step_sweep_delta(1, now) {
                        dirty_output = true;
                    }
                }
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("STOP").size(9.8).color(MA_RED))
                            .min_size(Vec2::new(46.0, 24.0)),
                    )
                    .on_hover_text("Detener barrido y volver al inicio")
                    .clicked()
                {
                    state.sweep_running = false;
                    state.sweep_current_ch = None;
                    dirty_output = true;
                }

                ui.separator();

                // Time between channels (ms)
                ui.label(egui::RichText::new("Tiempo:").size(10.2).color(MA_MUTED));
                if ui
                    .add(
                        egui::DragValue::new(&mut state.sweep_interval_ms)
                            .range(50..=5000)
                            .speed(10.0)
                            .suffix(" ms"),
                    )
                    .changed()
                    && (state.active || state.sweep_running)
                {
                    dirty_output = true;
                }
                if ui
                    .add_sized(
                        [88.0, 18.0],
                        egui::Slider::new(&mut state.sweep_interval_ms, 50..=3000).show_value(false),
                    )
                    .changed()
                    && (state.active || state.sweep_running)
                {
                    dirty_output = true;
                }
                for (ms, lbl) in [(100u32, "0.1s"), (250, "0.25s"), (500, "0.5s"), (1000, "1s"), (2000, "2s")] {
                    let sel = state.sweep_interval_ms == ms;
                    if ui
                        .selectable_label(sel, egui::RichText::new(lbl).size(9.5))
                        .clicked()
                    {
                        state.sweep_interval_ms = ms;
                        if state.active || state.sweep_running {
                            dirty_output = true;
                        }
                    }
                }

                ui.separator();

                // Keep vs Reset previous channels
                let rst_sel = !state.sweep_keep_previous;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Resetear anteriores")
                                .size(9.8)
                                .strong()
                                .color(if rst_sel { Color32::BLACK } else { MA_TEXT }),
                        )
                        .fill(if rst_sel { MA_CYAN } else { MA_VOID })
                        .stroke(Stroke::new(1.0_f32, if rst_sel { MA_CYAN } else { MA_BORDER }))
                        .min_size(Vec2::new(118.0, 22.0)),
                    )
                    .on_hover_text("Apaga el canal anterior al avanzar (un solo canal encendido cada vez)")
                    .clicked()
                {
                    state.sweep_keep_previous = false;
                    if state.active || state.sweep_running {
                        dirty_output = true;
                    }
                }
                let keep_sel = state.sweep_keep_previous;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Mantener anteriores")
                                .size(9.8)
                                .strong()
                                .color(if keep_sel { Color32::BLACK } else { MA_TEXT }),
                        )
                        .fill(if keep_sel { MA_YELLOW } else { MA_VOID })
                        .stroke(Stroke::new(1.0_f32, if keep_sel { MA_YELLOW } else { MA_BORDER }))
                        .min_size(Vec2::new(122.0, 22.0)),
                    )
                    .on_hover_text("Deja encendidos los canales anteriores mientras avanza el barrido")
                    .clicked()
                {
                    state.sweep_keep_previous = true;
                    if state.active || state.sweep_running {
                        dirty_output = true;
                    }
                }
            });

            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 4.0);

                ui.label(egui::RichText::new("Rango:").size(10.0).color(MA_MUTED));
                if ui
                    .add(
                        egui::DragValue::new(&mut state.sweep_start_ch)
                            .range(1..=512)
                            .prefix("CH "),
                    )
                    .changed()
                    && (state.active || state.sweep_running)
                {
                    dirty_output = true;
                }
                ui.label(egui::RichText::new("→").size(10.0).color(MA_DIM));
                if ui
                    .add(
                        egui::DragValue::new(&mut state.sweep_end_ch)
                            .range(1..=512)
                            .prefix("CH "),
                    )
                    .changed()
                    && (state.active || state.sweep_running)
                {
                    dirty_output = true;
                }
                for (a, b, lbl) in [(1u16, 16u16, "1-16"), (1, 32, "1-32"), (1, 64, "1-64"), (1, 128, "1-128"), (1, 512, "1-512")] {
                    let sel = state.sweep_start_ch == a && state.sweep_end_ch == b;
                    if ui.selectable_label(sel, egui::RichText::new(lbl).size(9.5)).clicked() {
                        state.sweep_start_ch = a;
                        state.sweep_end_ch = b;
                        if state.active || state.sweep_running {
                            dirty_output = true;
                        }
                    }
                }

                ui.separator();

                ui.label(egui::RichText::new("Nivel prueba:").size(10.0).color(MA_MUTED));
                let mut lvl_f = state.test_level as u32;
                if ui
                    .add_sized([74.0, 16.0], egui::Slider::new(&mut lvl_f, 1..=255).show_value(false))
                    .changed()
                {
                    state.test_level = lvl_f.clamp(1, 255) as u8;
                    if state.active || state.sweep_running {
                        dirty_output = true;
                    }
                }
                ui.label(
                    egui::RichText::new(format!("{} ({}%)", state.test_level, ((state.test_level as f32 / 255.0) * 100.0).round() as u8))
                        .size(9.8)
                        .monospace()
                        .color(MA_YELLOW),
                );

                ui.separator();
                if ui
                    .checkbox(&mut state.sweep_loop, egui::RichText::new("Bucle").size(10.0))
                    .changed()
                    && (state.active || state.sweep_running)
                {
                    dirty_output = true;
                }
                ui.checkbox(&mut state.sweep_follow_bank, egui::RichText::new("Seguir canal").size(10.0));

                // Progress indicator
                let cur_txt = if let Some(ch) = state.sweep_current_ch {
                    let pos = ch.saturating_sub(sweep_start) + 1;
                    format!("CH {ch} ({pos}/{sweep_span})")
                } else {
                    format!("Listo ({sweep_start}–{sweep_end})")
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(cur_txt)
                            .size(10.2)
                            .monospace()
                            .strong()
                            .color(if state.sweep_running { MA_GREEN } else { MA_MUTED }),
                    );
                });
            });

            // Thin progress bar
            let frac = if let Some(ch) = state.sweep_current_ch {
                if ch >= sweep_start && ch <= sweep_end {
                    (ch - sweep_start + 1) as f32 / sweep_span as f32
                } else {
                    0.0
                }
            } else {
                0.0
            };
            let bar_w = ui.available_width().max(60.0);
            let (bar_r, _) = ui.allocate_exact_size(Vec2::new(bar_w, 4.0), Sense::hover());
            ui.painter().rect_filled(bar_r, CornerRadius::same(2), MA_VOID);
            if frac > 0.0 {
                ui.painter().rect_filled(
                    Rect::from_min_size(bar_r.min, Vec2::new((bar_w * frac).max(3.0), bar_r.height())),
                    CornerRadius::same(2),
                    if state.sweep_running { MA_GREEN } else { MA_CYAN },
                );
            }
        });

    ui.add_space(6.0);

    // ── Bank Selector & Button Mode Bar ──
    let total_banks = (DMX_UNIVERSE_SIZE + state.bank_size - 1) / state.bank_size;
    if state.bank_index >= total_banks {
        state.bank_index = total_banks.saturating_sub(1);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        ui.label(egui::RichText::new("Vista:").size(10.0).color(MA_MUTED));
        for sz in [32usize, 64, 128, 512] {
            let sel = state.bank_size == sz;
            let lbl = if sz == 512 { "Todos 512".to_string() } else { format!("{sz}/pág") };
            if ui.selectable_label(sel, egui::RichText::new(lbl).size(9.8)).clicked() {
                let cur_first = state.bank_index * state.bank_size;
                state.bank_size = sz;
                state.bank_index = cur_first / sz;
            }
        }
        ui.separator();
        if total_banks > 1 {
            for b in 0..total_banks {
                let first = b * state.bank_size + 1;
                let last = ((b + 1) * state.bank_size).min(DMX_UNIVERSE_SIZE);
                let sel = state.bank_index == b;
                let has_hot = state.channels[first - 1..last].iter().any(|&v| v > 0);
                let txt = format!("{first}-{last}");
                let btn = egui::Button::new(
                    egui::RichText::new(txt)
                        .size(9.2)
                        .monospace()
                        .color(if sel {
                            Color32::BLACK
                        } else if has_hot {
                            MA_YELLOW
                        } else {
                            MA_TEXT
                        }),
                )
                .fill(if sel {
                    MA_CYAN
                } else if has_hot {
                    Color32::from_rgb(0x2B, 0x24, 0x12)
                } else {
                    MA_VOID
                })
                .stroke(Stroke::new(1.0_f32, if sel { MA_CYAN } else { MA_BORDER }))
                .min_size(Vec2::new(50.0, 20.0));
                if ui.add(btn).clicked() {
                    state.bank_index = b;
                }
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let bm_lbl = if state.button_momentary {
                "Botón: Momentáneo"
            } else {
                "Botón: Toggle"
            };
            if ui
                .selectable_label(state.button_momentary, egui::RichText::new(bm_lbl).size(9.8))
                .on_hover_text("Toggle alterna 0 ↔ Nivel; Momentáneo mantiene el canal encendido mientras pulsas")
                .clicked()
            {
                state.button_momentary = !state.button_momentary;
                state.held_button_ch = None;
            }
            ui.separator();
            if ui
                .small_button(egui::RichText::new("Ir").size(9.5).color(MA_CYAN))
                .clicked()
            {
                state.ensure_bank_for_channel(state.jump_channel);
            }
            ui.add(
                egui::DragValue::new(&mut state.jump_channel)
                    .range(1..=512)
                    .prefix("CH "),
            );
            ui.label(egui::RichText::new("Ir a:").size(9.8).color(MA_MUTED));
        });
    });

    ui.add_space(5.0);

    // ── Channel Fader & Button Bank Grid ──
    let bank_start = state.bank_index * state.bank_size;
    let bank_end = (bank_start + state.bank_size).min(DMX_UNIVERSE_SIZE);
    let strip_w = 50.0_f32;
    let gap = 4.0_f32;
    let avail_w = ui.available_width().max(260.0);
    let cols = ((avail_w + gap) / (strip_w + gap)).floor().clamp(4.0, 32.0) as usize;
    let visible_count = bank_end - bank_start;
    let rows = (visible_count + cols - 1) / cols;
    let fader_h = if rows <= 1 {
        (ui.available_height() - 96.0).clamp(130.0, 300.0)
    } else if rows <= 2 {
        (ui.available_height() * 0.5 - 92.0).clamp(110.0, 210.0)
    } else {
        118.0_f32
    };

    egui::ScrollArea::vertical()
        .id_salt("dmx_test_channels_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("dmx_test_channels_grid")
                .spacing([gap, 6.0])
                .show(ui, |ui| {
                    for (pos, ch_idx) in (bank_start..bank_end).enumerate() {
                        let ch_num = (ch_idx + 1) as u16;
                        let val = state.channels[ch_idx];
                        let is_sweep_cur = state.sweep_current_ch == Some(ch_num);
                        let is_hot = val > 0;
                        let hint = hints[ch_idx].as_deref();

                        let accent = if is_sweep_cur {
                            MA_GREEN
                        } else if is_hot {
                            MA_CYAN
                        } else {
                            MA_MUTED
                        };
                        let border = if is_sweep_cur {
                            MA_GREEN
                        } else if is_hot {
                            Color32::from_rgba_unmultiplied(MA_CYAN.r(), MA_CYAN.g(), MA_CYAN.b(), 155)
                        } else {
                            MA_BORDER
                        };

                        egui::Frame::new()
                            .fill(if is_sweep_cur {
                                Color32::from_rgb(0x13, 0x24, 0x1D)
                            } else if is_hot {
                                Color32::from_rgb(0x15, 0x20, 0x2B)
                            } else {
                                Color32::from_rgb(0x13, 0x17, 0x20)
                            })
                            .stroke(Stroke::new(if is_sweep_cur { 1.6_f32 } else { 1.0_f32 }, border))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(3, 4))
                            .show(ui, |ui| {
                                ui.set_width(strip_w - 6.0);
                                ui.vertical_centered(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;

                                    // Channel number
                                    ui.label(
                                        egui::RichText::new(format!("{ch_num:03}"))
                                            .size(9.5)
                                            .monospace()
                                            .strong()
                                            .color(if is_sweep_cur {
                                                MA_GREEN
                                            } else if is_hot {
                                                Color32::WHITE
                                            } else {
                                                MA_TEXT
                                            }),
                                    );

                                    // Patched fixture micro-hint
                                    if let Some(h) = hint {
                                        ui.label(
                                            egui::RichText::new(h)
                                                .size(7.8)
                                                .monospace()
                                                .color(MA_AMBER),
                                        );
                                    } else {
                                        ui.label(
                                            egui::RichText::new("—")
                                                .size(7.8)
                                                .color(MA_DIM),
                                        );
                                    }

                                    // Vertical DMX fader (0..=255)
                                    let mut v = val;
                                    let f_resp = dmx_strip_vslider(ui, &mut v, strip_w - 10.0, fader_h, accent);
                                    if f_resp.changed() {
                                        state.channels[ch_idx] = v;
                                        state.active = true;
                                        dirty_output = true;
                                    }
                                    let _ = f_resp.on_hover_text(format!(
                                        "CH {ch_num} = {v} ({}%)\nArrastra · Shift: fino · Doble clic: 0",
                                        ((v as f32 / 255.0) * 100.0).round() as u8
                                    ));

                                    // Numeric readout
                                    ui.label(
                                        egui::RichText::new(format!("{val}"))
                                            .size(8.8)
                                            .monospace()
                                            .color(if is_hot { accent } else { MA_DIM }),
                                    );

                                    // Per-channel button (Toggle or Momentary Hold)
                                    let btn_lbl = if is_hot { "ON" } else { "FL" };
                                    let (btn_r, btn_resp) = ui.allocate_exact_size(
                                        Vec2::new(strip_w - 10.0, 20.0),
                                        if state.button_momentary {
                                            Sense::click_and_drag()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    if ui.is_rect_visible(btn_r) {
                                        let held = state.button_momentary
                                            && btn_resp.is_pointer_button_down_on();
                                        let lit = is_hot || held;
                                        let fill = if lit {
                                            if is_sweep_cur { MA_GREEN } else { MA_YELLOW }
                                        } else if btn_resp.hovered() {
                                            MA_KEY_HOVER
                                        } else {
                                            MA_KEY
                                        };
                                        let bp = ui.painter();
                                        bp.rect(
                                            btn_r,
                                            CornerRadius::same(3),
                                            fill,
                                            Stroke::new(
                                                1.0_f32,
                                                if lit { Color32::WHITE } else { MA_BORDER_STRONG },
                                            ),
                                            StrokeKind::Inside,
                                        );
                                        bp.text(
                                            btn_r.center(),
                                            Align2::CENTER_CENTER,
                                            btn_lbl,
                                            FontId::monospace(8.5),
                                            if lit { Color32::BLACK } else { MA_TEXT },
                                        );
                                    }

                                    if state.button_momentary {
                                        let down = btn_resp.is_pointer_button_down_on();
                                        if down && state.held_button_ch != Some(ch_idx) {
                                            state.held_button_ch = Some(ch_idx);
                                            state.channels[ch_idx] = state.test_level.max(1);
                                            state.active = true;
                                            dirty_output = true;
                                        } else if !down && state.held_button_ch == Some(ch_idx) {
                                            state.held_button_ch = None;
                                            state.channels[ch_idx] = 0;
                                            dirty_output = true;
                                        }
                                    } else if btn_resp
                                        .on_hover_text(format!(
                                            "CH {ch_num}: alternar 0 / {}",
                                            state.test_level
                                        ))
                                        .clicked()
                                    {
                                        state.channels[ch_idx] = if is_hot {
                                            0
                                        } else {
                                            state.test_level.max(1)
                                        };
                                        state.active = true;
                                        dirty_output = true;
                                    }
                                });
                            });

                        if (pos + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

    if dirty_output && action.is_none() {
        action = Some(DmxTestAction::ApplyTestOutput(state.to_override()));
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_resets_previous_channel_when_disabled() {
        let mut st = DmxTestUiState::default();
        st.sweep_start_ch = 1;
        st.sweep_end_ch = 3;
        st.sweep_interval_ms = 100;
        st.sweep_keep_previous = false;
        st.test_level = 200;

        st.start_sweep(1000);
        assert_eq!(st.channels[0], 200);
        assert_eq!(st.channels[1], 0);

        assert!(!st.tick(1050));
        assert!(st.tick(1100));
        assert_eq!(st.channels[0], 0);
        assert_eq!(st.channels[1], 200);
        assert_eq!(st.sweep_current_ch, Some(2));
    }

    #[test]
    fn sweep_keeps_previous_channels_when_enabled() {
        let mut st = DmxTestUiState::default();
        st.sweep_start_ch = 5;
        st.sweep_end_ch = 7;
        st.sweep_interval_ms = 100;
        st.sweep_keep_previous = true;
        st.sweep_loop = false;
        st.test_level = 255;

        st.start_sweep(0);
        assert!(st.tick(100));
        assert!(st.tick(200));
        assert_eq!(st.channels[4], 255);
        assert_eq!(st.channels[5], 255);
        assert_eq!(st.channels[6], 255);

        assert!(!st.tick(300));
        assert!(!st.sweep_running);
    }

    #[test]
    fn reset_clears_all_channels_and_stops_sweep() {
        let mut st = DmxTestUiState::default();
        st.channels[0] = 255;
        st.channels[511] = 128;
        st.sweep_running = true;
        st.sweep_current_ch = Some(10);

        st.reset_all();
        assert_eq!(st.active_channel_count(), 0);
        assert!(!st.sweep_running);
        assert_eq!(st.sweep_current_ch, None);
    }
}
