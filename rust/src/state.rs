use crate::defaults::{
    builtin_fixture_library, create_default_cue_lists, create_default_ma3_faders,
    default_fixtures, default_fx_presets, default_scenes, default_shared_state,
    default_workspaces, wolfmix_default_palette,
};
use crate::dmx::{
    build_artdmx_packet, build_dmx_universe, get_available_interfaces, get_lan_urls,
    is_valid_ipv4, is_valid_port, is_valid_universe, lerp_values_map, DMX_UNIVERSE_SIZE,
};
use crate::types::NetworkInterfaceInfo;
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, RwLock};

pub const STATE_FILE_NAME: &str = "escenadmx-state.json";
pub const PROJECTS_DIR_NAME: &str = "projects";

#[derive(Debug, Clone)]
pub struct CueRuntimeState {
    pub cue_id: String,
    pub started_at: i64,
    #[allow(dead_code)]
    pub fade_ms: u32,
    #[allow(dead_code)]
    pub delay_ms: u32,
    pub from_values: HashMap<String, FixtureValues>,
    pub follow_fired: bool,
}

pub struct ArtNetRuntime {
    pub config: ArtNetConfig,
    pub bound_address: Option<String>,
    pub socket_ready: bool,
    pub sequence: u8,
    pub packets_sent: u64,
    pub last_sent_at: Option<i64>,
    pub last_error: Option<String>,
    pub last_mode: String,
    pub dmx_buffer: [u8; DMX_UNIVERSE_SIZE],
    pub socket: Option<Arc<UdpSocket>>,
}

/// Non-persistent raw DMX override & sweep state used by the F8 DMX Channel Tester.
/// Driven by the background Tokio 30 Hz loop so sweeps continue seamlessly even when
/// the window is unfocused or minimized.
#[derive(Debug, Clone)]
pub struct DmxTestOverride {
    pub active: bool,
    pub universe: u16,
    pub channels: [u8; DMX_UNIVERSE_SIZE],
    pub sweep_running: bool,
    pub sweep_start_ch: u16,
    pub sweep_end_ch: u16,
    pub sweep_interval_ms: u32,
    pub sweep_keep_previous: bool,
    pub sweep_loop: bool,
    pub sweep_current_ch: Option<u16>,
    pub test_level: u8,
    pub last_step_ms: i64,
}

impl Default for DmxTestOverride {
    fn default() -> Self {
        Self {
            active: false,
            universe: 0,
            channels: [0u8; DMX_UNIVERSE_SIZE],
            sweep_running: false,
            sweep_start_ch: 1,
            sweep_end_ch: 64,
            sweep_interval_ms: 350,
            sweep_keep_previous: false,
            sweep_loop: true,
            sweep_current_ch: None,
            test_level: 255,
            last_step_ms: 0,
        }
    }
}

impl DmxTestOverride {
    pub fn normalized_sweep_range(&self) -> (u16, u16) {
        let a = self.sweep_start_ch.clamp(1, DMX_UNIVERSE_SIZE as u16);
        let b = self.sweep_end_ch.clamp(1, DMX_UNIVERSE_SIZE as u16);
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    }

    pub fn tick_sweep(&mut self, now: i64) -> bool {
        if !self.active || !self.sweep_running {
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
        true
    }
}

/// Authoritative scene crossfade state stepped by the 30 Hz Tokio background loop.
#[derive(Debug, Clone)]
pub struct ActiveFadeState {
    pub from: HashMap<String, FixtureValues>,
    pub to: HashMap<String, FixtureValues>,
    pub started_at: i64,
    pub duration_ms: u32,
}

impl Default for ArtNetRuntime {
    fn default() -> Self {
        Self {
            config: ArtNetConfig::default(),
            bound_address: None,
            socket_ready: false,
            sequence: 0,
            packets_sent: 0,
            last_sent_at: None,
            last_error: None,
            last_mode: "simulation".to_string(),
            dmx_buffer: [0u8; DMX_UNIVERSE_SIZE],
            socket: None,
        }
    }
}

#[derive(Default)]
pub struct GdtfShareSession {
    pub cookie: Option<String>,
    pub username: Option<String>,
    pub cached_list: Vec<GdtfShareItem>,
    pub cached_at: i64,
}

pub struct AppState {
    pub port: u16,
    pub base_dir: PathBuf,
    pub shared: RwLock<SharedConsoleState>,
    pub artnet: RwLock<ArtNetRuntime>,
    pub dmx_test: RwLock<DmxTestOverride>,
    pub active_fade: std::sync::Mutex<Option<ActiveFadeState>>,
    pub cached_net: std::sync::RwLock<(Vec<NetworkInterfaceInfo>, Vec<String>)>,
    pub ui_waker: std::sync::Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    pub cue_runtime: RwLock<HashMap<String, CueRuntimeState>>,
    pub last_blended: RwLock<HashMap<String, FixtureValues>>,
    /// Live per-scene executor faders: scene_id -> (level_0_100, flash, activated_at_ms)
    pub scene_faders: RwLock<HashMap<String, (u8, bool, i64)>>,
    pub gdtf_session: RwLock<GdtfShareSession>,
    pub http_client: reqwest::Client,
    pub ws_tx: broadcast::Sender<String>,
    pub ws_clients: AtomicUsize,
    pub audio_beat_count: AtomicU64,
    pub audio_last_beat_at: AtomicU64,
    pub fx_start_time: i64,
    pub persist_pending: AtomicBool,
}

impl AppState {
    pub fn new(port: u16, base_dir: PathBuf) -> Arc<Self> {
        let (ws_tx, _) = broadcast::channel(256);
        let initial = default_shared_state();
        let initial_blended = initial.live_values.clone().unwrap_or_default();
        let now = now_ms();
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let initial_ifaces = get_available_interfaces();
        let initial_urls: Vec<String> = initial_ifaces
            .iter()
            .filter(|i| !i.internal && i.address != "127.0.0.1")
            .map(|i| format!("http://{}:{port}", i.address))
            .collect();

        Arc::new(Self {
            port,
            base_dir,
            shared: RwLock::new(initial),
            artnet: RwLock::new(ArtNetRuntime::default()),
            dmx_test: RwLock::new(DmxTestOverride::default()),
            active_fade: std::sync::Mutex::new(None),
            cached_net: std::sync::RwLock::new((initial_ifaces, initial_urls)),
            ui_waker: std::sync::Mutex::new(None),
            cue_runtime: RwLock::new(HashMap::new()),
            last_blended: RwLock::new(initial_blended),
            scene_faders: RwLock::new(HashMap::new()),
            gdtf_session: RwLock::new(GdtfShareSession::default()),
            http_client,
            ws_tx,
            ws_clients: AtomicUsize::new(0),
            audio_beat_count: AtomicU64::new(0),
            audio_last_beat_at: AtomicU64::new(now.max(0) as u64),
            fx_start_time: now,
            persist_pending: AtomicBool::new(false),
        })
    }

