use crate::types::now_ms;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MidiMsgKind {
    Note,
    Cc,
    PitchBend,
}

impl MidiMsgKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Cc => "CC",
            Self::PitchBend => "PitchBend",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Note => "N",
            Self::Cc => "CC",
            Self::PitchBend => "PB",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MidiControlShape {
    Pad,
    Button,
    Knob,
    Fader,
    Crossfader,
}

impl MidiControlShape {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pad => "Pad",
            Self::Button => "Botón",
            Self::Knob => "Knob / Encoder",
            Self::Fader => "Fader vertical",
            Self::Crossfader => "Crossfader",
        }
    }

    pub fn is_continuous(self) -> bool {
        matches!(self, Self::Knob | Self::Fader | Self::Crossfader)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MidiButtonMode {
    Trigger,
    Toggle,
    Momentary,
}

impl MidiButtonMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trigger => "Disparo (Note On)",
            Self::Toggle => "Interruptor (Toggle)",
            Self::Momentary => "Momentáneo (Hold)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MidiAction {
    None,
    MasterDimmer,
    BlackoutToggle,
    FullOn,
    Bpm,
    TapTempo,
    FadeTime,
    CueGo,
    CueBack,
    CuePause,
    CueOff,
    StopAllFx,
    SceneIndex { index: usize },
    SceneId { scene_id: String },
    GroupSelectIndex { index: usize },
    GroupDimmerIndex { index: usize },
    GroupIdSelect { group_id: String },
    FaderLevel { slot: usize },
    FaderFlash { slot: usize },
    FaderPage { page: usize },
    MacroIndex { index: usize },
    ColorSwatch { index: usize },
    FxLevel { rack: String },
    SwitchTab { tab: usize },
}

impl Default for MidiAction {
    fn default() -> Self {
        Self::None
    }
}

impl MidiAction {
    pub fn kind_key(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::MasterDimmer => "master",
            Self::BlackoutToggle => "blackout",
            Self::FullOn => "full",
            Self::Bpm => "bpm",
            Self::TapTempo => "tap",
            Self::FadeTime => "fade",
            Self::CueGo => "cue-go",
            Self::CueBack => "cue-back",
            Self::CuePause => "cue-pause",
            Self::CueOff => "cue-off",
            Self::StopAllFx => "off-fx",
            Self::SceneIndex { .. } => "scene-idx",
            Self::SceneId { .. } => "scene-id",
            Self::GroupSelectIndex { .. } => "group-sel-idx",
            Self::GroupDimmerIndex { .. } => "group-dim-idx",
            Self::GroupIdSelect { .. } => "group-id",
            Self::FaderLevel { .. } => "fader-lvl",
            Self::FaderFlash { .. } => "fader-flash",
            Self::FaderPage { .. } => "fader-page",
            Self::MacroIndex { .. } => "macro-idx",
            Self::ColorSwatch { .. } => "color-swatch",
            Self::FxLevel { .. } => "fx-lvl",
            Self::SwitchTab { .. } => "switch-tab",
        }
    }

    pub fn from_kind_key(key: &str) -> Self {
        match key {
            "master" => Self::MasterDimmer,
            "blackout" => Self::BlackoutToggle,
            "full" => Self::FullOn,
            "bpm" => Self::Bpm,
            "tap" => Self::TapTempo,
            "fade" => Self::FadeTime,
            "cue-go" => Self::CueGo,
            "cue-back" => Self::CueBack,
            "cue-pause" => Self::CuePause,
            "cue-off" => Self::CueOff,
            "off-fx" => Self::StopAllFx,
            "scene-idx" => Self::SceneIndex { index: 0 },
            "scene-id" => Self::SceneId { scene_id: String::new() },
            "group-sel-idx" => Self::GroupSelectIndex { index: 0 },
            "group-dim-idx" => Self::GroupDimmerIndex { index: 0 },
            "group-id" => Self::GroupIdSelect { group_id: String::new() },
            "fader-lvl" => Self::FaderLevel { slot: 0 },
            "fader-flash" => Self::FaderFlash { slot: 0 },
            "fader-page" => Self::FaderPage { page: 0 },
            "macro-idx" => Self::MacroIndex { index: 0 },
            "color-swatch" => Self::ColorSwatch { index: 0 },
            "fx-lvl" => Self::FxLevel { rack: "color".to_string() },
            "switch-tab" => Self::SwitchTab { tab: 0 },
            _ => Self::None,
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            Self::None => "Sin asignar".into(),
            Self::MasterDimmer => "Master Dimmer (0-100%)".into(),
            Self::BlackoutToggle => "Blackout (Toggle)".into(),
            Self::FullOn => "Full On".into(),
            Self::Bpm => "BPM global (40-240)".into(),
            Self::TapTempo => "Tap Tempo".into(),
            Self::FadeTime => "Tiempo de Fade (0-10s)".into(),
            Self::CueGo => "Cue GO".into(),
            Self::CueBack => "Cue BACK".into(),
            Self::CuePause => "Cue PAUSE".into(),
            Self::CueOff => "Cue OFF".into(),
            Self::StopAllFx => "Detener todos los FX".into(),
            Self::SceneIndex { index } => format!("Escena #{}", index + 1),
            Self::SceneId { scene_id } => format!("Escena ({scene_id})"),
            Self::GroupSelectIndex { index } => format!("Seleccionar Grupo G{}", index + 1),
            Self::GroupDimmerIndex { index } => format!("Dimmer Grupo G{}", index + 1),
            Self::GroupIdSelect { group_id } => format!("Grupo ({group_id})"),
            Self::FaderLevel { slot } => format!("Fader MA3 {} (nivel)", slot + 1),
            Self::FaderFlash { slot } => format!("Fader MA3 {} (flash)", slot + 1),
            Self::FaderPage { page } => format!("Página Faders P{}", page + 1),
            Self::MacroIndex { index } => format!("Macro M{}", index + 1),
            Self::ColorSwatch { index } => format!("Color rápido {}", index + 1),
            Self::FxLevel { rack } => format!("Nivel FX ({})", rack.to_uppercase()),
            Self::SwitchTab { tab } => format!("Ir a pestaña F{}", tab + 1),
        }
    }

    pub fn short_badge(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::MasterDimmer => "MST".into(),
            Self::BlackoutToggle => "BO".into(),
            Self::FullOn => "FL".into(),
            Self::Bpm => "BPM".into(),
            Self::TapTempo => "TAP".into(),
            Self::FadeTime => "FADE".into(),
            Self::CueGo => "GO".into(),
            Self::CueBack => "BACK".into(),
            Self::CuePause => "PAUS".into(),
            Self::CueOff => "OFF".into(),
            Self::StopAllFx => "XFX".into(),
            Self::SceneIndex { index } => format!("S{}", index + 1),
            Self::SceneId { .. } => "SCN".into(),
            Self::GroupSelectIndex { index } => format!("G{}", index + 1),
            Self::GroupDimmerIndex { index } => format!("GD{}", index + 1),
            Self::GroupIdSelect { .. } => "GRP".into(),
            Self::FaderLevel { slot } => format!("F{}", slot + 1),
            Self::FaderFlash { slot } => format!("FL{}", slot + 1),
            Self::FaderPage { page } => format!("P{}", page + 1),
            Self::MacroIndex { index } => format!("M{}", index + 1),
            Self::ColorSwatch { index } => format!("C{}", index + 1),
            Self::FxLevel { rack } => match rack.as_str() {
                "color" => "FXC".into(),
                "move" => "FXM".into(),
                "beam" => "FXB".into(),
                "optics" => "FXO".into(),
                _ => "FX".into(),
            },
            Self::SwitchTab { tab } => format!("F{}T", tab + 1),
        }
    }

    pub fn is_assigned(&self) -> bool {
        !matches!(self, Self::None)
    }
}

