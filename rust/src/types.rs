use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FixtureValues {
    #[serde(default)]
    pub dim: u8,
    #[serde(default)]
    pub r: u8,
    #[serde(default)]
    pub g: u8,
    #[serde(default)]
    pub b: u8,
    #[serde(default)]
    pub uv: u8,
    #[serde(default)]
    pub shutter: u8,
    #[serde(default)]
    pub macro_color: u8,
    #[serde(default)]
    pub macro_speed: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<HashMap<u16, u8>>,
}

impl FixtureValues {
    pub fn off() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagePosition {
    pub x: f64,
    pub y: f64,
    pub aim_x: f64,
    pub aim_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureConfig {
    pub id: String,
    pub number: i32,
    pub name: String,
    pub short_name: String,
    pub zone_label: String,
    pub position: String,
    pub start_address: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub universe: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_def_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_pos: Option<StagePosition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ParameterScope {
    #[serde(default)]
    pub intensity: bool,
    #[serde(default)]
    pub color: bool,
    #[serde(default)]
    pub position: bool,
    #[serde(default)]
    pub optics: bool,
    #[serde(default)]
    pub fx: bool,
}

impl ParameterScope {
    pub fn full() -> Self {
        Self {
            intensity: true,
            color: true,
            position: true,
            optics: true,
            fx: false,
        }
    }

    pub fn fx_only() -> Self {
        Self {
            intensity: false,
            color: false,
            position: false,
            optics: false,
            fx: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WolfmixFunctions {
    #[serde(default)]
    pub intensity: bool,
    #[serde(default)]
    pub color: bool,
    #[serde(default)]
    pub position: bool,
    #[serde(default)]
    pub optics: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenePreset {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub tone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_custom: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ParameterScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_snapshot: Option<Vec<FxInstance>>,
    pub values: HashMap<String, FixtureValues>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxPreset {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub category: String,
    #[serde(rename = "type")]
    pub fx_type: String,
    pub waveform: String,
    pub speed: f64,
    pub size: f64,
    pub phase_spread: f64,
    pub direction: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_a: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_b: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_custom: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub algorithm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions: Option<WolfmixFunctions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm_div: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flick: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fan: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam_feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveFxState {
    pub running: bool,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(rename = "type")]
    pub fx_type: String,
    pub category: String,
    pub waveform: String,
    pub speed: f64,
    pub size: f64,
    pub phase_spread: f64,
    pub direction: String,
    #[serde(default)]
    pub target_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_a: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_b: Option<String>,
}

impl Default for ActiveFxState {
    fn default() -> Self {
        Self {
            running: false,
            preset_id: None,
            fx_type: "dim-wave".to_string(),
            category: "intensidad".to_string(),
            waveform: "sine".to_string(),
            speed: 0.35,
            size: 70.0,
            phase_spread: 60.0,
            direction: "forward".to_string(),
            target_ids: Vec::new(),
            color_a: None,
            color_b: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FxInstance {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub preset_id: Option<String>,
    pub category: String,
    #[serde(rename = "type")]
    pub fx_type: String,
    pub waveform: String,
    pub speed: f64,
    pub size: f64,
    pub phase_spread: f64,
    pub direction: String,
    #[serde(default)]
    pub target_ids: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub order: f64,
    #[serde(default)]
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_a: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_b: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub algorithm: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions: Option<WolfmixFunctions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm_div: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flick: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fan: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam_feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CueItem {
    pub id: String,
    pub number: f64,
    pub name: String,
    #[serde(default)]
    pub scene_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<ParameterScope>,
    pub fade_ms: u32,
    pub delay_ms: u32,
    pub trigger: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CueList {
    pub id: String,
    pub name: String,
    pub mix_mode: String,
    pub level: u8,
    pub active_cue_index: i32,
    pub status: String,
    pub activated_at: i64,
    #[serde(default)]
    pub cues: Vec<CueItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ma3FaderSlot {
    pub id: String,
    pub label: String,
    pub slot_index: i32,
    pub target_type: String,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_id: Option<String>,
    pub level: u8,
    pub flash: bool,
    pub mix_mode: String,
    pub active: bool,
    pub activated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceWidget {
    pub id: String,
    #[serde(rename = "type")]
    pub widget_type: String,
    pub title: String,
    pub col: i32,
    pub row: i32,
    pub col_span: i32,
    pub row_span: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayout {
    pub id: String,
    pub name: String,
    pub widgets: Vec<WorkspaceWidget>,
}

// ────────────────────────── GDTF 1.2 Data Model ──────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfWheelSlot {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfWheel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub wheel_type: String,
    #[serde(default)]
    pub slots: Vec<GdtfWheelSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfChannelSet {
    pub id: String,
    pub name: String,
    pub dmx_from: u8,
    pub dmx_to: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_to: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfChannelFunction {
    pub id: String,
    pub name: String,
    pub attribute: String,
    pub dmx_from: u8,
    pub dmx_to: u8,
    pub physical_from: f64,
    pub physical_to: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_name: Option<String>,
    #[serde(default)]
    pub channel_sets: Vec<GdtfChannelSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfLogicalChannel {
    pub id: String,
    pub attribute: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snap: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mib_fade: Option<f64>,
    #[serde(default)]
    pub channel_functions: Vec<GdtfChannelFunction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfDmxChannel {
    pub id: String,
    pub offset: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine_offset: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ultra_offset: Option<u16>,
    pub name: String,
    pub geometry: String,
    #[serde(default)]
    pub default_value: u8,
    #[serde(default)]
    pub highlight_value: u8,
    #[serde(default)]
    pub logical_channels: Vec<GdtfLogicalChannel>,
}

impl GdtfDmxChannel {
    pub fn primary_attribute(&self) -> &str {
        self.logical_channels
            .first()
            .and_then(|lc| {
                lc.channel_functions
                    .first()
                    .map(|f| f.attribute.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        if lc.attribute.is_empty() {
                            None
                        } else {
                            Some(lc.attribute.as_str())
                        }
                    })
            })
            .unwrap_or(self.name.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfDmxMode {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub channels: Vec<GdtfDmxChannel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GdtfPhysical {
    pub weight_kg: f64,
    pub power_w: f64,
    pub luminous_flux_lm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub depth_mm: f64,
    pub beam_angle_deg: f64,
    pub pan_range_deg: f64,
    pub tilt_range_deg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdtfFixtureDefinition {
    pub id: String,
    pub fixture_type_id: String,
    pub name: String,
    pub short_name: String,
    pub manufacturer: String,
    pub description: String,
    pub category: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub gdtf_version: String,
    #[serde(default)]
    pub physical: GdtfPhysical,
    #[serde(default)]
    pub wheels: Vec<GdtfWheel>,
    #[serde(default)]
    pub modes: Vec<GdtfDmxMode>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdtfShareMode {
    pub name: String,
    pub dmxfootprint: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdtfShareItem {
    #[serde(default)]
    pub rid: i64,
    #[serde(default)]
    pub fixture: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub revision: String,
    #[serde(default, rename = "creationDate")]
    pub creation_date: i64,
    #[serde(default, rename = "lastModified")]
    pub last_modified: i64,
    #[serde(default)]
    pub uploader: String,
    #[serde(default)]
    pub rating: f64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub filesize: i64,
    #[serde(default)]
    pub modes: Vec<GdtfShareMode>,
}

// ────────────────────────── Network & Art-Net ──────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceInfo {
    pub name: String,
    pub address: String,
    pub netmask: String,
    pub broadcast: String,
    pub internal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtNetConfig {
    pub enabled: bool,
    pub interface_ip: String,
    pub target_ip: String,
    pub port: u16,
    pub universe: u16,
    pub keepalive: bool,
}

impl Default for ArtNetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interface_ip: "0.0.0.0".to_string(),
            target_ip: "255.255.255.255".to_string(),
            port: 6454,
            universe: 0,
            keepalive: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtNetStatus {
    pub config: ArtNetConfig,
    pub bound_address: Option<String>,
    pub socket_ready: bool,
    pub sequence: u8,
    pub packets_sent: u64,
    pub last_sent_at: Option<i64>,
    pub last_error: Option<String>,
    pub last_mode: String,
    pub interfaces: Vec<NetworkInterfaceInfo>,
    pub server_port: u16,
    pub lan_urls: Vec<String>,
    pub connected_clients: usize,
}

// ────────────────────────── Console State & Projects ──────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedConsoleState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixtures: Option<Vec<FixtureConfig>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_library: Option<Vec<GdtfFixtureDefinition>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenes: Option<Vec<ScenePreset>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_presets: Option<Vec<FxPreset>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_fx: Option<ActiveFxState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_instances: Option<Vec<FxInstance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_lists: Option<Vec<CueList>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_cue_list_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ma3_faders: Option<Vec<Ma3FaderSlot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mix_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_bpm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm_epoch_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_fx_palette: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Vec<WorkspaceLayout>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_workspace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_project_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_project_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_dirty: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_dimmer: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blackout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_scene_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_values: Option<HashMap<String, FixtureValues>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_placement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_minimized: Option<bool>,
    #[serde(default)]
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub fixture_count: usize,
    pub scene_count: usize,
    pub fx_count: usize,
    pub workspace_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectData {
    pub fixtures: Vec<FixtureConfig>,
    pub fixture_library: Vec<GdtfFixtureDefinition>,
    pub scenes: Vec<ScenePreset>,
    pub fx_presets: Vec<FxPreset>,
    pub fx_instances: Vec<FxInstance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_lists: Option<Vec<CueList>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_cue_list_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ma3_faders: Option<Vec<Ma3FaderSlot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mix_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_bpm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_fx_palette: Option<Vec<String>>,
    pub workspaces: Vec<WorkspaceLayout>,
    pub active_workspace_id: String,
    pub fade_ms: u32,
    pub master_dimmer: u8,
    pub stage_placement: String,
    pub stage_minimized: bool,
    pub art_net_config: ArtNetConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub data: ProjectData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedStateFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art_net_config: Option<ArtNetConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_state: Option<SharedConsoleState>,
}

// ────────────────────────── Helpers ──────────────────────────

pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn clamp_byte_f64(val: f64) -> u8 {
    if !val.is_finite() {
        return 0;
    }
    val.round().clamp(0.0, 255.0) as u8
}

pub fn clamp_01(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.0;
    }
    val.clamp(0.0, 1.0)
}

pub fn infer_scene_scope(scene: &ScenePreset) -> ParameterScope {
    if let Some(ref s) = scene.scope {
        return s.clone();
    }
    if scene.scene_kind.as_deref() == Some("fx-only") {
        return ParameterScope::fx_only();
    }
    ParameterScope::full()
}

pub fn infer_scene_kind(scene: &ScenePreset) -> &'static str {
    if let Some(ref k) = scene.scene_kind {
        return match k.as_str() {
            "fx-only" => "fx-only",
            "partial" => "partial",
            _ => "full",
        };
    }
    let s = infer_scene_scope(scene);
    if s.fx && !s.intensity && !s.color && !s.position && !s.optics {
        "fx-only"
    } else if s.intensity && s.color && s.position && s.optics {
        "full"
    } else {
        "partial"
    }
}

pub fn apply_scoped_fixture_values(
    base: &FixtureValues,
    incoming: &FixtureValues,
    scope: &ParameterScope,
    scale01: f64,
    use_htp_dimmer: bool,
) -> FixtureValues {
    let s = clamp_01(scale01);
    let mut out = base.clone();

    if scope.intensity {
        let scaled_dim = (incoming.dim as f64 * s).round().clamp(0.0, 255.0) as u8;
        out.dim = if use_htp_dimmer {
            base.dim.max(scaled_dim)
        } else {
            scaled_dim
        };
    }

    if scope.color {
        out.r = clamp_byte_f64(base.r as f64 + (incoming.r as f64 - base.r as f64) * s);
        out.g = clamp_byte_f64(base.g as f64 + (incoming.g as f64 - base.g as f64) * s);
        out.b = clamp_byte_f64(base.b as f64 + (incoming.b as f64 - base.b as f64) * s);
        out.uv = clamp_byte_f64(base.uv as f64 + (incoming.uv as f64 - base.uv as f64) * s);
        out.macro_color = incoming.macro_color;
        out.macro_speed = incoming.macro_speed;
    }

    if scope.optics {
        out.shutter = incoming.shutter;
    }

    if scope.position || scope.optics {
        if let Some(ref inc_raw) = incoming.raw {
            let mut next_raw = out.raw.clone().unwrap_or_default();
            for (&offset, &v) in inc_raw {
                if scope.position && scope.optics {
                    let prev = *next_raw.get(&offset).unwrap_or(&v) as f64;
                    let lerped = clamp_byte_f64(prev + (v as f64 - prev) * s);
                    next_raw.insert(offset, lerped);
                } else {
                    next_raw.insert(offset, v);
                }
            }
            out.raw = Some(next_raw);
        }
    }

    out
}