    pub fn projects_dir(&self) -> PathBuf {
        self.base_dir.join(PROJECTS_DIR_NAME)
    }

    pub fn state_file_path(&self) -> PathBuf {
        self.base_dir.join(STATE_FILE_NAME)
    }

    pub fn ensure_projects_dir(&self) {
        let _ = fs::create_dir_all(self.projects_dir());
    }

    pub fn resolve_project_path(&self, id: &str) -> Option<PathBuf> {
        if !is_safe_project_id(id) {
            return None;
        }
        let dir = self.projects_dir();
        let candidate = dir.join(format!("{id}.edmx.json"));
        // Strict confinement check against path traversal
        if candidate.parent() == Some(dir.as_path()) {
            Some(candidate)
        } else {
            None
        }
    }

    pub fn broadcast_json(&self, value: &serde_json::Value) {
        if self.ws_clients.load(Ordering::Relaxed) == 0 {
            return;
        }
        if let Ok(text) = serde_json::to_string(value) {
            let _ = self.ws_tx.send(text);
        }
    }

    pub fn schedule_persist(&self) {
        self.persist_pending.store(true, Ordering::Release);
    }

    pub async fn flush_persist_if_dirty(&self) {
        if !self.persist_pending.swap(false, Ordering::AcqRel) {
            return;
        }
        let shared = self.shared.read().await.clone();
        let art_cfg = self.artnet.read().await.config.clone();
        let payload = PersistedStateFile {
            art_net_config: Some(art_cfg),
            shared_state: Some(shared),
        };
        let path = self.state_file_path();
        if let Ok(json) = serde_json::to_string_pretty(&payload) {
            let _ = write_text_atomic(&path, &json);
        }
    }

    pub async fn load_persisted_state(&self) {
        let path = self.state_file_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return;
        };
        let Ok(parsed) = serde_json::from_str::<PersistedStateFile>(&raw) else {
            return;
        };

        if let Some(cfg) = parsed.art_net_config {
            let mut art = self.artnet.write().await;
            art.config.enabled = cfg.enabled;
            art.config.keepalive = cfg.keepalive;
            if is_valid_ipv4(&cfg.target_ip) {
                art.config.target_ip = cfg.target_ip;
            }
            if is_valid_port(cfg.port) {
                art.config.port = cfg.port;
            }
            if is_valid_universe(cfg.universe) {
                art.config.universe = cfg.universe;
            }
            let available = get_available_interfaces();
            if cfg.interface_ip == "0.0.0.0"
                || available.iter().any(|i| i.address == cfg.interface_ip)
            {
                art.config.interface_ip = cfg.interface_ip;
            }
        }