pub const MIDI_ACTION_KINDS: &[(&str, &str)] = &[
    ("none", "Sin asignar"),
    ("master", "Master Dimmer"),
    ("blackout", "Blackout (Toggle)"),
    ("full", "Full On"),
    ("bpm", "BPM (40-240)"),
    ("tap", "Tap Tempo"),
    ("fade", "Tiempo de Fade"),
    ("cue-go", "Cue GO"),
    ("cue-back", "Cue BACK"),
    ("cue-pause", "Cue PAUSE"),
    ("cue-off", "Cue OFF"),
    ("off-fx", "Detener FX"),
    ("scene-idx", "Escena por #"),
    ("scene-id", "Escena específica"),
    ("group-sel-idx", "Selec. Grupo G#"),
    ("group-dim-idx", "Dimmer Grupo G#"),
    ("group-id", "Grupo específico"),
    ("fader-lvl", "Fader MA3 (Nivel)"),
    ("fader-flash", "Fader MA3 (Flash)"),
    ("fader-page", "Página Faders"),
    ("macro-idx", "Macro M#"),
    ("color-swatch", "Color rápido"),
    ("fx-lvl", "Nivel FX Rack"),
    ("switch-tab", "Cambiar pestaña F1-F7"),
];

pub const MIDI_COLOR_SWATCH_LABELS: &[&str] = &[
    "Neutro",
    "Cálido",
    "Ámbar",
    "Hielo",
    "Azul",
    "UV",
    "Magenta",
    "Rojo",
];

fn default_led_color() -> String {
    "#00E5FF".to_string()
}

fn default_button_mode() -> MidiButtonMode {
    MidiButtonMode::Trigger
}

