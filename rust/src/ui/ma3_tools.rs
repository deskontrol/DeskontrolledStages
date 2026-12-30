use crate::types::{now_ms, FixtureConfig, FixtureValues, Ma3FaderSlot};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const FADER_PAGE_COUNT: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureGroup {
    pub id: String,
    pub name: String,
    pub fixture_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionPreset {
    pub id: String,
    pub name: String,
    pub aim_x: f32,
    pub aim_y: f32,
    #[serde(default)]
    pub fan: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MacroStep {
    Blackout(bool),
    FullOn,
    Master(u8),
    Bpm(f64),
    FadeMs(u32),
    Swatch { r: u8, g: u8, b: u8, uv: u8 },
    StopAllFx,
    CueGo,
    CueBack,
    CueOffAll,
    TriggerScene(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ma3Macro {
    pub id: String,
    pub name: String,
    pub color_hex: String,
    pub steps: Vec<MacroStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimecodeEvent {
    pub id: String,
    pub time_ms: u64,
    pub label: String,
    /// "cue-go" | "cue-back" | "cue-off" | "scene" | "macro" | "blackout" | "off-fx"
    pub action_kind: String,
    #[serde(default)]
    pub target_id: String,
    #[serde(skip)]
    pub fired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutTile {
    pub id: String,
    pub label: String,
    /// "color" | "scene" | "group" | "macro" | "cue-go" | "cue-back" | "blackout" | "full" | "off-fx"
    pub kind: String,
    #[serde(default)]
    pub target_id: String,
    /// Normalized coordinates inside the Layout View canvas (0.0..=1.0).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatricksConfig {
    pub groups: i32,
    pub blocks: i32,
    pub wings: i32,
    pub phase_deg: f32,
    pub invert: bool,
}

impl Default for MatricksConfig {
    fn default() -> Self {
        Self {
            groups: 0,
            blocks: 1,
            wings: 1,
            phase_deg: 180.0,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ma3ToolsPersisted {
    #[serde(default)]
    pub groups: Vec<FixtureGroup>,
    #[serde(default)]
    pub pos_presets: Vec<PositionPreset>,
    #[serde(default)]
    pub macros: Vec<Ma3Macro>,
    #[serde(default)]
    pub timecode_events: Vec<TimecodeEvent>,
    #[serde(default)]
    pub layout_tiles: Vec<LayoutTile>,
    #[serde(default)]
    pub fader_pages: Vec<Vec<Ma3FaderSlot>>,
    #[serde(default)]
    pub active_fader_page: usize,
    #[serde(default)]
    pub clock_utc_offset_hours: i32,
}

impl Default for Ma3ToolsPersisted {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            pos_presets: default_position_presets(),
            macros: default_macros(),
            timecode_events: default_timecode_events(),
            layout_tiles: default_layout_tiles(),
            fader_pages: vec![Vec::new(); FADER_PAGE_COUNT],
            active_fader_page: 0,
            clock_utc_offset_hours: 1,
        }
    }
}

pub struct Ma3ToolsState {
    pub data: Ma3ToolsPersisted,
    pub dirty: bool,
    pub matricks: MatricksConfig,
    // Clock / Stopwatch / Countdown
    pub stopwatch_running: bool,
    pub stopwatch_ms: u64,
    pub countdown_set_secs: u64,
    pub countdown_running: bool,
    pub countdown_rem_ms: u64,
    // Timecode playback
    pub tc_playing: bool,
    pub tc_pos_ms: u64,
    pub last_tick_ms: i64,
    // Freeze & momentary bump hold
    pub freeze_active: bool,
    pub freeze_prev_bpm: f64,
    pub active_bump_id: Option<String>,
    pub bump_backup_values: Option<HashMap<String, FixtureValues>>,
    // Rack speed rates (1.0 = normal)
    pub rate_move: f32,
    pub rate_color: f32,
    pub rate_beam: f32,
    pub rate_optics: f32,
    pub rate_move_prev: f32,
    pub rate_color_prev: f32,
    pub rate_beam_prev: f32,
    pub rate_optics_prev: f32,
    // Command line
    pub cmdline_input: String,
    pub cmdline_log: Vec<(String, bool)>,
    // Phaser editor
    pub phaser_selected_fx_id: Option<String>,
    pub phaser_width: f32,
    pub phaser_phase: f32,
    pub phaser_steps: Vec<f32>,
    // Layout view edit state
    pub layout_edit_mode: bool,
    pub layout_drag_id: Option<String>,
    pub layout_drag_offset: (f32, f32),
    // Position XY drag state
    pub xy_aim: (f32, f32),
    // Form drafts
    pub new_group_name: String,
    pub new_pos_name: String,
    pub new_macro_name: String,
    pub new_tc_label: String,
    pub new_tc_kind: String,
    pub new_tc_target: String,
    pub new_layout_label: String,
    pub new_layout_kind: String,
    pub new_layout_target: String,
    pub new_layout_color: String,
}

impl Default for Ma3ToolsState {
    fn default() -> Self {
        Self {
            data: Ma3ToolsPersisted::default(),
            dirty: false,
            matricks: MatricksConfig::default(),
            stopwatch_running: false,
            stopwatch_ms: 0,
            countdown_set_secs: 180,
            countdown_running: false,
            countdown_rem_ms: 180_000,
            tc_playing: false,
            tc_pos_ms: 0,
            last_tick_ms: now_ms(),
            freeze_active: false,
            freeze_prev_bpm: 120.0,
            active_bump_id: None,
            bump_backup_values: None,
            rate_move: 1.0,
            rate_color: 1.0,
            rate_beam: 1.0,
            rate_optics: 1.0,
            rate_move_prev: 1.0,
            rate_color_prev: 1.0,
            rate_beam_prev: 1.0,
            rate_optics_prev: 1.0,
            cmdline_input: String::new(),
            cmdline_log: vec![("Consola MA3 lista. Escribe HELP para ver comandos.".to_string(), true)],
            phaser_selected_fx_id: None,
            phaser_width: 50.0,
            phaser_phase: 180.0,
            phaser_steps: vec![0.1, 0.55, 1.0, 0.8, 0.35, 0.1, 0.6, 0.9],
            layout_edit_mode: false,
            layout_drag_id: None,
            layout_drag_offset: (0.0, 0.0),
            xy_aim: (0.5, 0.72),
            new_group_name: String::new(),
            new_pos_name: String::new(),
            new_macro_name: String::new(),
            new_tc_label: String::new(),
            new_tc_kind: "cue-go".to_string(),
            new_tc_target: String::new(),
            new_layout_label: String::new(),
            new_layout_kind: "color".to_string(),
            new_layout_target: "#00E5FF".to_string(),
            new_layout_color: "#00E5FF".to_string(),
        }
    }
}

impl Ma3ToolsState {
    pub fn load_from_path(path: &Path) -> Self {
        let mut st = Self::default();
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(mut parsed) = serde_json::from_str::<Ma3ToolsPersisted>(&text) {
                if parsed.pos_presets.is_empty() {
                    parsed.pos_presets = default_position_presets();
                }
                if parsed.macros.is_empty() {
                    parsed.macros = default_macros();
                }
                if parsed.layout_tiles.is_empty() {
                    parsed.layout_tiles = default_layout_tiles();
                }
                while parsed.fader_pages.len() < FADER_PAGE_COUNT {
                    parsed.fader_pages.push(Vec::new());
                }
                if parsed.active_fader_page >= FADER_PAGE_COUNT {
                    parsed.active_fader_page = 0;
                }
                st.data = parsed;
            }
        }
        st
    }

    pub fn save_if_dirty(&mut self, path: &Path) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.data) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn log_cmd(&mut self, msg: impl Into<String>, ok: bool) {
        self.cmdline_log.push((msg.into(), ok));
        if self.cmdline_log.len() > 40 {
            let drop_n = self.cmdline_log.len() - 40;
            self.cmdline_log.drain(0..drop_n);
        }
    }

    /// Advances stopwatch, countdown, and timecode clocks; returns newly triggered timecode events.
    pub fn tick(&mut self, now: i64) -> Vec<TimecodeEvent> {
        let delta = (now - self.last_tick_ms).clamp(0, 500) as u64;
        self.last_tick_ms = now;

        if self.stopwatch_running {
            self.stopwatch_ms = self.stopwatch_ms.saturating_add(delta);
        }

        if self.countdown_running {
            if self.countdown_rem_ms > delta {
                self.countdown_rem_ms -= delta;
            } else {
                self.countdown_rem_ms = 0;
                self.countdown_running = false;
            }
        }

        let mut fired_events = Vec::new();
        if self.tc_playing && !self.freeze_active {
            self.tc_pos_ms = self.tc_pos_ms.saturating_add(delta);
            for ev in &mut self.data.timecode_events {
                if !ev.fired && self.tc_pos_ms >= ev.time_ms {
                    ev.fired = true;
                    fired_events.push(ev.clone());
                }
            }
        }
        fired_events
    }

    pub fn reset_timecode_fired(&mut self) {
        for ev in &mut self.data.timecode_events {
            ev.fired = ev.time_ms < self.tc_pos_ms;
        }
    }

    pub fn needs_fast_repaint(&self) -> bool {
        self.stopwatch_running || self.countdown_running || self.tc_playing
    }
}

pub fn default_position_presets() -> Vec<PositionPreset> {
    vec![
        PositionPreset { id: "pos-center".into(), name: "Centro".into(), aim_x: 0.50, aim_y: 0.72, fan: 0.0 },
        PositionPreset { id: "pos-fan".into(), name: "Abanico".into(), aim_x: 0.50, aim_y: 0.68, fan: 0.36 },
        PositionPreset { id: "pos-up".into(), name: "Arriba".into(), aim_x: 0.50, aim_y: 0.18, fan: 0.16 },
        PositionPreset { id: "pos-crowd".into(), name: "Público".into(), aim_x: 0.50, aim_y: 0.94, fan: 0.25 },
        PositionPreset { id: "pos-cross".into(), name: "Cruzado".into(), aim_x: 0.50, aim_y: 0.70, fan: -0.42 },
        PositionPreset { id: "pos-left".into(), name: "Izq".into(), aim_x: 0.20, aim_y: 0.72, fan: 0.0 },
        PositionPreset { id: "pos-right".into(), name: "Der".into(), aim_x: 0.80, aim_y: 0.72, fan: 0.0 },
        PositionPreset { id: "pos-zenith".into(), name: "Cenit".into(), aim_x: 0.50, aim_y: 0.44, fan: 0.10 },
    ]
}

pub fn default_macros() -> Vec<Ma3Macro> {
    vec![
        Ma3Macro {
            id: "mac-intro".into(),
            name: "Intro Show".into(),
            color_hex: "#22C55E".into(),
            steps: vec![
                MacroStep::Blackout(false),
                MacroStep::Master(100),
                MacroStep::FadeMs(2000),
                MacroStep::Bpm(118.0),
                MacroStep::CueGo,
            ],
        },
        Ma3Macro {
            id: "mac-drop".into(),
            name: "Drop White".into(),
            color_hex: "#FACC15".into(),
            steps: vec![
                MacroStep::Blackout(false),
                MacroStep::FullOn,
                MacroStep::Bpm(132.0),
            ],
        },
        Ma3Macro {
            id: "mac-ballad".into(),
            name: "Balada Cálida".into(),
            color_hex: "#F59E0B".into(),
            steps: vec![
                MacroStep::StopAllFx,
                MacroStep::FadeMs(3000),
                MacroStep::Swatch { r: 255, g: 176, b: 92, uv: 0 },
                MacroStep::Master(70),
            ],
        },
        Ma3Macro {
            id: "mac-cool".into(),
            name: "Azul Hielo".into(),
            color_hex: "#00E5FF".into(),
            steps: vec![
                MacroStep::Blackout(false),
                MacroStep::Swatch { r: 30, g: 145, b: 255, uv: 80 },
            ],
        },
        Ma3Macro {
            id: "mac-reset-fx".into(),
            name: "Reset FX".into(),
            color_hex: "#A855F7".into(),
            steps: vec![MacroStep::StopAllFx, MacroStep::Bpm(120.0)],
        },
        Ma3Macro {
            id: "mac-kill".into(),
            name: "Kill All".into(),
            color_hex: "#EF4444".into(),
            steps: vec![MacroStep::StopAllFx, MacroStep::CueOffAll, MacroStep::Blackout(true)],
        },
    ]
}

pub fn default_timecode_events() -> Vec<TimecodeEvent> {
    vec![
        TimecodeEvent { id: "tc-1".into(), time_ms: 0, label: "Inicio / Go".into(), action_kind: "cue-go".into(), target_id: String::new(), fired: false },
        TimecodeEvent { id: "tc-2".into(), time_ms: 8_000, label: "Siguiente Cue".into(), action_kind: "cue-go".into(), target_id: String::new(), fired: false },
        TimecodeEvent { id: "tc-3".into(), time_ms: 16_000, label: "Drop White".into(), action_kind: "macro".into(), target_id: "mac-drop".into(), fired: false },
        TimecodeEvent { id: "tc-4".into(), time_ms: 28_000, label: "Kill / Blackout".into(), action_kind: "blackout".into(), target_id: String::new(), fired: false },
    ]
}

pub fn default_layout_tiles() -> Vec<LayoutTile> {
    vec![
        LayoutTile { id: "lt-go".into(), label: "GO".into(), kind: "cue-go".into(), target_id: String::new(), x: 0.04, y: 0.72, w: 0.14, h: 0.22, color_hex: "#22C55E".into() },
        LayoutTile { id: "lt-bo".into(), label: "BO".into(), kind: "blackout".into(), target_id: String::new(), x: 0.82, y: 0.72, w: 0.14, h: 0.22, color_hex: "#EF4444".into() },
        LayoutTile { id: "lt-w".into(), label: "Blanco".into(), kind: "color".into(), target_id: "#FFF6EA".into(), x: 0.21, y: 0.75, w: 0.13, h: 0.18, color_hex: "#FFF6EA".into() },
        LayoutTile { id: "lt-a".into(), label: "Ámbar".into(), kind: "color".into(), target_id: "#FF9824".into(), x: 0.36, y: 0.75, w: 0.13, h: 0.18, color_hex: "#FF9824".into() },
        LayoutTile { id: "lt-c".into(), label: "Cyan".into(), kind: "color".into(), target_id: "#00E5FF".into(), x: 0.51, y: 0.75, w: 0.13, h: 0.18, color_hex: "#00E5FF".into() },
        LayoutTile { id: "lt-m".into(), label: "Mag".into(), kind: "color".into(), target_id: "#EC4899".into(), x: 0.66, y: 0.75, w: 0.13, h: 0.18, color_hex: "#EC4899".into() },
    ]
}

/// Computes automatic grandMA3-style fixture groups derived from the current patch.
pub fn compute_auto_groups(fixtures: &[FixtureConfig]) -> Vec<(String, String, Vec<String>)> {
    let mut out = Vec::new();
    if fixtures.is_empty() {
        return out;
    }
    let all: Vec<String> = fixtures.iter().map(|f| f.id.clone()).collect();
    out.push(("auto-all".to_string(), "Todos".to_string(), all));

    let odd: Vec<String> = fixtures.iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, f)| f.id.clone()).collect();
    let even: Vec<String> = fixtures.iter().enumerate().filter(|(i, _)| i % 2 == 1).map(|(_, f)| f.id.clone()).collect();
    if !odd.is_empty() {
        out.push(("auto-odd".to_string(), "Impares".to_string(), odd));
    }
    if !even.is_empty() {
        out.push(("auto-even".to_string(), "Pares".to_string(), even));
    }

    let half = fixtures.len() / 2;
    if half > 0 {
        let left: Vec<String> = fixtures[..half].iter().map(|f| f.id.clone()).collect();
        let right: Vec<String> = fixtures[half..].iter().map(|f| f.id.clone()).collect();
        out.push(("auto-left".to_string(), "Izquierda".to_string(), left));
        out.push(("auto-right".to_string(), "Derecha".to_string(), right));
    }

    // Group by zone_label if distinct zones exist
    let mut zones: Vec<String> = Vec::new();
    for f in fixtures {
        let z = f.zone_label.trim();
        if !z.is_empty() && !zones.iter().any(|x| x.eq_ignore_ascii_case(z)) {
            zones.push(z.to_string());
        }
    }
    if zones.len() > 1 {
        for z in zones {
            let ids: Vec<String> = fixtures
                .iter()
                .filter(|f| f.zone_label.trim().eq_ignore_ascii_case(&z))
                .map(|f| f.id.clone())
                .collect();
            if !ids.is_empty() {
                out.push((format!("auto-zone-{z}"), z, ids));
            }
        }
    }

    out
}

/// Computes normalized phase/spread values (0.0..=1.0) per fixture using grandMA3 MAtricks rules.
pub fn compute_matricks_phases(count: usize, cfg: MatricksConfig) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![0.0];
    }
    let blocks = cfg.blocks.max(1) as usize;
    let wings = cfg.wings.max(1) as usize;
    let mut out = Vec::with_capacity(count);

    for i in 0..count {
        let block_idx = i / blocks;
        let total_blocks = (count + blocks - 1) / blocks;
        let winged_idx = if wings > 1 {
            let wing_size = ((total_blocks + wings - 1) / wings).max(1);
            let w_num = (block_idx / wing_size).min(wings - 1);
            let local = block_idx % wing_size;
            if w_num % 2 == 1 {
                wing_size.saturating_sub(1).saturating_sub(local)
            } else {
                local
            }
        } else {
            block_idx
        };

        let denom = if cfg.groups > 1 {
            (cfg.groups as usize).saturating_sub(1).max(1)
        } else if wings > 1 {
            ((total_blocks + wings - 1) / wings).saturating_sub(1).max(1)
        } else {
            total_blocks.saturating_sub(1).max(1)
        };

        let raw = if cfg.groups > 1 {
            ((winged_idx % (cfg.groups as usize)) as f32 / denom as f32).clamp(0.0, 1.0)
        } else {
            (winged_idx as f32 / denom as f32).clamp(0.0, 1.0)
        };
        out.push(if cfg.invert { 1.0 - raw } else { raw });
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum CliCommand {
    SelectNumbers(Vec<i32>),
    SelectAll,
    SetDimPct { target_nums: Option<Vec<i32>>, pct: u8 },
    SetColor { target_nums: Option<Vec<i32>>, r: u8, g: u8, b: u8, uv: u8, label: String },
    Blackout(bool),
    ToggleBlackout,
    FullOn,
    ClearSelection,
    CueGo,
    CueBack,
    CuePause,
    CueOffAll,
    StopAllFx,
    SetMaster(u8),
    SetBpm(f64),
    SetFadeMs(u32),
    SelectGroupIndex(usize),
    RunMacroIndex(usize),
    TriggerSceneIndex(usize),
    SwitchFaderPage(usize),
    Help,
}

fn parse_target_numbers(tok: &str, all_tokens: &[&str], idx: &mut usize) -> Option<Vec<i32>> {
    let up = tok.to_uppercase();
    if up == "ALL" {
        return None;
    }
    let mut nums = Vec::new();
    let mut push_range = |a: i32, b: i32| {
        let lo = a.min(b).max(1);
        let hi = a.max(b).min(256);
        for n in lo..=hi {
            if !nums.contains(&n) {
                nums.push(n);
            }
        }
    };

    // Handle "1+3+5" or single number
    for part in tok.split('+') {
        if let Ok(n) = part.parse::<i32>() {
            if n >= 1 && !nums.contains(&n) {
                nums.push(n);
            }
        } else {
            return None;
        }
    }

    // Check optional "THRU <end>"
    if *idx + 2 < all_tokens.len() && all_tokens[*idx + 1].eq_ignore_ascii_case("THRU") {
        if let (Some(&start), Ok(end)) = (nums.last(), all_tokens[*idx + 2].parse::<i32>()) {
            nums.pop();
            push_range(start, end);
            *idx += 2;
        }
    }

    if nums.is_empty() {
        None
    } else {
        Some(nums)
    }
}

fn parse_named_color(word: &str) -> Option<(u8, u8, u8, u8, &'static str)> {
    match word.to_uppercase().as_str() {
        "RED" | "ROJO" => Some((255, 36, 48, 0, "Rojo")),
        "GREEN" | "VERDE" => Some((36, 220, 96, 0, "Verde")),
        "BLUE" | "AZUL" => Some((28, 112, 255, 50, "Azul")),
        "CYAN" | "CIAN" => Some((0, 229, 255, 0, "Cyan")),
        "MAGENTA" | "PINK" | "ROSA" => Some((236, 72, 153, 35, "Magenta")),
        "AMBER" | "AMBAR" | "ORANGE" => Some((255, 152, 36, 0, "Ámbar")),
        "YELLOW" | "AMARILLO" => Some((255, 220, 40, 0, "Amarillo")),
        "WHITE" | "BLANCO" => Some((255, 246, 234, 0, "Blanco")),
        "WARM" | "CALIDO" => Some((255, 196, 120, 0, "Cálido")),
        "UV" | "VIOLET" => Some((95, 42, 255, 200, "UV")),
        _ => None,
    }
}

/// Parses grandMA3-like live console syntax into executable commands.
pub fn parse_ma3_command(input: &str) -> Result<CliCommand, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Comando vacío".to_string());
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let head = tokens[0].to_uppercase();

    match head.as_str() {
        "HELP" | "?" => return Ok(CliCommand::Help),
        "BO" | "BLACKOUT" => {
            if let Some(arg) = tokens.get(1) {
                return match arg.to_uppercase().as_str() {
                    "ON" | "1" => Ok(CliCommand::Blackout(true)),
                    "OFF" | "0" => Ok(CliCommand::Blackout(false)),
                    _ => Ok(CliCommand::ToggleBlackout),
                };
            }
            return Ok(CliCommand::ToggleBlackout);
        }
        "FULL" | "FULLON" => return Ok(CliCommand::FullOn),
        "CLEAR" | "CLR" => return Ok(CliCommand::ClearSelection),
        "GO" => return Ok(CliCommand::CueGo),
        "BACK" => return Ok(CliCommand::CueBack),
        "PAUSE" => return Ok(CliCommand::CuePause),
        "OFF" => {
            return match tokens.get(1).map(|s| s.to_uppercase()).as_deref() {
                Some("FX") => Ok(CliCommand::StopAllFx),
                Some("CL") | Some("CUE") | Some("CUELIST") => Ok(CliCommand::CueOffAll),
                Some("BO") => Ok(CliCommand::Blackout(false)),
                _ => Ok(CliCommand::CueOffAll),
            };
        }
        "MASTER" => {
            let v = tokens
                .get(1)
                .and_then(|s| s.parse::<f32>().ok())
                .ok_or_else(|| "Uso: MASTER 0..100".to_string())?;
            return Ok(CliCommand::SetMaster(v.round().clamp(0.0, 100.0) as u8));
        }
        "BPM" | "SPEED" => {
            let v = tokens
                .get(1)
                .and_then(|s| s.parse::<f64>().ok())
                .ok_or_else(|| "Uso: BPM 40..240".to_string())?;
            return Ok(CliCommand::SetBpm(v.clamp(40.0, 240.0)));
        }
        "FADE" => {
            let v = tokens
                .get(1)
                .and_then(|s| s.parse::<f32>().ok())
                .ok_or_else(|| "Uso: FADE <segundos>".to_string())?;
            return Ok(CliCommand::SetFadeMs((v.clamp(0.0, 20.0) * 1000.0).round() as u32));
        }
        "GROUP" | "GRP" => {
            let n = tokens
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| "Uso: GROUP <n>".to_string())?;
            return Ok(CliCommand::SelectGroupIndex(n.saturating_sub(1)));
        }
        "MACRO" | "MAC" => {
            let n = tokens
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| "Uso: MACRO <n>".to_string())?;
            return Ok(CliCommand::RunMacroIndex(n.saturating_sub(1)));
        }
        "SCENE" | "SC" | "ESC" => {
            let n = tokens
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| "Uso: SCENE <n>".to_string())?;
            return Ok(CliCommand::TriggerSceneIndex(n.saturating_sub(1)));
        }
        "PAGE" | "PG" => {
            let n = tokens
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| "Uso: PAGE 1..4".to_string())?;
            return Ok(CliCommand::SwitchFaderPage(n.clamp(1, FADER_PAGE_COUNT) - 1));
        }
        _ => {}
    }

    // Target-prefixed syntax: FIX 1.. | ALL .. | 1+3 .. | 1 THRU 4 ..
    let mut idx = if head == "FIX" || head == "FIXTURE" {
        if tokens.len() < 2 {
            return Err("Uso: FIX <n> [AT 0..100 | COLOR]".to_string());
        }
        1
    } else {
        0
    };

    let target_tok = tokens[idx];
    let is_all = target_tok.eq_ignore_ascii_case("ALL");
    let target_nums = if is_all {
        None
    } else {
        match parse_target_numbers(target_tok, &tokens, &mut idx) {
            Some(v) => Some(v),
            None => return Err(format!("Comando no reconocido: '{trimmed}' (escribe HELP)")),
        }
    };

    if idx + 1 >= tokens.len() {
        return Ok(match target_nums {
            Some(v) => CliCommand::SelectNumbers(v),
            None => CliCommand::SelectAll,
        });
    }

    let verb = tokens[idx + 1].to_uppercase();
    if verb == "AT" {
        let val_tok = tokens
            .get(idx + 2)
            .ok_or_else(|| "Falta valor tras AT (ej: AT 80, AT FULL, AT 0)".to_string())?;
        let vu = val_tok.to_uppercase();
        let pct = if vu == "FULL" {
            100
        } else if vu == "OFF" {
            0
        } else {
            val_tok
                .trim_end_matches('%')
                .parse::<f32>()
                .map_err(|_| format!("Valor AT inválido: '{val_tok}'"))?
                .round()
                .clamp(0.0, 100.0) as u8
        };
        return Ok(CliCommand::SetDimPct { target_nums, pct });
    }
    if verb == "FULL" {
        return Ok(CliCommand::SetDimPct { target_nums, pct: 100 });
    }
    if verb == "OFF" {
        return Ok(CliCommand::SetDimPct { target_nums, pct: 0 });
    }
    if let Some((r, g, b, uv, label)) = parse_named_color(&verb) {
        return Ok(CliCommand::SetColor {
            target_nums,
            r,
            g,
            b,
            uv,
            label: label.to_string(),
        });
    }

    Err(format!("Acción no reconocida: '{verb}' (usa AT, FULL, OFF o color)"))
}