        if let Some(s) = parsed.shared_state {
            let uni = self.artnet.read().await.config.universe;
            let fixtures = sanitize_fixtures(s.fixtures, uni);
            let valid_ids: HashSet<String> = fixtures.iter().map(|f| f.id.clone()).collect();
            let library = merge_library_with_builtins(s.fixture_library);
            let scenes = s
                .scenes
                .filter(|v| !v.is_empty())
                .map(|v| v.into_iter().take(120).collect::<Vec<_>>())
                .unwrap_or_else(default_scenes);
            let fx_presets = s
                .fx_presets
                .filter(|v| !v.is_empty())
                .map(|v| v.into_iter().take(100).collect::<Vec<_>>())
                .unwrap_or_else(default_fx_presets);
            let fx_instances = sanitize_fx_instances(s.fx_instances.unwrap_or_default(), Some(&valid_ids));
            let active_fx_running = has_any_enabled_fx(&fx_instances);
            let workspaces = sanitize_workspaces(s.workspaces);
            let active_ws = s
                .active_workspace_id
                .filter(|id| workspaces.iter().any(|w| &w.id == id))
                .unwrap_or_else(|| workspaces[0].id.clone());
            let cue_lists = sanitize_cue_lists(s.cue_lists, &scenes);
            let active_cl = s
                .active_cue_list_id
                .filter(|id| cue_lists.iter().any(|c| &c.id == id))
                .unwrap_or_else(|| cue_lists[0].id.clone());
            let ma3_faders = sanitize_ma3_faders(s.ma3_faders, &scenes, &cue_lists);
            let live_values = ensure_fixture_values(&fixtures, s.live_values.as_ref());

            let mut active_fx = s.active_fx.unwrap_or_default();
            active_fx.running = active_fx_running;

            *self.shared.write().await = SharedConsoleState {
                fixtures: Some(fixtures),
                fixture_library: Some(library),
                scenes: Some(scenes),
                fx_presets: Some(fx_presets),
                active_fx: Some(active_fx),
                fx_instances: Some(fx_instances),
                cue_lists: Some(cue_lists),
                active_cue_list_id: Some(active_cl),
                ma3_faders: Some(ma3_faders),
                mix_mode: Some(sanitize_mix_mode(s.mix_mode.as_deref())),
                global_bpm: Some(s.global_bpm.unwrap_or(120.0).clamp(40.0, 240.0).round()),
                bpm_epoch_ms: Some(s.bpm_epoch_ms.unwrap_or_else(now_ms)),
                color_fx_palette: Some(sanitize_hex_palette(s.color_fx_palette)),
                workspaces: Some(workspaces),
                active_workspace_id: Some(active_ws),
                active_project_id: s.active_project_id.filter(|id| is_safe_project_id(id)),
                active_project_name: s
                    .active_project_name
                    .filter(|n| !n.trim().is_empty())
                    .or_else(|| Some("Proyecto principal".to_string())),
                active_project_description: s.active_project_description.or_else(|| Some(String::new())),
                project_dirty: Some(s.project_dirty.unwrap_or(false)),
                fade_ms: Some(s.fade_ms.unwrap_or(1500).min(60_000)),
                master_dimmer: Some(s.master_dimmer.unwrap_or(100).min(100)),
                blackout: Some(s.blackout.unwrap_or(false)),
                active_scene_id: s.active_scene_id,
                live_values: Some(live_values.clone()),
                stage_placement: Some(match s.stage_placement.as_deref() {
                    Some("top") => "top".to_string(),
                    Some("popup") => "popup".to_string(),
                    _ => "bottom".to_string(),
                }),
                stage_minimized: Some(s.stage_minimized.unwrap_or(false)),
                revision: s.revision.max(1),
                updated_by: None,
            };
            *self.last_blended.write().await = live_values;
        }
    }

    pub async fn bind_udp_socket(&self, bind_ip: &str) -> Result<String, String> {
        let addr_str = format!("{bind_ip}:0");
        let socket = UdpSocket::bind(&addr_str)
            .await
            .map_err(|e| format!("No se pudo enlazar UDP {addr_str}: {e}"))?;
        socket
            .set_broadcast(true)
            .map_err(|e| format!("No se pudo habilitar broadcast UDP: {e}"))?;
        let local = socket
            .local_addr()
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| bind_ip.to_string());