fn default_aspect() -> f32 {
    1.72
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiControlBinding {
    pub id: String,
    pub label: String,
    pub shape: MidiControlShape,
    /// Normalized coordinates inside the machine chassis preview (0.0..=1.0).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// MIDI channel (0..=15; displayed as 1..=16).
    pub channel: u8,
    pub msg_kind: MidiMsgKind,
    /// Note or CC number (0..=127).
    pub number: u8,
    #[serde(default)]
    pub action: MidiAction,
    #[serde(default = "default_button_mode")]
    pub button_mode: MidiButtonMode,
    #[serde(default)]
    pub invert: bool,
    #[serde(default = "default_led_color")]
    pub led_color_hex: String,
    #[serde(default)]
    pub group_section: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiMachineProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub port_hint: String,
    #[serde(default = "default_aspect")]
    pub aspect_ratio: f32,
    #[serde(default)]
    pub builtin_template: Option<String>,
    #[serde(default)]
    pub controls: Vec<MidiControlBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiStorePersisted {
    #[serde(default)]
    pub machines: Vec<MidiMachineProfile>,
    #[serde(default)]
    pub active_machine_id: Option<String>,
    #[serde(default)]
    pub selected_in_port: Option<String>,
    #[serde(default)]
    pub selected_out_port: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub send_led_feedback: bool,
}

impl Default for MidiStorePersisted {
    fn default() -> Self {
        let mk1 = apc40_mk1_preset();
        let mk2 = apc40_mk2_preset();
        let active_id = mk2.id.clone();
        Self {
            machines: vec![mk1, mk2],
            active_machine_id: Some(active_id),
            selected_in_port: None,
            selected_out_port: None,
            enabled: true,
            send_led_feedback: true,
        }
    }
}

impl MidiStorePersisted {
    pub fn load_from_path(path: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(mut parsed) = serde_json::from_str::<Self>(&text) {
                if parsed.machines.is_empty() {
                    parsed.machines = vec![apc40_mk1_preset(), apc40_mk2_preset()];
                }
                if parsed
                    .active_machine_id
                    .as_deref()
                    .map(|id| !parsed.machines.iter().any(|m| m.id == id))
                    .unwrap_or(true)
                {
                    parsed.active_machine_id = parsed.machines.first().map(|m| m.id.clone());
                }
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Error serializando mapeos MIDI: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("Error guardando mapeos MIDI: {e}"))
    }

    pub fn active_machine(&self) -> Option<&MidiMachineProfile> {
        let aid = self.active_machine_id.as_deref()?;
        self.machines.iter().find(|m| m.id == aid)
    }

    pub fn active_machine_mut(&mut self) -> Option<&mut MidiMachineProfile> {
        let aid = self.active_machine_id.clone()?;
        self.machines.iter_mut().find(|m| m.id == aid)
    }

    pub fn next_machine_id(&self, prefix: &str) -> String {
        let base = format!("{prefix}-{}", now_ms());
        if !self.machines.iter().any(|m| m.id == base) {
            return base;
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{base}-{n}");
            if !self.machines.iter().any(|m| m.id == cand) {
                return cand;
            }
            n += 1;
        }
    }

    /// Reassigns an existing hardware control matching `ev` on the active machine
    /// (preserving its preview geometry & LED color), or creates a new control if unseen.
    /// Returns `Some((control_id, created_new))`.
    pub fn bind_incoming_to_action(
        &mut self,
        ev: &IncomingMidiMsg,
        action: MidiAction,
        label: &str,
    ) -> Option<(String, bool)> {
        let m = self.active_machine_mut()?;
        let button_mode = if matches!(action, MidiAction::BlackoutToggle | MidiAction::CuePause) {
            MidiButtonMode::Toggle
        } else if matches!(action, MidiAction::FaderFlash { .. }) {
            MidiButtonMode::Momentary
        } else {
            MidiButtonMode::Trigger
        };

        if let Some(ctrl) = m.controls.iter_mut().find(|c| {
            c.channel == ev.channel
                && c.msg_kind == ev.msg_kind
                && (ev.msg_kind == MidiMsgKind::PitchBend || c.number == ev.number)
        }) {
            ctrl.action = action;
            if !ctrl.shape.is_continuous() {
                ctrl.button_mode = button_mode;
            }
            return Some((ctrl.id.clone(), false));
        }

        let idx = m.controls.len();
        let col = (idx % 12) as f32;
        let row = ((idx / 12) % 4) as f32;
        let is_cont = matches!(ev.msg_kind, MidiMsgKind::Cc | MidiMsgKind::PitchBend);
        let id = format!(
            "ws-learn-{}-{}-{}-{}",
            ev.channel,
            ev.msg_kind.short().to_lowercase(),
            ev.number,
            now_ms()
        );
        let new_ctrl = MidiControlBinding {
            id: id.clone(),
            label: if label.trim().is_empty() {
                action.display_name()
            } else {
                label.trim().to_string()
            },
            shape: if is_cont {
                MidiControlShape::Fader
            } else {
                MidiControlShape::Pad
            },
            x: (0.04 + col * 0.075).clamp(0.02, 0.90),
            y: (0.08 + row * 0.21).clamp(0.04, 0.80),
            w: 0.06,
            h: if is_cont { 0.17 } else { 0.10 },
            channel: ev.channel,
            msg_kind: ev.msg_kind,
            number: ev.number,
            action,
            button_mode,
            invert: false,
            led_color_hex: if is_cont {
                "#FACC15".to_string()
            } else {
                "#00E5FF".to_string()
            },
            group_section: "Workspace Learn".to_string(),
        };
        m.controls.push(new_ctrl);
        Some((id, true))
    }

    /// Clears `action` from any control bound to it in the active machine.
    pub fn unbind_action(&mut self, action: &MidiAction) -> usize {
        let Some(m) = self.active_machine_mut() else {
            return 0;
        };
        let mut count = 0usize;
        for ctrl in &mut m.controls {
            if &ctrl.action == action {
                ctrl.action = MidiAction::None;
                count += 1;
            }
        }
        count
    }
}

/// Snapshot of active Workspace MIDI Learn state passed cleanly into UI views.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceMidiLearn {
    pub active: bool,
    pub armed: Option<(MidiAction, String)>,
    pub bound_badges: Vec<(MidiAction, String)>,
    pub machine_name: String,
    pub connected: bool,
}

impl WorkspaceMidiLearn {
    pub fn from_store(
        store: &MidiStorePersisted,
        active: bool,
        armed: Option<(MidiAction, String)>,
        connected: bool,
    ) -> Self {
        let (machine_name, bound_badges) = if let Some(m) = store.active_machine() {
            let badges = m
                .controls
                .iter()
                .filter(|c| c.action.is_assigned())
                .map(|c| (c.action.clone(), Self::short_code(c)))
                .collect();
            (m.name.clone(), badges)
        } else {
            ("Sin máquina MIDI".to_string(), Vec::new())
        };
        Self {
            active,
            armed,
            bound_badges,
            machine_name,
            connected,
        }
    }

    pub fn short_code(c: &MidiControlBinding) -> String {
        match c.msg_kind {
            MidiMsgKind::PitchBend => "PB".to_string(),
            _ => format!("{}{}", c.msg_kind.short(), c.number),
        }
    }

    pub fn badge_for(&self, action: &MidiAction) -> Option<&str> {
        self.bound_badges
            .iter()
            .find(|(a, _)| a == action)
            .map(|(_, code)| code.as_str())
    }

    pub fn is_armed(&self, action: &MidiAction) -> bool {
        self.armed
            .as_ref()
            .map(|(a, _)| a == action)
            .unwrap_or(false)
    }

    pub fn armed_is_bound(&self) -> bool {
        self.armed
            .as_ref()
            .and_then(|(a, _)| self.badge_for(a))
            .is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomingMidiMsg {
    pub channel: u8,
    pub msg_kind: MidiMsgKind,
    pub number: u8,
    /// Normalized MIDI value (0..=127). Note Off has value 0.
    pub value: u8,
    pub is_note_off: bool,
}

impl IncomingMidiMsg {
    pub fn format_short(&self) -> String {
        format!(
            "CH {} · {} {} = {}",
            self.channel + 1,
            self.msg_kind.short(),
            self.number,
            self.value
        )
    }
}

pub fn parse_raw_midi(bytes: &[u8]) -> Option<IncomingMidiMsg> {
    if bytes.is_empty() {
        return None;
    }
    let status = bytes[0];
    let msg_type = status & 0xF0;
    let channel = status & 0x0F;
    match msg_type {
        // Note Off
        0x80 => {
            if bytes.len() < 3 {
                return None;
            }
            Some(IncomingMidiMsg {
                channel,
                msg_kind: MidiMsgKind::Note,
                number: bytes[1] & 0x7F,
                value: 0,
                is_note_off: true,
            })
        }
        // Note On (velocity 0 treated as Note Off)
        0x90 => {
            if bytes.len() < 3 {
                return None;
            }
            let vel = bytes[2] & 0x7F;
            Some(IncomingMidiMsg {
                channel,
                msg_kind: MidiMsgKind::Note,
                number: bytes[1] & 0x7F,
                value: vel,
                is_note_off: vel == 0,
            })
        }
        // Control Change
        0xB0 => {
            if bytes.len() < 3 {
                return None;
            }
            Some(IncomingMidiMsg {
                channel,
                msg_kind: MidiMsgKind::Cc,
                number: bytes[1] & 0x7F,
                value: bytes[2] & 0x7F,
                is_note_off: false,
            })
        }
        // Pitch Bend (MSB used as 0..127)
        0xE0 => {
            if bytes.len() < 3 {
                return None;
            }
            Some(IncomingMidiMsg {
                channel,
                msg_kind: MidiMsgKind::PitchBend,
                number: 0,
                value: bytes[2] & 0x7F,
                is_note_off: false,
            })
        }
        _ => None,
    }
}

pub fn find_matching_control_indices(
    profile: &MidiMachineProfile,
    msg: &IncomingMidiMsg,
) -> Vec<usize> {
    profile
        .controls
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.channel == msg.channel
                && c.msg_kind == msg.msg_kind
                && (msg.msg_kind == MidiMsgKind::PitchBend || c.number == msg.number)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Akai SysEx messages to unlock direct LED control on APC40 Mk1 & Mk2.
/// Modes: `0x40` = Generic, `0x41` = Ableton Live, `0x42` = Alternate Ableton (full host LED control).
pub fn apc40_mode_sysex(template: Option<&str>, mode: u8) -> Option<Vec<u8>> {
    let product_id = match template {
        Some("apc40_mk1") => 0x73,
        Some("apc40_mk2") => 0x29,
        _ => return None,
    };
    Some(vec![
        0xF0, 0x47, 0x7F, product_id, 0x60, 0x00, 0x04, mode, 0x08, 0x02, 0x01, 0xF7,
    ])
}

#[allow(clippy::too_many_arguments)]
fn make_ctrl(
    id: &str,
    label: &str,
    shape: MidiControlShape,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    channel: u8,
    msg_kind: MidiMsgKind,
    number: u8,
    action: MidiAction,
    led_color_hex: &str,
    section: &str,
) -> MidiControlBinding {
    let button_mode = if matches!(action, MidiAction::BlackoutToggle | MidiAction::CuePause) {
        MidiButtonMode::Toggle
    } else if matches!(action, MidiAction::FaderFlash { .. }) {
        MidiButtonMode::Momentary
    } else {
        MidiButtonMode::Trigger
    };
    MidiControlBinding {
        id: id.to_string(),
        label: label.to_string(),
        shape,
        x,
        y,
        w,
        h,
        channel,
        msg_kind,
        number,
        action,
        button_mode,
        invert: false,
        led_color_hex: led_color_hex.to_string(),
        group_section: section.to_string(),
    }
}

/// Akai APC40 Mk1 built-in layout & default lighting console mapping.
pub fn apc40_mk1_preset() -> MidiMachineProfile {
    let mut controls = Vec::new();
    let pad_colors = ["#22C55E", "#22C55E", "#00E5FF", "#FACC15", "#A855F7"];

    // 8×5 Clip Launch matrix (Note 0x35..0x39 on Ch 0..7)
    for row in 0..5usize {
        for col in 0..8usize {
            let note = 0x35 + row as u8;
            let action = match row {
                0 => MidiAction::SceneIndex { index: col },
                1 => MidiAction::SceneIndex { index: 8 + col },
                2 => MidiAction::ColorSwatch { index: col },
                3 => MidiAction::GroupSelectIndex { index: col },
                _ => MidiAction::MacroIndex { index: col },
            };
            controls.push(make_ctrl(
                &format!("mk1-pad-r{row}-c{col}"),
                &format!("Clip R{} C{}", row + 1, col + 1),
                MidiControlShape::Pad,
                0.035 + col as f32 * 0.064,
                0.08 + row as f32 * 0.086,
                0.056,
                0.072,
                col as u8,
                MidiMsgKind::Note,
                note,
                action,
                pad_colors[row],
                "Matrix",
            ));
        }
    }

    // Scene Launch buttons (5 vertical, Note 0x52..0x56 Ch 0)
    let scene_actions = [
        ("Cue GO", MidiAction::CueGo, "#22C55E"),
        ("Cue BACK", MidiAction::CueBack, "#FACC15"),
        ("Cue PAUSE", MidiAction::CuePause, "#F59E0B"),
        ("Cue OFF", MidiAction::CueOff, "#EF4444"),
        ("Stop FX", MidiAction::StopAllFx, "#A855F7"),
    ];
    for (row, (lbl, act, col_hex)) in scene_actions.into_iter().enumerate() {
        controls.push(make_ctrl(
            &format!("mk1-scene-{row}"),
            lbl,
            MidiControlShape::Button,
            0.555,
            0.08 + row as f32 * 0.086,
            0.048,
            0.072,
            0,
            MidiMsgKind::Note,
            0x52 + row as u8,
            act,
            col_hex,
            "Scene Launch",
        ));
    }

    // Clip Stop row (Note 0x34 Ch 0..7)
    for col in 0..8usize {
        controls.push(make_ctrl(
            &format!("mk1-stop-{col}"),
            &format!("Stop {}", col + 1),
            MidiControlShape::Button,
            0.035 + col as f32 * 0.064,
            0.525,
            0.056,
            0.042,
            col as u8,
            MidiMsgKind::Note,
            0x34,
            MidiAction::FaderFlash { slot: col },
            "#EF4444",
            "Track",
        ));
    }

    // Track Select row (Note 0x33 Ch 0..7)
    for col in 0..8usize {
        let act = if col < 4 {
            MidiAction::FaderPage { page: col }
        } else {
            MidiAction::None
        };
        controls.push(make_ctrl(
            &format!("mk1-sel-{col}"),
            &format!("Select {}", col + 1),
            MidiControlShape::Button,
            0.035 + col as f32 * 0.064,
            0.580,
            0.056,
            0.042,
            col as u8,
            MidiMsgKind::Note,
            0x33,
            act,
            "#F59E0B",
            "Track",
        ));
    }

    // Activator / Solo / Rec Arm rows
    let strip_rows = [
        ("act", "Act", 0x32, 0.635, "#FACC15"),
        ("solo", "Solo", 0x31, 0.685, "#00E5FF"),
        ("arm", "Arm", 0x30, 0.735, "#EF4444"),
    ];
    for (prefix, title, note, y, col_hex) in strip_rows {
        for col in 0..8usize {
            controls.push(make_ctrl(
                &format!("mk1-{prefix}-{col}"),
                &format!("{title} {}", col + 1),
                MidiControlShape::Button,
                0.035 + col as f32 * 0.064,
                y,
                0.056,
                0.038,
                col as u8,
                MidiMsgKind::Note,
                note,
                MidiAction::None,
                col_hex,
                "Track",
            ));
        }
    }

    // 8 Channel Faders (CC 0x07 Ch 0..7 -> MA3 Faders 1..8)
    for col in 0..8usize {
        controls.push(make_ctrl(
            &format!("mk1-fader-{col}"),
            &format!("Fader {}", col + 1),
            MidiControlShape::Fader,
            0.039 + col as f32 * 0.064,
            0.788,
            0.048,
            0.185,
            col as u8,
            MidiMsgKind::Cc,
            0x07,
            MidiAction::FaderLevel { slot: col },
            "#22C55E",
            "Faders",
        ));
    }

    // Master Fader (CC 0x0E Ch 0)
    controls.push(make_ctrl(
        "mk1-master",
        "Master Fader",
        MidiControlShape::Fader,
        0.555,
        0.788,
        0.048,
        0.185,
        0,
        MidiMsgKind::Cc,
        0x0E,
        MidiAction::MasterDimmer,
        "#FACC15",
        "Master",
    ));

    // Cue Level Knob (CC 0x2F Ch 0)
    controls.push(make_ctrl(
        "mk1-cue-lvl",
        "Cue Level",
        MidiControlShape::Knob,
        0.554,
        0.560,
        0.052,
        0.088,
        0,
        MidiMsgKind::Cc,
        0x2F,
        MidiAction::Bpm,
        "#00E5FF",
        "Master",
    ));

    // Crossfader (CC 0x0F Ch 0)
    controls.push(make_ctrl(
        "mk1-xfade",
        "Crossfader",
        MidiControlShape::Crossfader,
        0.655,
        0.878,
        0.220,
        0.072,
        0,
        MidiMsgKind::Cc,
        0x0F,
        MidiAction::FadeTime,
        "#F59E0B",
        "Master",
    ));

    // Right Top: Track Control Knobs 2×4 (CC 0x30..0x37 Ch 0 -> Group Dimmers)
    for i in 0..8usize {
        let r = i / 4;
        let c = i % 4;
        controls.push(make_ctrl(
            &format!("mk1-tknob-{i}"),
            &format!("Track K{}", i + 1),
            MidiControlShape::Knob,
            0.650 + c as f32 * 0.080,
            0.095 + r as f32 * 0.145,
            0.064,
            0.112,
            0,
            MidiMsgKind::Cc,
            0x30 + i as u8,
            MidiAction::GroupDimmerIndex { index: i },
            "#00E5FF",
            "Track Control",
        ));
    }

    // Right Middle: Device Control Knobs 2×4 (CC 0x10..0x17 Ch 0 -> FX Racks)
    let dev_actions = [
        ("FX Color", MidiAction::FxLevel { rack: "color".into() }, "#EC4899"),
        ("FX Move", MidiAction::FxLevel { rack: "move".into() }, "#00E5FF"),
        ("FX Beam", MidiAction::FxLevel { rack: "beam".into() }, "#22C55E"),
        ("FX Óptica", MidiAction::FxLevel { rack: "optics".into() }, "#A855F7"),
        ("BPM", MidiAction::Bpm, "#FACC15"),
        ("Fade", MidiAction::FadeTime, "#F59E0B"),
        ("Master", MidiAction::MasterDimmer, "#FACC15"),
        ("Device K8", MidiAction::None, "#94A3B8"),
    ];
    for (i, (lbl, act, col_hex)) in dev_actions.into_iter().enumerate() {
        let r = i / 4;
        let c = i % 4;
        controls.push(make_ctrl(
            &format!("mk1-dknob-{i}"),
            lbl,
            MidiControlShape::Knob,
            0.650 + c as f32 * 0.080,
            0.440 + r as f32 * 0.145,
            0.064,
            0.112,
            0,
            MidiMsgKind::Cc,
            0x10 + i as u8,
            act,
            col_hex,
            "Device Control",
        ));
    }

    // Transport / Utility buttons (bottom right)
    let transport = [
        ("play", "PLAY / GO", 0x5B, MidiAction::CueGo, "#22C55E"),
        ("stop", "BLACKOUT", 0x5C, MidiAction::BlackoutToggle, "#EF4444"),
        ("rec", "FULL ON", 0x5D, MidiAction::FullOn, "#FACC15"),
        ("tap", "TAP TEMPO", 0x63, MidiAction::TapTempo, "#00E5FF"),
    ];
    for (i, (id_sfx, lbl, note, act, col_hex)) in transport.into_iter().enumerate() {
        controls.push(make_ctrl(
            &format!("mk1-tr-{id_sfx}"),
            lbl,
            MidiControlShape::Button,
            0.650 + i as f32 * 0.080,
            0.745,
            0.068,
            0.070,
            0,
            MidiMsgKind::Note,
            note,
            act,
            col_hex,
            "Transport",
        ));
    }

    MidiMachineProfile {
        id: "machine-apc40-mk1".into(),
        name: "Akai APC40 Mk1".into(),
        vendor: "Akai Pro".into(),
        description: "Mapa oficial APC40 Mk1 (8x5 matrix, 8+1 faders, Track & Device knobs, Scene Launch y Transport).".into(),
        port_hint: "APC40".into(),
        aspect_ratio: 1.78,
        builtin_template: Some("apc40_mk1".into()),
        controls,
    }
}

/// Akai APC40 Mk2 built-in layout & default lighting console mapping.
pub fn apc40_mk2_preset() -> MidiMachineProfile {
    let mut controls = Vec::new();

    // Top row: 8 Track/Pan Knobs (CC 0x30..0x37 Ch 0 -> Group Dimmers 1..8)
    for col in 0..8usize {
        controls.push(make_ctrl(
            &format!("mk2-tknob-{col}"),
            &format!("Track K{}", col + 1),
            MidiControlShape::Knob,
            0.032 + col as f32 * 0.072,
            0.045,
            0.058,
            0.098,
            0,
            MidiMsgKind::Cc,
            0x30 + col as u8,
            MidiAction::GroupDimmerIndex { index: col },
            "#00E5FF",
            "Track Knobs",
        ));
    }

    // Top right: Tempo knob (CC 0x0D Ch 0 -> BPM)
    controls.push(make_ctrl(
        "mk2-tempo",
        "Tempo",
        MidiControlShape::Knob,
        0.625,
        0.045,
        0.058,
        0.098,
        0,
        MidiMsgKind::Cc,
        0x0D,
        MidiAction::Bpm,
        "#FACC15",
        "Transport",
    ));

    // Top far-right: Transport + Tap (Play 0x5B, Rec 0x5D, Session 0x66, Tap 0x63)
    let top_right = [
        ("play", "PLAY / GO", 0x5B, 0.720, MidiAction::CueGo, "#22C55E"),
        ("rec", "BLACKOUT", 0x5D, 0.790, MidiAction::BlackoutToggle, "#EF4444"),
        ("sess", "FULL ON", 0x66, 0.860, MidiAction::FullOn, "#FACC15"),
        ("tap", "TAP", 0x63, 0.922, MidiAction::TapTempo, "#00E5FF"),
    ];
    for (sfx, lbl, note, x, act, col_hex) in top_right {
        controls.push(make_ctrl(
            &format!("mk2-tr-{sfx}"),
            lbl,
            MidiControlShape::Button,
            x,
            0.062,
            0.058,
            0.064,
            0,
            MidiMsgKind::Note,
            note,
            act,
            col_hex,
            "Transport",
        ));
    }

    // 8×5 RGB Clip Launch Matrix (APC40 Mk2: top row is 0x20..0x27, bottom row is 0x00..0x07 on Ch 0)
    let pad_colors = ["#22C55E", "#3B82F6", "#00E5FF", "#FACC15", "#EC4899"];
    for row in 0..5usize {
        for col in 0..8usize {
            let note = ((4 - row) as u8) * 8 + col as u8;
            let action = match row {
                0 => MidiAction::SceneIndex { index: col },
                1 => MidiAction::SceneIndex { index: 8 + col },
                2 => MidiAction::ColorSwatch { index: col },
                3 => MidiAction::GroupSelectIndex { index: col },
                _ => MidiAction::MacroIndex { index: col },
            };
            controls.push(make_ctrl(
                &format!("mk2-pad-r{row}-c{col}"),
                &format!("Pad R{} C{}", row + 1, col + 1),
                MidiControlShape::Pad,
                0.030 + col as f32 * 0.072,
                0.175 + row as f32 * 0.078,
                0.064,
                0.066,
                0,
                MidiMsgKind::Note,
                note,
                action,
                pad_colors[row],
                "RGB Matrix",
            ));
        }
    }

    // Scene Launch Column (5 buttons, Note 0x52..0x56 Ch 0)
    let scene_btns = [
        ("Cue GO", MidiAction::CueGo, "#22C55E"),
        ("Cue BACK", MidiAction::CueBack, "#FACC15"),
        ("Cue PAUSE", MidiAction::CuePause, "#F59E0B"),
        ("Cue OFF", MidiAction::CueOff, "#EF4444"),
        ("Stop FX", MidiAction::StopAllFx, "#A855F7"),
    ];
    for (row, (lbl, act, col_hex)) in scene_btns.into_iter().enumerate() {
        controls.push(make_ctrl(
            &format!("mk2-scene-{row}"),
            lbl,
            MidiControlShape::Button,
            0.620,
            0.175 + row as f32 * 0.078,
            0.056,
            0.066,
            0,
            MidiMsgKind::Note,
            0x52 + row as u8,
            act,
            col_hex,
            "Scene Launch",
        ));
    }

    // Right: 8 Device Control Knobs (2×4 grid, CC 0x10..0x17 Ch 0)
    let dev_actions = [
        ("FX Color", MidiAction::FxLevel { rack: "color".into() }, "#EC4899"),
        ("FX Move", MidiAction::FxLevel { rack: "move".into() }, "#00E5FF"),
        ("FX Beam", MidiAction::FxLevel { rack: "beam".into() }, "#22C55E"),
        ("FX Óptica", MidiAction::FxLevel { rack: "optics".into() }, "#A855F7"),
        ("BPM", MidiAction::Bpm, "#FACC15"),
        ("Fade", MidiAction::FadeTime, "#F59E0B"),
        ("Master", MidiAction::MasterDimmer, "#FACC15"),
        ("Device K8", MidiAction::None, "#94A3B8"),
    ];
    for (i, (lbl, act, col_hex)) in dev_actions.into_iter().enumerate() {
        let r = i / 4;
        let c = i % 4;
        controls.push(make_ctrl(
            &format!("mk2-dknob-{i}"),
            lbl,
            MidiControlShape::Knob,
            0.708 + c as f32 * 0.068,
            0.195 + r as f32 * 0.145,
            0.058,
            0.105,
            0,
            MidiMsgKind::Cc,
            0x10 + i as u8,
            act,
            col_hex,
            "Device Control",
        ));
    }

    // Clip Stop row (Note 0x34 Ch 0..7)
    for col in 0..8usize {
        controls.push(make_ctrl(
            &format!("mk2-stop-{col}"),
            &format!("Stop {}", col + 1),
            MidiControlShape::Button,
            0.030 + col as f32 * 0.072,
            0.576,
            0.064,
            0.036,
            col as u8,
            MidiMsgKind::Note,
            0x34,
            MidiAction::FaderFlash { slot: col },
            "#EF4444",
            "Track",
        ));
    }

    // Stop All Clips button next to Stop row (Note 0x51 Ch 0)
    controls.push(make_ctrl(
        "mk2-stop-all",
        "Stop All",
        MidiControlShape::Button,
        0.620,
        0.576,
        0.056,
        0.036,
        0,
        MidiMsgKind::Note,
        0x51,
        MidiAction::StopAllFx,
        "#EF4444",
        "Scene Launch",
    ));

    // Track buttons (Select 0x33, Activator 0x32, Solo 0x31, Arm 0x30)
    let strip_rows = [
        ("sel", "Sel", 0x33, 0.624, "#F59E0B"),
        ("act", "Act", 0x32, 0.666, "#FACC15"),
        ("solo", "Solo", 0x31, 0.708, "#00E5FF"),
        ("arm", "Arm", 0x30, 0.750, "#EF4444"),
    ];
    for (prefix, title, note, y, col_hex) in strip_rows {
        for col in 0..8usize {
            let act = if prefix == "sel" && col < 4 {
                MidiAction::FaderPage { page: col }
            } else {
                MidiAction::None
            };
            controls.push(make_ctrl(
                &format!("mk2-{prefix}-{col}"),
                &format!("{title} {}", col + 1),
                MidiControlShape::Button,
                0.030 + col as f32 * 0.072,
                y,
                0.064,
                0.034,
                col as u8,
                MidiMsgKind::Note,
                note,
                act,
                col_hex,
                "Track",
            ));
        }
    }

    // 8 Track Faders (CC 0x07 Ch 0..7 -> MA3 Faders 1..8)
    for col in 0..8usize {
        controls.push(make_ctrl(
            &format!("mk2-fader-{col}"),
            &format!("Fader {}", col + 1),
            MidiControlShape::Fader,
            0.038 + col as f32 * 0.072,
            0.798,
            0.048,
            0.172,
            col as u8,
            MidiMsgKind::Cc,
            0x07,
            MidiAction::FaderLevel { slot: col },
            "#22C55E",
            "Faders",
        ));
    }

    // Cue Level Knob (CC 0x2F Ch 0)
    controls.push(make_ctrl(
        "mk2-cue-lvl",
        "Cue Level",
        MidiControlShape::Knob,
        0.720,
        0.530,
        0.058,
        0.100,
        0,
        MidiMsgKind::Cc,
        0x2F,
        MidiAction::FadeTime,
        "#00E5FF",
        "Master",
    ));

    // Crossfader (CC 0x0F Ch 0)
    controls.push(make_ctrl(
        "mk2-xfade",
        "Crossfader",
        MidiControlShape::Crossfader,
        0.720,
        0.840,
        0.240,
        0.088,
        0,
        MidiMsgKind::Cc,
        0x0F,
        MidiAction::FadeTime,
        "#F59E0B",
        "Master",
    ));

    // Master Fader (CC 0x0E Ch 0)
    controls.push(make_ctrl(
        "mk2-master",
        "Master",
        MidiControlShape::Fader,
        0.624,
        0.798,
        0.048,
        0.172,
        0,
        MidiMsgKind::Cc,
        0x0E,
        MidiAction::MasterDimmer,
        "#FACC15",
        "Master",
    ));

    MidiMachineProfile {
        id: "machine-apc40-mk2".into(),
        name: "Akai APC40 Mk2".into(),
        vendor: "Akai Pro".into(),
        description: "Mapa oficial APC40 mkII (8x5 pads RGB, 8 Track knobs arriba, 8 Device knobs, 8+1 faders, Tempo y Crossfader).".into(),
        port_hint: "APC40 mkII".into(),
        aspect_ratio: 1.66,
        builtin_template: Some("apc40_mk2".into()),
        controls,
    }
}

/// Compact generic 8-fader + 8-button MIDI controller template.
pub fn generic_8_fader_preset(id: String) -> MidiMachineProfile {
    let mut controls = Vec::new();
    for i in 0..8usize {
        controls.push(make_ctrl(
            &format!("gen-k-{i}"),
            &format!("Knob {}", i + 1),
            MidiControlShape::Knob,
            0.05 + i as f32 * 0.115,
            0.12,
            0.085,
            0.16,
            0,
            MidiMsgKind::Cc,
            16 + i as u8,
            MidiAction::GroupDimmerIndex { index: i },
            "#00E5FF",
            "Knobs",
        ));
        controls.push(make_ctrl(
            &format!("gen-b-{i}"),
            &format!("Botón {}", i + 1),
            MidiControlShape::Button,
            0.05 + i as f32 * 0.115,
            0.36,
            0.085,
            0.12,
            0,
            MidiMsgKind::Note,
            36 + i as u8,
            MidiAction::SceneIndex { index: i },
            "#FACC15",
            "Botones",
        ));
        controls.push(make_ctrl(
            &format!("gen-f-{i}"),
            &format!("Fader {}", i + 1),
            MidiControlShape::Fader,
            0.062 + i as f32 * 0.115,
            0.55,
            0.060,
            0.36,
            0,
            MidiMsgKind::Cc,
            i as u8,
            MidiAction::FaderLevel { slot: i },
            "#22C55E",
            "Faders",
        ));
    }
    MidiMachineProfile {
        id,
        name: "8 Faders Genérico".into(),
        vendor: "Genérico".into(),
        description: "Controlador compacto de 8 knobs, 8 botones y 8 faders listo para MIDI Learn.".into(),
        port_hint: String::new(),
        aspect_ratio: 1.85,
        builtin_template: Some("generic_8".into()),
        controls,
    }
}

pub fn blank_machine_preset(id: String, name: String) -> MidiMachineProfile {
    MidiMachineProfile {
        id,
        name,
        vendor: "Personalizada".into(),
        description: "Máquina vacía. Añade pads, botones, knobs o faders y usa MIDI Learn.".into(),
        port_hint: String::new(),
        aspect_ratio: 1.70,
        builtin_template: None,
        controls: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn parses_note_cc_and_pitch_bend() {
        let on = parse_raw_midi(&[0x92, 0x35, 100]).unwrap();
        assert_eq!(on.channel, 2);
        assert_eq!(on.msg_kind, MidiMsgKind::Note);
        assert_eq!(on.number, 0x35);
        assert_eq!(on.value, 100);
        assert!(!on.is_note_off);

        let off_vel0 = parse_raw_midi(&[0x90, 0x10, 0]).unwrap();
        assert!(off_vel0.is_note_off);
        assert_eq!(off_vel0.value, 0);

        let cc = parse_raw_midi(&[0xB3, 0x07, 127]).unwrap();
        assert_eq!(cc.channel, 3);
        assert_eq!(cc.msg_kind, MidiMsgKind::Cc);
        assert_eq!(cc.number, 7);
        assert_eq!(cc.value, 127);

        let pb = parse_raw_midi(&[0xE0, 0x00, 64]).unwrap();
        assert_eq!(pb.msg_kind, MidiMsgKind::PitchBend);
        assert_eq!(pb.value, 64);
    }

    #[test]
    fn apc40_presets_have_unique_ids_and_valid_coords() {
        for preset in [apc40_mk1_preset(), apc40_mk2_preset(), generic_8_fader_preset("g".into())] {
            assert!(!preset.controls.is_empty());
            let mut ids = HashSet::new();
            for c in &preset.controls {
                assert!(ids.insert(c.id.clone()), "Duplicate ID {}", c.id);
                assert!(c.x >= 0.0 && c.x <= 1.0);
                assert!(c.y >= 0.0 && c.y <= 1.0);
                assert!(c.w > 0.0 && c.x + c.w <= 1.01);
                assert!(c.h > 0.0 && c.y + c.h <= 1.01);
                assert!(c.channel < 16);
                assert!(c.number < 128);
            }
        }
    }

    #[test]
    fn midi_store_round_trips_json() {
        let store = MidiStorePersisted::default();
        let json = serde_json::to_string(&store).unwrap();
        let parsed: MidiStorePersisted = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.machines.len(), 2);
        assert_eq!(parsed.machines[0].builtin_template.as_deref(), Some("apc40_mk1"));
        assert_eq!(parsed.machines[1].builtin_template.as_deref(), Some("apc40_mk2"));
    }

    #[test]
    fn matching_control_finds_exact_apc40_fader() {
        let mk2 = apc40_mk2_preset();
        let msg = parse_raw_midi(&[0xB0, 0x0E, 90]).unwrap();
        let idxs = find_matching_control_indices(&mk2, &msg);
        assert_eq!(idxs.len(), 1);
        assert_eq!(mk2.controls[idxs[0]].action, MidiAction::MasterDimmer);
    }

    #[test]
    fn workspace_midi_learn_binds_reassigns_and_unbinds() {
        let mut store = MidiStorePersisted::default();
        let existing_ev = parse_raw_midi(&[0xB0, 0x0E, 64]).unwrap();
        let (orig_x, orig_y) = {
            let m = store.active_machine().unwrap();
            let c = m.controls.iter().find(|c| c.number == 0x0E && c.msg_kind == MidiMsgKind::Cc).unwrap();
            (c.x, c.y)
        };

        let (_, created) = store
            .bind_incoming_to_action(&existing_ev, MidiAction::FadeTime, "Fade")
            .unwrap();
        assert!(!created);

        let snap = WorkspaceMidiLearn::from_store(&store, true, Some((MidiAction::FadeTime, "Fade".into())), true);
        assert_eq!(snap.badge_for(&MidiAction::FadeTime), Some("CC14"));
        assert!(snap.is_armed(&MidiAction::FadeTime));
        assert!(snap.armed_is_bound());
        {
            let m = store.active_machine().unwrap();
            let c = m.controls.iter().find(|c| c.number == 0x0E && c.msg_kind == MidiMsgKind::Cc).unwrap();
            assert_eq!(c.x, orig_x);
            assert_eq!(c.y, orig_y);
        }

        let new_ev = parse_raw_midi(&[0xB5, 0x77, 100]).unwrap();
        let (_, created_new) = store
            .bind_incoming_to_action(&new_ev, MidiAction::Bpm, "BPM")
            .unwrap();
        assert!(created_new);
        assert_eq!(store.unbind_action(&MidiAction::FadeTime), 1);
    }
}