pub fn format_wall_clock(unix_ms: i64, offset_hours: i32) -> String {
    let total_secs = (unix_ms / 1000) + offset_hours as i64 * 3600;
    let day_secs = total_secs.rem_euclid(86_400);
    let h = day_secs / 3600;
    let m = (day_secs % 3600) / 60;
    let s = day_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn format_mmss_d(ms: u64) -> String {
    let total_tenths = ms / 100;
    let tenths = total_tenths % 10;
    let total_secs = total_tenths / 10;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 100;
    format!("{mins:02}:{secs:02}.{tenths}")
}

pub fn format_mmss(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_thru_and_at() {
        let cmd = parse_ma3_command("1 THRU 4 AT 80").unwrap();
        assert_eq!(
            cmd,
            CliCommand::SetDimPct {
                target_nums: Some(vec![1, 2, 3, 4]),
                pct: 80
            }
        );
    }

    #[test]
    fn cli_parses_plus_and_color() {
        let cmd = parse_ma3_command("1+3 CYAN").unwrap();
        assert_eq!(
            cmd,
            CliCommand::SetColor {
                target_nums: Some(vec![1, 3]),
                r: 0,
                g: 229,
                b: 255,
                uv: 0,
                label: "Cyan".to_string()
            }
        );
    }

    #[test]
    fn cli_parses_transport_and_bpm() {
        assert_eq!(parse_ma3_command("go").unwrap(), CliCommand::CueGo);
        assert_eq!(parse_ma3_command("off fx").unwrap(), CliCommand::StopAllFx);
        assert_eq!(parse_ma3_command("BPM 128").unwrap(), CliCommand::SetBpm(128.0));
        assert_eq!(parse_ma3_command("page 3").unwrap(), CliCommand::SwitchFaderPage(2));
    }

    #[test]
    fn matricks_wings_symmetrical() {
        let p = compute_matricks_phases(4, MatricksConfig { groups: 0, blocks: 1, wings: 2, phase_deg: 180.0, invert: false });
        assert!((p[0] - 0.0).abs() < 1e-4);
        assert!((p[1] - 1.0).abs() < 1e-4);
        assert!((p[2] - 1.0).abs() < 1e-4);
        assert!((p[3] - 0.0).abs() < 1e-4);
    }

    #[test]
    fn clock_formats_correctly() {
        assert_eq!(format_mmss_d(65_400), "01:05.4");
        assert_eq!(format_wall_clock(0, 2), "02:00:00");
    }
}