        let mut art = self.artnet.write().await;
        art.socket = Some(Arc::new(socket));
        art.bound_address = Some(local.clone());
        art.socket_ready = true;
        art.last_error = None;
        Ok(local)
    }

    pub async fn send_artdmx_frame(&self) -> (bool, String, Option<String>) {
        // Read test override in its own short scope before locking artnet (zero deadlock risk)
        let test_override = {
            let t = self.dmx_test.read().await;
            if t.active {
                Some((t.universe, t.channels))
            } else {
                None
            }
        };

        let (enabled, socket_opt, universe, port, target_ip, seq, buf) = {
            let mut art = self.artnet.write().await;
            if !art.config.enabled {
                art.last_mode = "simulation".to_string();
                art.last_error = None;
                return (true, "simulation".to_string(), None);
            }
            if !art.socket_ready || art.socket.is_none() {
                let err = art
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "Socket UDP no disponible".to_string());
                art.last_mode = "error".to_string();
                return (false, "error".to_string(), Some(err));
            }
            art.sequence = if art.sequence >= 255 {
                1
            } else {
                art.sequence.wrapping_add(1)
            };
            let (out_uni, out_buf) = if let Some((tu, tbuf)) = test_override {
                (tu, tbuf)
            } else {
                (art.config.universe, art.dmx_buffer)
            };
            (
                art.config.enabled,
                art.socket.clone(),
                out_uni,
                art.config.port,
                art.config.target_ip.clone(),
                art.sequence,
                out_buf,
            )
        };

        if !enabled {
            return (true, "simulation".to_string(), None);
        }

        let Some(socket) = socket_opt else {
            return (false, "error".to_string(), Some("Socket UDP cerrado".to_string()));
        };

        let packet = build_artdmx_packet(universe, seq, &buf);
        let dest = format!("{target_ip}:{port}");
        let res = match dest.parse::<SocketAddr>() {
            Ok(sa) => socket.send_to(&packet, sa).await,
            Err(e) => {
                let msg = format!("IP destino inválida ({dest}): {e}");
                let mut art = self.artnet.write().await;
                art.last_error = Some(msg.clone());
                art.last_mode = "error".to_string();
                return (false, "error".to_string(), Some(msg));
            }
        };

        match res {
            Ok(_) => {
                let mut art = self.artnet.write().await;
                art.packets_sent += 1;
                art.last_sent_at = Some(now_ms());
                art.last_error = None;
                art.last_mode = "live".to_string();
                (true, "live".to_string(), None)
            }
            Err(e) => {
                let msg = e.to_string();
                let mut art = self.artnet.write().await;
                art.last_error = Some(msg.clone());
                art.last_mode = "error".to_string();
                (false, "error".to_string(), Some(msg))
            }
        }
    }

    pub async fn rebuild_and_send_dmx(&self, override_values: Option<&HashMap<String, FixtureValues>>) {
        let test_active = self.dmx_test.read().await.active;
        let buf = {
            let s = self.shared.read().await;
            let fixtures = s.fixtures.as_deref().unwrap_or(&[]);
            let lib = s.fixture_library.as_deref().unwrap_or(&[]);
            let fallback_map = HashMap::new();
            let values = override_values
                .or(s.live_values.as_ref())
                .unwrap_or(&fallback_map);
            build_dmx_universe(
                fixtures,
                values,
                s.master_dimmer.unwrap_or(100),
                s.blackout.unwrap_or(false),
                lib,
            )
        };
        {
            let mut art = self.artnet.write().await;
            art.dmx_buffer = buf;
        }
        if !test_active {
            let _ = self.send_artdmx_frame().await;
        }
    }

    /// Writes the DMX test override immediately without performing network I/O.
    pub async fn store_dmx_test_override(&self, next: DmxTestOverride) {
        let safe_uni = if is_valid_universe(next.universe) {
            next.universe
        } else {
            self.artnet.read().await.config.universe
        };
        let mut t = self.dmx_test.write().await;
        *t = DmxTestOverride {
            universe: safe_uni,
            ..next
        };
    }

    pub fn wake_ui(&self) {
        if let Ok(guard) = self.ui_waker.lock() {
            if let Some(ref cb) = *guard {
                cb();
            }
        }
    }

    pub fn set_ui_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut guard) = self.ui_waker.lock() {
            *guard = Some(waker);
        }
    }

    pub fn start_active_fade(&self, fade: ActiveFadeState) {
        if let Ok(mut g) = self.active_fade.lock() {
            *g = Some(fade);
        }
        self.wake_ui();
    }

    pub fn clear_active_fade(&self) {
        if let Ok(mut g) = self.active_fade.lock() {
            *g = None;
        }
    }

    pub fn has_active_fade(&self) -> bool {
        self.active_fade
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false)
    }

    /// Advances any active scene crossfade on the background Tokio thread so fades
    /// finish smoothly even while the window is minimized or unfocused.
    pub async fn tick_active_fade(&self, now: i64) -> bool {
        let snapshot = {
            let Ok(g) = self.active_fade.lock() else {
                return false;
            };
            g.clone()
        };
        let Some(fade) = snapshot else {
            return false;
        };
        let elapsed = (now - fade.started_at).max(0) as f64;
        let t = (elapsed / fade.duration_ms.max(1) as f64).clamp(0.0, 1.0);
        let done = t >= 1.0;

        let fixtures = self.shared.read().await.fixtures.clone().unwrap_or_default();
        let frame = if done {
            fade.to
        } else {
            lerp_values_map(&fade.from, &fade.to, t, &fixtures)
        };
        let active_scene_id = {
            let mut s = self.shared.write().await;
            s.live_values = Some(frame.clone());
            s.revision += 1;
            s.active_scene_id.clone()
        };
        if !self.has_any_active_playback().await {
            self.rebuild_and_send_dmx(Some(&frame)).await;
        }
        if done {
            self.clear_active_fade();
            self.schedule_persist();
            self.broadcast_json(&serde_json::json!({
                "type": "dmx:live",
                "liveValues": frame,
                "activeSceneId": active_scene_id,
                "updatedBy": "desktop-fade",
            }));
        }
        true
    }

    /// Advances the F8 DMX test sweep on the background Tokio thread.
    pub async fn tick_dmx_test_sweep(&self, now: i64) -> bool {
        let changed = {
            let mut t = self.dmx_test.write().await;
            t.tick_sweep(now)
        };
        if changed {
            let _ = self.send_artdmx_frame().await;
            self.wake_ui();
        }
        changed
    }

    pub async fn set_dmx_test_override(&self, next: DmxTestOverride) {
        let safe_uni = if is_valid_universe(next.universe) {
            next.universe
        } else {
            self.artnet.read().await.config.universe
        };
        {
            let mut t = self.dmx_test.write().await;
            *t = DmxTestOverride {
                universe: safe_uni,
                ..next
            };
        }
        let _ = self.send_artdmx_frame().await;
    }

    /// Refreshes cached network interfaces off the async worker pool (never blocks UI frames).
    pub async fn refresh_network_cache(&self) {
        let port = self.port;
        let res = tokio::task::spawn_blocking(move || {
            let ifaces = get_available_interfaces();
            let urls = get_lan_urls(port);
            (ifaces, urls)
        })
        .await;
        if let Ok((ifaces, urls)) = res {
            if let Ok(mut g) = self.cached_net.write() {
                *g = (ifaces, urls);
            }
        }
    }

    pub async fn public_artnet_status(&self) -> ArtNetStatus {
        let (config, bound_address, socket_ready, sequence, packets_sent, last_sent_at, last_error, last_mode) = {
            let art = self.artnet.read().await;
            (
                art.config.clone(),
                art.bound_address.clone(),
                art.socket_ready,
                art.sequence,
                art.packets_sent,
                art.last_sent_at,
                art.last_error.clone(),
                art.last_mode.clone(),
            )
        };
        let (interfaces, lan_urls) = self
            .cached_net
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        ArtNetStatus {
            config,
            bound_address,
            socket_ready,
            sequence,
            packets_sent,
            last_sent_at,
            last_error,
            last_mode,
            interfaces,
            server_port: self.port,
            lan_urls,
            connected_clients: self.ws_clients.load(Ordering::Relaxed),
        }
    }

    pub async fn has_any_active_playback(&self) -> bool {
        let s = self.shared.read().await;
        if let Some(ref insts) = s.fx_instances {
            if has_any_enabled_fx(insts) {
                return true;
            }
        }
        if let Some(ref cls) = s.cue_lists {
            if cls
                .iter()
                .any(|cl| cl.status == "playing" && cl.active_cue_index >= 0 && cl.level > 0)
            {
                return true;
            }
        }
        if let Some(ref faders) = s.ma3_faders {
            if faders
                .iter()
                .any(|f| f.target_type != "none" && ((f.active && f.level > 0) || f.flash))
            {
                return true;
            }
        }
        drop(s);
        let sf = self.scene_faders.read().await;
        sf.values().any(|&(lvl, flash, _)| lvl > 0 || flash)
    }

    pub async fn apply_state_patch(&self, patch: SharedConsoleState, updated_by: Option<String>) {
        let mut marks_dirty = false;
        let mut fixtures_changed = false;
        let universe = self.artnet.read().await.config.universe;

        let next_snapshot = {
            let mut s = self.shared.write().await;
            s.revision += 1;
            s.updated_by = updated_by;

            if let Some(f) = patch.fixtures {
                if f.len() <= 64 {
                    s.fixtures = Some(sanitize_fixtures(Some(f), universe));
                    fixtures_changed = true;
                    marks_dirty = true;
                }
            }
            if let Some(lib) = patch.fixture_library {
                if lib.len() <= 150 {
                    s.fixture_library = Some(merge_library_with_builtins(Some(lib)));
                    marks_dirty = true;
                }
            }
            if let Some(scenes) = patch.scenes {
                if scenes.len() <= 120 {
                    s.scenes = Some(scenes);
                    marks_dirty = true;
                }
            }
            if let Some(presets) = patch.fx_presets {
                if presets.len() <= 100 {
                    s.fx_presets = Some(presets);
                    marks_dirty = true;
                }
            }
            let valid_ids: HashSet<String> = s
                .fixtures
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|f| f.id.clone())
                .collect();

            if let Some(insts) = patch.fx_instances {
                s.fx_instances = Some(sanitize_fx_instances(insts, Some(&valid_ids)));
                marks_dirty = true;
            } else if fixtures_changed {
                if let Some(ref mut insts) = s.fx_instances {
                    for inst in insts.iter_mut() {
                        inst.target_ids.retain(|id| valid_ids.contains(id));
                    }
                }
            }
            if let Some(ws) = patch.workspaces {
                s.workspaces = Some(sanitize_workspaces(Some(ws)));
                marks_dirty = true;
            }
            if let Some(cls) = patch.cue_lists {
                let sc = s.scenes.clone().unwrap_or_else(default_scenes);
                s.cue_lists = Some(sanitize_cue_lists(Some(cls), &sc));
                marks_dirty = true;
            }
            if let Some(cl_id) = patch.active_cue_list_id {
                if s.cue_lists
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .any(|c| c.id == cl_id)
                {
                    s.active_cue_list_id = Some(cl_id);
                }
            }
            if let Some(faders) = patch.ma3_faders {
                let sc = s.scenes.clone().unwrap_or_else(default_scenes);
                let cls = s.cue_lists.clone().unwrap_or_default();
                s.ma3_faders = Some(sanitize_ma3_faders(Some(faders), &sc, &cls));
                marks_dirty = true;
            }
            if let Some(mm) = patch.mix_mode {
                s.mix_mode = Some(sanitize_mix_mode(Some(&mm)));
                marks_dirty = true;
            }
            if let Some(bpm) = patch.global_bpm {
                if bpm.is_finite() {
                    s.global_bpm = Some(bpm.clamp(40.0, 240.0).round());
                    marks_dirty = true;
                }
            }
            if let Some(epoch) = patch.bpm_epoch_ms {
                s.bpm_epoch_ms = Some(epoch);
            }
            if let Some(pal) = patch.color_fx_palette {
                s.color_fx_palette = Some(sanitize_hex_palette(Some(pal)));
                marks_dirty = true;
            }
            if let Some(ws_id) = patch.active_workspace_id {
                if s.workspaces
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .any(|w| w.id == ws_id)
                {
                    s.active_workspace_id = Some(ws_id);
                }
            }
            if let Some(afx) = patch.active_fx {
                s.active_fx = Some(afx);
            }
            if let Some(fade) = patch.fade_ms {
                s.fade_ms = Some(fade.min(60_000));
                marks_dirty = true;
            }
            if let Some(master) = patch.master_dimmer {
                s.master_dimmer = Some(master.min(100));
            }
            if let Some(bo) = patch.blackout {
                s.blackout = Some(bo);
            }
            if let Some(sid) = patch.active_scene_id {
                s.active_scene_id = Some(sid);
            }
            if let Some(placement) = patch.stage_placement {
                if matches!(placement.as_str(), "top" | "bottom" | "popup") {
                    s.stage_placement = Some(placement);
                    marks_dirty = true;
                }
            }
            if let Some(min) = patch.stage_minimized {
                s.stage_minimized = Some(min);
            }
            if let Some(lv) = patch.live_values {
                s.live_values = Some(lv);
            }

            let fx_running = s
                .fx_instances
                .as_deref()
                .map(has_any_enabled_fx)
                .unwrap_or(false);
            let mut afx = s.active_fx.clone().unwrap_or_default();
            afx.running = fx_running;
            s.active_fx = Some(afx);

            if let Some(dirty) = patch.project_dirty {
                s.project_dirty = Some(dirty);
            } else if marks_dirty {
                s.project_dirty = Some(true);
            }

            s.clone()
        };

        self.schedule_persist();
        if !self.has_any_active_playback().await {
            self.rebuild_and_send_dmx(None).await;
        }
        self.broadcast_json(&serde_json::json!({
            "type": "state:patch",
            "state": next_snapshot,
        }));
    }

    pub async fn list_saved_projects(&self) -> Vec<ProjectSummary> {
        self.ensure_projects_dir();
        let mut items = Vec::new();
        if let Ok(entries) = fs::read_dir(self.projects_dir()) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.ends_with(".edmx.json") {
                    continue;
                }
                let id = name.trim_end_matches(".edmx.json");
                if let Some(file) = self.read_project_by_id(id) {
                    items.push(to_project_summary(&file));
                }
            }
        }
        items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        items
    }

    pub fn read_project_by_id(&self, id: &str) -> Option<ProjectFile> {
        let path = self.resolve_project_path(id)?;
        let raw = fs::read_to_string(path).ok()?;
        let file = serde_json::from_str::<ProjectFile>(&raw).ok()?;
        if file.format != "escenadmx-project" {
            return None;
        }
        Some(file)
    }

    pub async fn build_project_from_current(
        &self,
        id: String,
        name: String,
        description: String,
        existing_created_at: Option<i64>,
    ) -> ProjectFile {
        let s = self.shared.read().await.clone();
        let art_cfg = self.artnet.read().await.config.clone();
        let now = now_ms();
        let scenes = s.scenes.unwrap_or_else(default_scenes);
        let cue_lists = s
            .cue_lists
            .unwrap_or_else(|| create_default_cue_lists(&scenes));
        let ma3_faders = s
            .ma3_faders
            .unwrap_or_else(|| create_default_ma3_faders(&scenes, &cue_lists));
        let workspaces = s.workspaces.unwrap_or_else(default_workspaces);
        let active_ws = s
            .active_workspace_id
            .unwrap_or_else(|| workspaces[0].id.clone());

        ProjectFile {
            format: "escenadmx-project".to_string(),
            version: 1,
            id,
            name: truncate_clean(&name, 64, "Proyecto sin título"),
            description: truncate_clean(&description, 200, ""),
            created_at: existing_created_at.unwrap_or(now),
            updated_at: now,
            data: ProjectData {
                fixtures: s.fixtures.unwrap_or_else(default_fixtures),
                fixture_library: s.fixture_library.unwrap_or_else(builtin_fixture_library),
                scenes,
                fx_presets: s.fx_presets.unwrap_or_else(default_fx_presets),
                fx_instances: s.fx_instances.unwrap_or_default(),
                active_cue_list_id: s.active_cue_list_id.or_else(|| cue_lists.first().map(|c| c.id.clone())),
                cue_lists: Some(cue_lists),
                ma3_faders: Some(ma3_faders),
                mix_mode: Some(s.mix_mode.unwrap_or_else(|| "htp-dim-ltp-rest".to_string())),
                global_bpm: Some(s.global_bpm.unwrap_or(120.0)),
                color_fx_palette: Some(s.color_fx_palette.unwrap_or_else(wolfmix_default_palette)),
                workspaces,
                active_workspace_id: active_ws,
                fade_ms: s.fade_ms.unwrap_or(1500),
                master_dimmer: s.master_dimmer.unwrap_or(100),
                stage_placement: s.stage_placement.unwrap_or_else(|| "bottom".to_string()),
                stage_minimized: s.stage_minimized.unwrap_or(false),
                art_net_config: art_cfg,
            },
        }
    }

    pub async fn apply_loaded_project(&self, file: &ProjectFile) {
        let d = &file.data;
        let interface_changed = {
            let mut art = self.artnet.write().await;
            let changed = d.art_net_config.interface_ip != art.config.interface_ip;
            art.config = d.art_net_config.clone();
            changed
        };
        if interface_changed {
            let _ = self.bind_udp_socket(&d.art_net_config.interface_ip).await;
        }

        let valid_ids: HashSet<String> = d.fixtures.iter().map(|f| f.id.clone()).collect();
        let fx_instances = sanitize_fx_instances(d.fx_instances.clone(), Some(&valid_ids));
        let fx_running = has_any_enabled_fx(&fx_instances);
        let cue_lists = sanitize_cue_lists(d.cue_lists.clone(), &d.scenes);
        let ma3_faders = sanitize_ma3_faders(d.ma3_faders.clone(), &d.scenes, &cue_lists);
        let first_scene = d.scenes.first().cloned().unwrap_or_else(|| default_scenes()[0].clone());
        let live_values = ensure_fixture_values(&d.fixtures, Some(&first_scene.values));

        self.cue_runtime.write().await.clear();

        let next_state = {
            let mut s = self.shared.write().await;
            let rev = s.revision + 1;
            let mut afx = ActiveFxState::default();
            afx.running = fx_running;

            *s = SharedConsoleState {
                fixtures: Some(d.fixtures.clone()),
                fixture_library: Some(merge_library_with_builtins(Some(d.fixture_library.clone()))),
                scenes: Some(d.scenes.clone()),
                fx_presets: Some(d.fx_presets.clone()),
                active_fx: Some(afx),
                fx_instances: Some(fx_instances),
                active_cue_list_id: d
                    .active_cue_list_id
                    .clone()
                    .filter(|id| cue_lists.iter().any(|c| &c.id == id))
                    .or_else(|| cue_lists.first().map(|c| c.id.clone())),
                cue_lists: Some(cue_lists),
                ma3_faders: Some(ma3_faders),
                mix_mode: Some(sanitize_mix_mode(d.mix_mode.as_deref())),
                global_bpm: Some(d.global_bpm.unwrap_or(120.0).clamp(40.0, 240.0).round()),
                bpm_epoch_ms: Some(now_ms()),
                color_fx_palette: Some(sanitize_hex_palette(d.color_fx_palette.clone())),
                workspaces: Some(sanitize_workspaces(Some(d.workspaces.clone()))),
                active_workspace_id: Some(d.active_workspace_id.clone()),
                active_project_id: Some(file.id.clone()),
                active_project_name: Some(file.name.clone()),
                active_project_description: Some(file.description.clone()),
                project_dirty: Some(false),
                fade_ms: Some(d.fade_ms),
                master_dimmer: Some(d.master_dimmer),
                blackout: Some(false),
                active_scene_id: Some(first_scene.id),
                live_values: Some(live_values.clone()),
                stage_placement: Some(d.stage_placement.clone()),
                stage_minimized: Some(d.stage_minimized),
                revision: rev,
                updated_by: Some("server-project".to_string()),
            };
            s.clone()
        };

        *self.last_blended.write().await = live_values;
        self.schedule_persist();
        self.rebuild_and_send_dmx(None).await;
        self.broadcast_json(&serde_json::json!({"type": "state:patch", "state": next_state}));
        let st = self.public_artnet_status().await;
        self.broadcast_json(&serde_json::json!({"type": "artnet:status", "status": st}));
    }
}

// ────────────────────── Utilities & Sanitizers ──────────────────────

pub fn write_text_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}-{}", std::process::id(), now_ms()));
    fs::write(&tmp, content)?;
    fs::rename(tmp, path)?;
    Ok(())
}

pub fn is_safe_project_id(id: &str) -> bool {
    let len = id.len();
    (1..=64).contains(&len)
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn slugify_project_id(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 36 {
            break;
        }
    }
    let trimmed = slug.trim_matches('-');
    let base = if trimmed.is_empty() {
        "proyecto"
    } else {
        trimmed
    };
    let suffix = format!("{:x}", (now_ms() as u64) & 0xfffff);
    format!("{base}-{suffix}")
}

pub fn truncate_clean(s: &str, max_chars: usize, fallback: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        fallback.to_string()
    } else {
        t.chars().take(max_chars).collect()
    }
}

pub fn to_project_summary(file: &ProjectFile) -> ProjectSummary {
    ProjectSummary {
        id: file.id.clone(),
        name: file.name.clone(),
        description: file.description.clone(),
        fixture_count: file.data.fixtures.len(),
        scene_count: file.data.scenes.len(),
        fx_count: file.data.fx_presets.len(),
        workspace_count: file.data.workspaces.len(),
        created_at: file.created_at,
        updated_at: file.updated_at,
    }
}

pub fn has_any_enabled_fx(instances: &[FxInstance]) -> bool {
    instances
        .iter()
        .any(|inst| inst.enabled && inst.level.unwrap_or(100.0) > 0.0)
}

pub fn sanitize_mix_mode(raw: Option<&str>) -> String {
    match raw {
        Some("ltp-strict") => "ltp-strict".to_string(),
        Some("exclusive") => "exclusive".to_string(),
        _ => "htp-dim-ltp-rest".to_string(),
    }
}

pub fn sanitize_hex_palette(raw: Option<Vec<String>>) -> Vec<String> {
    let Some(list) = raw else {
        return wolfmix_default_palette();
    };
    let valid: Vec<String> = list
        .into_iter()
        .filter_map(|c| {
            let t = c.trim().to_uppercase();
            if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|ch| ch.is_ascii_hexdigit()) {
                Some(t)
            } else {
                None
            }
        })
        .take(16)
        .collect();
    if valid.is_empty() {
        wolfmix_default_palette()
    } else {
        valid
    }
}

pub fn merge_library_with_builtins(saved: Option<Vec<GdtfFixtureDefinition>>) -> Vec<GdtfFixtureDefinition> {
    let mut map: HashMap<String, GdtfFixtureDefinition> = builtin_fixture_library()
        .into_iter()
        .map(|d| (d.id.clone(), d))
        .collect();
    if let Some(list) = saved {
        for item in list.into_iter().take(120) {
            if !item.id.is_empty() {
                map.insert(item.id.clone(), item);
            }
        }
    }
    map.into_values().collect()
}

pub fn ensure_fixture_values(
    fixtures: &[FixtureConfig],
    values: Option<&HashMap<String, FixtureValues>>,
) -> HashMap<String, FixtureValues> {
    fixtures
        .iter()
        .map(|f| {
            let v = values
                .and_then(|m| m.get(&f.id))
                .cloned()
                .unwrap_or_else(FixtureValues::off);
            (f.id.clone(), v)
        })
        .collect()
}

pub fn sanitize_fixtures(raw: Option<Vec<FixtureConfig>>, fallback_universe: u16) -> Vec<FixtureConfig> {
    let Some(list) = raw else {
        return default_fixtures();
    };
    let out: Vec<FixtureConfig> = list
        .into_iter()
        .take(64)
        .enumerate()
        .filter(|(_, f)| !f.id.trim().is_empty())
        .map(|(i, mut f)| {
            f.id = truncate_clean(&f.id, 64, &format!("par-{}", i + 1));
            f.name = truncate_clean(&f.name, 64, &format!("Foco {}", i + 1));
            f.short_name = truncate_clean(&f.short_name, 24, &format!("F{}", i + 1));
            f.start_address = f.start_address.clamp(1, 512);
            f.universe = Some(
                f.universe
                    .filter(|&u| is_valid_universe(u))
                    .unwrap_or(fallback_universe),
            );
            f
        })
        .collect();
    if out.is_empty() {
        default_fixtures()
    } else {
        out
    }
}

pub fn sanitize_fx_instances(raw: Vec<FxInstance>, valid_ids: Option<&HashSet<String>>) -> Vec<FxInstance> {
    raw.into_iter()
        .take(24)
        .enumerate()
        .map(|(i, mut f)| {
            f.id = truncate_clean(&f.id, 64, &format!("fx-inst-{}-{}", now_ms(), i));
            f.name = truncate_clean(&f.name, 64, "Efecto FX");
            f.speed = f.speed.clamp(0.05, 6.0);
            f.size = f.size.clamp(0.0, 100.0);
            f.phase_spread = f.phase_spread.clamp(0.0, 360.0);
            f.level = Some(f.level.unwrap_or(100.0).clamp(0.0, 100.0));
            if let Some(ids) = valid_ids {
                f.target_ids.retain(|tid| ids.contains(tid));
            }
            if f.started_at == 0 {
                f.started_at = now_ms();
            }
            f
        })
        .collect()
}

pub fn sanitize_cue_lists(raw: Option<Vec<CueList>>, scenes: &[ScenePreset]) -> Vec<CueList> {
    let Some(list) = raw else {
        return create_default_cue_lists(scenes);
    };
    let out: Vec<CueList> = list
        .into_iter()
        .take(24)
        .enumerate()
        .map(|(i, mut cl)| {
            cl.id = truncate_clean(&cl.id, 64, &format!("cl-{}", i + 1));
            cl.name = truncate_clean(&cl.name, 48, &format!("CueList {}", i + 1));
            cl.level = cl.level.min(100);
            cl.cues.truncate(120);
            if cl.cues.is_empty() || cl.active_cue_index < 0 || cl.active_cue_index >= cl.cues.len() as i32 {
                cl.active_cue_index = -1;
                cl.status = "stopped".to_string();
            }
            cl
        })
        .collect();
    if out.is_empty() {
        create_default_cue_lists(scenes)
    } else {
        out
    }
}

pub fn sanitize_ma3_faders(
    raw: Option<Vec<Ma3FaderSlot>>,
    scenes: &[ScenePreset],
    cue_lists: &[CueList],
) -> Vec<Ma3FaderSlot> {
    let Some(list) = raw else {
        return create_default_ma3_faders(scenes, cue_lists);
    };
    let out: Vec<Ma3FaderSlot> = list
        .into_iter()
        .take(16)
        .enumerate()
        .map(|(i, mut f)| {
            f.id = truncate_clean(&f.id, 64, &format!("fader-{}", i + 1));
            f.label = truncate_clean(&f.label, 32, &format!("Fader {}", i + 1));
            f.level = f.level.min(100);
            f.active = f.active || f.level > 0 || f.flash;
            f
        })
        .collect();
    if out.is_empty() {
        create_default_ma3_faders(scenes, cue_lists)
    } else {
        out
    }
}

pub fn sanitize_workspaces(raw: Option<Vec<WorkspaceLayout>>) -> Vec<WorkspaceLayout> {
    let Some(list) = raw else {
        return default_workspaces();
    };
    let out: Vec<WorkspaceLayout> = list
        .into_iter()
        .take(16)
        .enumerate()
        .map(|(i, mut ws)| {
            ws.id = truncate_clean(&ws.id, 64, &format!("ws-{}", i + 1));
            ws.name = truncate_clean(&ws.name, 40, &format!("Workspace {}", i + 1));
            ws.widgets.truncate(24);
            ws
        })
        .collect();
    if out.is_empty() {
        default_workspaces()
    } else {
        out
    }
}

pub fn build_template_project(
    name: &str,
    description: &str,
    template: &str,
    universe: u16,
    art_cfg: ArtNetConfig,
) -> ProjectFile {
    let id = slugify_project_id(name);
    let now = now_ms();
    let fixtures = if template == "empty" {
        let mut f = default_fixtures()[0].clone();
        f.name = "PAR LED 1".to_string();
        f.universe = Some(universe);
        vec![f]
    } else {
        default_fixtures()
            .into_iter()
            .map(|mut f| {
                f.universe = Some(universe);
                f
            })
            .collect()
    };

    let scenes = if template == "empty" {
        let mut values = HashMap::new();
        values.insert(
            "par-1".to_string(),
            FixtureValues {
                dim: 220,
                r: 255,
                g: 230,
                b: 195,
                ..FixtureValues::off()
            },
        );
        vec![ScenePreset {
            id: "scene-inicio".to_string(),
            name: "Escena inicial".to_string(),
            subtitle: "Blanco cálido".to_string(),
            tone: "white".to_string(),
            shortcut: Some("1".to_string()),
            fade_ms: Some(1200),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values,
        }]
    } else {
        default_scenes()
    };

    let cue_lists = create_default_cue_lists(&scenes);
    let ma3_faders = create_default_ma3_faders(&scenes, &cue_lists);
    let workspaces = default_workspaces();

    ProjectFile {
        format: "escenadmx-project".to_string(),
        version: 1,
        id,
        name: truncate_clean(name, 64, "Nuevo proyecto"),
        description: truncate_clean(description, 200, ""),
        created_at: now,
        updated_at: now,
        data: ProjectData {
            fixtures,
            fixture_library: builtin_fixture_library(),
            scenes,
            fx_presets: default_fx_presets(),
            fx_instances: Vec::new(),
            active_cue_list_id: cue_lists.first().map(|c| c.id.clone()),
            cue_lists: Some(cue_lists),
            ma3_faders: Some(ma3_faders),
            mix_mode: Some("htp-dim-ltp-rest".to_string()),
            global_bpm: Some(120.0),
            color_fx_palette: Some(wolfmix_default_palette()),
            active_workspace_id: workspaces[0].id.clone(),
            workspaces,
            fade_ms: 1500,
            master_dimmer: 100,
            stage_placement: "bottom".to_string(),
            stage_minimized: false,
            art_net_config: art_cfg,
        },
    }
}
