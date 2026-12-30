use crate::dmx::{get_available_interfaces, is_valid_ipv4, is_valid_port, is_valid_universe, lerp_values_map, DMX_UNIVERSE_SIZE};
use crate::fx_engine::{fx_instance_from_preset, infer_wolfmix_rack, FxClockOptions};
use crate::midi_engine::MidiEngine;
use crate::midi_map::{
    apc40_mode_sysex, find_matching_control_indices, MidiAction, MidiButtonMode,
    MidiStorePersisted, WorkspaceMidiLearn,
};
use crate::mixer::trigger_cue_list_transport;
use crate::state::{
    build_template_project, is_safe_project_id, slugify_project_id, write_text_atomic, AppState,
};
use crate::types::{
    now_ms, FixtureConfig, FixtureValues, FxInstance, FxPreset, GdtfFixtureDefinition,
    GdtfShareItem, Ma3FaderSlot, ParameterScope, ProjectSummary, ScenePreset, SharedConsoleState,
    WorkspaceLayout,
};
use crate::ui::brand::{draw_ds_inline_wordmark, draw_neon_brand_line, load_window_icon, BrandAssets};
use crate::ui::cues_view::{show_cues_view, CuesAction};
use crate::ui::dmx_test_view::{show_dmx_test_view, DmxTestAction, DmxTestUiState};
use crate::ui::fader_dock::{show_ws_fader_dock, FaderDockAction, FaderDockState};
use crate::ui::fx_view::{show_fx_view, FxAction};
use crate::ui::ma3_extra_modules::{render_group_editor_modal, GroupEditorEvent};
use crate::ui::ma3_tools::{
    compute_auto_groups, parse_ma3_command, CliCommand, Ma3ToolsState, MacroStep, FADER_PAGE_COUNT,
};
use crate::ui::manual_view::{show_manual_view, ManualAction};
use crate::ui::midi_view::{show_midi_view, MidiUiState, MidiViewAction};
use crate::ui::scenes_view::{show_scenes_view, SceneFilter, SceneViewAction};
use crate::ui::settings_view::{show_settings_view, SettingsAction, SettingsFormState};
use crate::ui::stage_plot::{
    fixture_stage_pos, show_stage_plot, StageDragState, StagePlotAction, STAGE_H, STAGE_W,
};
use crate::ui::theme::{
    apply_console_theme, stages_font, DS_CYAN, MA_BAR, MA_BORDER, MA_CYAN, MA_DIM, MA_GREEN,
    MA_KEY, MA_MUTED, MA_PANEL, MA_RED, MA_SCREEN, MA_TEXT, MA_VOID, MA_YELLOW,
};
use crate::ui::widgets::{keycap_nav, status_led};
use crate::ui::workspace_view::{
    show_workspace_view, WorkspaceAction, WorkspaceCtx, WorkspaceUiState,
};
use eframe::egui::{self, Color32, CornerRadius, Key, Margin, Stroke, Vec2};
use std::collections::HashMap;
use std::fs;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConsoleTab {
    Scenes,
    Manual,
    Fx,
    Cues,
    Workspace,
    Settings,
    Midi,
    DmxTest,
}

struct ActiveFade {
    from: HashMap<String, FixtureValues>,
    to: HashMap<String, FixtureValues>,
    started_at: i64,
    duration_ms: u32,
}

enum GdtfUiEvent {
    LoginResult(Result<String, String>),
    ListResult(Result<Vec<GdtfShareItem>, String>),
    ImportResult(Result<GdtfFixtureDefinition, String>),
}

pub struct EscenaDmxApp {
    state: Arc<AppState>,
    rt: tokio::runtime::Handle,
    tab: ConsoleTab,
    scene_filter: SceneFilter,
    selected_fixture_id: Option<String>,
    selected_fixture_ids: Vec<String>,
    selection_anchor_id: Option<String>,
    selected_fx_id: Option<String>,
    fx_rack_tab: String,
    active_cuelist_id: String,
    active_workspace_id: String,
    workspace_ui: WorkspaceUiState,
    fader_dock: FaderDockState,
    ma3_tools: Ma3ToolsState,
    midi_store: MidiStorePersisted,
    midi_engine: MidiEngine,
    midi_ui: MidiUiState,
    dmx_test_ui: DmxTestUiState,
    new_cue_scene_id: String,
    settings_form: SettingsFormState,
    show_stage_dock: bool,
    stage_popout_open: bool,
    is_fullscreen: bool,
    stage_edit_mode: bool,
    stage_drag: StageDragState,
    save_scene_modal: bool,
    save_scene_name: String,
    save_scene_subtitle: String,
    save_scene_scope: ParameterScope,
    save_scene_fixture_ids: Vec<String>,
    edit_scene_id: Option<String>,
    edit_scene_name: String,
    edit_scene_subtitle: String,
    edit_scene_tone: String,
    edit_scene_shortcut: String,
    edit_scene_fade_ms: u32,
    edit_scene_scope: ParameterScope,
    edit_scene_fixture_ids: Vec<String>,
    edit_scene_overwrite_values: bool,
    gdtf_tx: mpsc::Sender<GdtfUiEvent>,
    gdtf_rx: mpsc::Receiver<GdtfUiEvent>,
    tap_times_ms: Vec<i64>,
    active_fade: Option<ActiveFade>,
    projects_cache: Vec<ProjectSummary>,
    last_projects_refresh: i64,
    toast: Option<(String, Color32, i64)>,
    brand: BrandAssets,
}

impl EscenaDmxApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: Arc<AppState>, rt: tokio::runtime::Handle) -> Self {
        apply_console_theme(&cc.egui_ctx);
        let projects_cache = rt.block_on(state.list_saved_projects());
        let (active_cl, active_ws, first_fix, share_user_init, share_cached) = rt.block_on(async {
            let s = state.shared.read().await;
            let gs = state.gdtf_session.read().await;
            (
                s.active_cue_list_id
                    .clone()
                    .unwrap_or_else(|| "cuelist-principal".to_string()),
                s.active_workspace_id
                    .clone()
                    .unwrap_or_else(|| "ws-ma3-wolfmix".to_string()),
                s.fixtures.as_ref().and_then(|v| v.first()).map(|f| f.id.clone()),
                gs.username.clone().filter(|_| gs.cookie.is_some()),
                gs.cached_list.clone(),
            )
        });

        let (gdtf_tx, gdtf_rx) = mpsc::channel();
        let mut settings_form = SettingsFormState::default();
        if let Some(u) = share_user_init {
            settings_form.share_logged_in = true;
            settings_form.share_username = Some(u);
            settings_form.share_results = share_cached;
        }
        let selected_fixture_ids = first_fix.iter().cloned().collect();
        let selection_anchor_id = first_fix.clone();

        let tools_path = state.state_file_path().with_file_name("ma3-tools.json");
        let ma3_tools = Ma3ToolsState::load_from_path(&tools_path);

        let midi_path = state.state_file_path().with_file_name("midi-mappings.json");
        let midi_store = MidiStorePersisted::load_from_path(&midi_path);
        let mut midi_engine = MidiEngine::new();
        // Auto-connect saved or hinted MIDI ports (e.g. APC40 Mk1 / Mk2) without failing startup.
        if let Some(ref saved_in) = midi_store.selected_in_port {
            let _ = midi_engine.connect_input(saved_in);
        } else if let Some(hint) = midi_store.active_machine().map(|m| m.port_hint.clone()) {
            if let Some(p) = MidiEngine::find_port_by_hint(&midi_engine.in_ports, &hint) {
                let _ = midi_engine.connect_input(&p);
            }
        }
        if let Some(ref saved_out) = midi_store.selected_out_port {
            let _ = midi_engine.connect_output(saved_out);
        } else if let Some(hint) = midi_store.active_machine().map(|m| m.port_hint.clone()) {
            if let Some(p) = MidiEngine::find_port_by_hint(&midi_engine.out_ports, &hint) {
                let _ = midi_engine.connect_output(&p);
            }
        }

        Self {
            state,
            rt,
            tab: ConsoleTab::Scenes,
            scene_filter: SceneFilter::All,
            selected_fixture_id: first_fix,
            selected_fixture_ids,
            selection_anchor_id,
            selected_fx_id: None,
            fx_rack_tab: "beam".to_string(),
            active_cuelist_id: active_cl,
            active_workspace_id: active_ws,
            workspace_ui: WorkspaceUiState::default(),
            fader_dock: FaderDockState::default(),
            ma3_tools,
            midi_store,
            midi_engine,
            midi_ui: MidiUiState::default(),
            dmx_test_ui: DmxTestUiState::default(),
            new_cue_scene_id: String::new(),
            settings_form,
            show_stage_dock: true,
            stage_popout_open: false,
            is_fullscreen: false,
            stage_edit_mode: false,
            stage_drag: StageDragState::default(),
            save_scene_modal: false,
            save_scene_name: String::new(),
            save_scene_subtitle: String::new(),
            save_scene_scope: ParameterScope::full(),
            save_scene_fixture_ids: Vec::new(),
            edit_scene_id: None,
            edit_scene_name: String::new(),
            edit_scene_subtitle: String::new(),
            edit_scene_tone: "amber".to_string(),
            edit_scene_shortcut: String::new(),
            edit_scene_fade_ms: 1500,
            edit_scene_scope: ParameterScope::full(),
            edit_scene_fixture_ids: Vec::new(),
            edit_scene_overwrite_values: false,
            gdtf_tx,
            gdtf_rx,
            tap_times_ms: Vec::new(),
            active_fade: None,
            projects_cache,
            last_projects_refresh: now_ms(),
            toast: None,
            brand: BrandAssets::default(),
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>, color: Color32) {
        self.toast = Some((msg.into(), color, now_ms() + 3200));
    }

    fn refresh_projects(&mut self) {
        self.projects_cache = self.rt.block_on(self.state.list_saved_projects());
        self.last_projects_refresh = now_ms();
    }

    fn trigger_tap_bpm(&mut self) {
        let now = now_ms();
        if let Some(&last) = self.tap_times_ms.last() {
            if now - last > 2200 {
                self.tap_times_ms.clear();
            }
        }
        self.tap_times_ms.push(now);
        if self.tap_times_ms.len() > 6 {
            self.tap_times_ms.remove(0);
        }
        self.state.audio_beat_count.fetch_add(1, Ordering::Relaxed);
        self.state
            .audio_last_beat_at
            .store(now.max(0) as u64, Ordering::Relaxed);

        if self.tap_times_ms.len() >= 2 {
            let mut sum = 0i64;
            for w in self.tap_times_ms.windows(2) {
                sum += w[1] - w[0];
            }
            let avg_ms = sum as f64 / (self.tap_times_ms.len() - 1) as f64;
            if avg_ms > 200.0 {
                let bpm = (60_000.0 / avg_ms).round().clamp(40.0, 240.0);
                let st = Arc::clone(&self.state);
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.global_bpm = Some(bpm);
                    patch.bpm_epoch_ms = Some(now);
                    st.apply_state_patch(patch, Some("desktop-tap".to_string())).await;
                });
                self.set_toast(format!("BPM sincronizado: {bpm:.0}"), MA_CYAN);
            }
        }
    }

    fn trigger_scene(&mut self, scene_id: &str) {
        let st = Arc::clone(&self.state);
        let maybe = self.rt.block_on(async {
            let s = st.shared.read().await;
            let scene = s.scenes.as_ref()?.iter().find(|sc| sc.id == scene_id)?.clone();
            let fixtures = s.fixtures.clone().unwrap_or_default();
            let from = s.live_values.clone().unwrap_or_default();
            let fade_ms = scene.fade_ms.unwrap_or_else(|| s.fade_ms.unwrap_or(1500));
            Some((scene, fixtures, from, fade_ms))
        });

        let Some((scene, fixtures, from, fade_ms)) = maybe else {
            return;
        };

        let mut target = from.clone();
        for f in &fixtures {
            if let Some(val) = scene.values.get(&f.id) {
                target.insert(f.id.clone(), val.clone());
            }
        }

        if fade_ms == 0 {
            self.active_fade = None;
            self.rt.spawn(async move {
                let mut patch = empty_patch();
                patch.live_values = Some(target);
                patch.active_scene_id = Some(scene.id);
                st.apply_state_patch(patch, Some("desktop".to_string())).await;
            });
        } else {
            self.active_fade = Some(ActiveFade {
                from,
                to: target,
                started_at: now_ms(),
                duration_ms: fade_ms,
            });
            let sid = scene.id.clone();
            self.rt.spawn(async move {
                let mut s = st.shared.write().await;
                s.active_scene_id = Some(sid);
                s.revision += 1;
            });
        }
    }

    fn step_scene_fade(&mut self) {
        let Some(ref fade) = self.active_fade else {
            return;
        };
        let elapsed = (now_ms() - fade.started_at).max(0) as f64;
        let t = (elapsed / fade.duration_ms.max(1) as f64).clamp(0.0, 1.0);
        let from = fade.from.clone();
        let to = fade.to.clone();
        let done = t >= 1.0;

        let st = Arc::clone(&self.state);
        self.rt.block_on(async {
            let fixtures = st.shared.read().await.fixtures.clone().unwrap_or_default();
            let frame = if done {
                to
            } else {
                lerp_values_map(&from, &to, t, &fixtures)
            };
            {
                let mut s = st.shared.write().await;
                s.live_values = Some(frame.clone());
                s.revision += 1;
            }
            if !st.has_any_active_playback().await {
                st.rebuild_and_send_dmx(Some(&frame)).await;
            }
            if done {
                st.schedule_persist();
                st.broadcast_json(&serde_json::json!({
                    "type": "dmx:live",
                    "liveValues": frame,
                    "activeSceneId": st.shared.read().await.active_scene_id,
                    "updatedBy": "desktop-fade",
                }));
            }
        });

        if done {
            self.active_fade = None;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context, scenes: &[ScenePreset]) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut fired_scene: Option<String> = None;
        let mut toggle_bo = false;
        let mut go_cue = false;
        let mut back_cue = false;
        let mut tap = false;
        let mut toggle_fullscreen = false;

        ctx.input(|i| {
            if i.key_pressed(Key::F1) {
                self.tab = ConsoleTab::Scenes;
            } else if i.key_pressed(Key::F2) {
                self.tab = ConsoleTab::Manual;
            } else if i.key_pressed(Key::F3) {
                self.tab = ConsoleTab::Fx;
            } else if i.key_pressed(Key::F4) {
                self.tab = ConsoleTab::Cues;
            } else if i.key_pressed(Key::F5) {
                self.tab = ConsoleTab::Workspace;
            } else if i.key_pressed(Key::F6) {
                self.tab = ConsoleTab::Settings;
            } else if i.key_pressed(Key::F7) {
                self.tab = ConsoleTab::Midi;
            } else if i.key_pressed(Key::F8) {
                self.tab = ConsoleTab::DmxTest;
            } else if i.key_pressed(Key::F11) {
                toggle_fullscreen = true;
            } else if i.key_pressed(Key::Space) {
                toggle_bo = true;
            } else if i.key_pressed(Key::G) {
                go_cue = true;
            } else if i.key_pressed(Key::B) {
                back_cue = true;
            } else if i.key_pressed(Key::Escape) {
                if self.midi_ui.learn_action_target.is_some() {
                    self.midi_ui.learn_action_target = None;
                } else if self.midi_ui.workspace_learn_mode {
                    self.midi_ui.workspace_learn_mode = false;
                }
            } else if i.key_pressed(Key::T) {
                tap = true;
            }

            let num_keys = [
                (Key::Num1, "1"),
                (Key::Num2, "2"),
                (Key::Num3, "3"),
                (Key::Num4, "4"),
                (Key::Num5, "5"),
                (Key::Num6, "6"),
                (Key::Num7, "7"),
                (Key::Num8, "8"),
                (Key::Num9, "9"),
            ];
            for (k, lbl) in num_keys {
                if i.key_pressed(k) {
                    if let Some(sc) = scenes.iter().find(|s| s.shortcut.as_deref() == Some(lbl)) {
                        fired_scene = Some(sc.id.clone());
                    }
                }
            }
        });

        if let Some(sid) = fired_scene {
            self.trigger_scene(&sid);
        }
        if toggle_bo {
            let st = Arc::clone(&self.state);
            self.rt.spawn(async move {
                let cur = st.shared.read().await.blackout.unwrap_or(false);
                let mut patch = empty_patch();
                patch.blackout = Some(!cur);
                st.apply_state_patch(patch, Some("desktop".to_string())).await;
            });
        }
        if go_cue {
            let st = Arc::clone(&self.state);
            let cl_id = self.active_cuelist_id.clone();
            self.rt.spawn(async move {
                trigger_cue_list_transport(&st, &cl_id, "go", None).await;
            });
        }
        if back_cue {
            let st = Arc::clone(&self.state);
            let cl_id = self.active_cuelist_id.clone();
            self.rt.spawn(async move {
                trigger_cue_list_transport(&st, &cl_id, "back", None).await;
            });
        }
        if tap {
            self.trigger_tap_bpm();
        }
        if toggle_fullscreen {
            self.toggle_fullscreen(ctx);
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        let current = ctx
            .input(|i| i.viewport().fullscreen)
            .unwrap_or(self.is_fullscreen);
        let next = !current;
        self.is_fullscreen = next;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(next));
    }

    fn save_current_project(&mut self) {
        let st = Arc::clone(&self.state);
        let ok = self.rt.block_on(async {
            st.ensure_projects_dir();
            let (existing_id, cur_name, cur_desc) = {
                let s = st.shared.read().await;
                (
                    s.active_project_id.clone().filter(|id| is_safe_project_id(id)),
                    s.active_project_name.clone().unwrap_or_else(|| "Proyecto principal".to_string()),
                    s.active_project_description.clone().unwrap_or_default(),
                )
            };
            let id = existing_id.unwrap_or_else(|| slugify_project_id(&cur_name));
            let created = st.read_project_by_id(&id).map(|f| f.created_at);
            let file = st.build_project_from_current(id.clone(), cur_name, cur_desc, created).await;
            let Some(path) = st.resolve_project_path(&id) else {
                return false;
            };
            let Ok(json) = serde_json::to_string_pretty(&file) else {
                return false;
            };
            if write_text_atomic(&path, &json).is_err() {
                return false;
            }
            let snap = {
                let mut s = st.shared.write().await;
                s.active_project_id = Some(id);
                s.project_dirty = Some(false);
                s.revision += 1;
                s.clone()
            };
            st.schedule_persist();
            st.broadcast_json(&serde_json::json!({"type": "state:patch", "state": snap}));
            true
        });
        if ok {
            self.refresh_projects();
            self.set_toast("Proyecto guardado", MA_GREEN);
        } else {
            self.set_toast("Error al guardar el proyecto", MA_RED);
        }
    }
}

impl eframe::App for EscenaDmxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.brand.ensure_loaded(ctx);
        if let Some(fs) = ctx.input(|i| i.viewport().fullscreen) {
            self.is_fullscreen = fs;
        }
        self.step_scene_fade();

        // Drain async gdtf-share.com events
        while let Ok(ev) = self.gdtf_rx.try_recv() {
            match ev {
                GdtfUiEvent::LoginResult(Ok(user)) => {
                    self.settings_form.share_logged_in = true;
                    self.settings_form.share_username = Some(user.clone());
                    self.settings_form.share_pass.clear();
                    self.settings_form.share_status_msg = Some((format!("Sesión iniciada como {user}. Cargando catálogo..."), false));
                    self.set_toast(format!("GDTF Share: conectado como {user}"), MA_GREEN);
                    // Auto-fetch catalog right after login
                    let st = Arc::clone(&self.state);
                    let tx = self.gdtf_tx.clone();
                    self.rt.spawn(async move {
                        let res = crate::gdtf::fetch_gdtf_share_list(&st).await;
                        let _ = tx.send(GdtfUiEvent::ListResult(res));
                    });
                }
                GdtfUiEvent::LoginResult(Err(err)) => {
                    self.settings_form.share_busy = false;
                    self.settings_form.share_logged_in = false;
                    self.settings_form.share_status_msg = Some((err.clone(), true));
                    self.set_toast(err, MA_RED);
                }
                GdtfUiEvent::ListResult(Ok(list)) => {
                    self.settings_form.share_busy = false;
                    let count = list.len();
                    self.settings_form.share_results = list;
                    self.settings_form.share_status_msg = Some((format!("Catálogo cargado: {count} fixtures."), false));
                }
                GdtfUiEvent::ListResult(Err(err)) => {
                    self.settings_form.share_busy = false;
                    self.settings_form.share_status_msg = Some((err.clone(), true));
                    self.set_toast(err, MA_RED);
                }
                GdtfUiEvent::ImportResult(Ok(def)) => {
                    self.settings_form.share_busy = false;
                    let name = format!("{} {}", def.manufacturer, def.name);
                    self.settings_form.share_status_msg = Some((format!("Importado perfil GDTF: {name}"), false));
                    self.set_toast(format!("GDTF importado: {name}"), MA_GREEN);
                }
                GdtfUiEvent::ImportResult(Err(err)) => {
                    self.settings_form.share_busy = false;
                    self.settings_form.share_status_msg = Some((err.clone(), true));
                    self.set_toast(err, MA_RED);
                }
            }
        }

        if now_ms() - self.last_projects_refresh > 8000 {
            self.refresh_projects();
        }

        // Snapshot shared state quickly for this frame
        let (shared, artnet_status, dmx_buffer, blended_values, has_playback, scene_faders) = self.rt.block_on(async {
            let s = self.state.shared.read().await.clone();
            let art_buf = self.state.artnet.read().await.dmx_buffer;
            let status = self.state.public_artnet_status().await;
            let active_pb = self.state.has_any_active_playback().await;
            let sf = self.state.scene_faders.read().await.clone();
            let vals = if active_pb {
                self.state.last_blended.read().await.clone()
            } else {
                s.live_values.clone().unwrap_or_default()
            };
            (s, status, art_buf, vals, active_pb, sf)
        });

        let fixtures = shared.fixtures.clone().unwrap_or_default();
        let library = shared.fixture_library.clone().unwrap_or_default();
        let scenes = shared.scenes.clone().unwrap_or_default();
        let fx_presets = shared.fx_presets.clone().unwrap_or_default();
        let fx_instances = shared.fx_instances.clone().unwrap_or_default();
        let cue_lists = shared.cue_lists.clone().unwrap_or_default();
        let ma3_faders = shared.ma3_faders.clone().unwrap_or_default();
        let workspaces = shared.workspaces.clone().unwrap_or_default();
        let global_bpm = shared.global_bpm.unwrap_or(120.0);
        let bpm_epoch_ms = shared.bpm_epoch_ms.unwrap_or(self.state.fx_start_time);
        let master_dimmer = shared.master_dimmer.unwrap_or(100);
        let blackout = shared.blackout.unwrap_or(false);
        let fade_ms = shared.fade_ms.unwrap_or(1500);
        let mix_mode = shared.mix_mode.clone().unwrap_or_else(|| "htp-dim-ltp-rest".to_string());
        let project_name = shared.active_project_name.clone().unwrap_or_else(|| "Proyecto principal".to_string());
        let project_dirty = shared.project_dirty.unwrap_or(false);
        let default_palette = shared.color_fx_palette.clone().unwrap_or_default();
        let audio_beats = self.state.audio_beat_count.load(Ordering::Relaxed);
        let audio_last = self.state.audio_last_beat_at.load(Ordering::Relaxed) as i64;

        self.handle_shortcuts(ctx, &scenes);

        // Advance stopwatch, countdown, and timecode clocks; dispatch fired timecode events
        let tc_fired = self.ma3_tools.tick(now_ms());
        // Advance DMX channel test sweep (continues cleanly even when peeking at other tabs)
        if self.dmx_test_ui.tick(now_ms()) {
            let st = Arc::clone(&self.state);
            let uni = self.dmx_test_ui.universe;
            let chans = self.dmx_test_ui.channels;
            self.rt.spawn(async move {
                st.set_dmx_test_state(true, uni, chans).await;
            });
        }
        for ev in tc_fired {
            match ev.action_kind.as_str() {
                "cue-go" => {
                    let st = Arc::clone(&self.state);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "go", None).await;
                    });
                }
                "cue-back" => {
                    let st = Arc::clone(&self.state);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "back", None).await;
                    });
                }
                "cue-off" => {
                    let st = Arc::clone(&self.state);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "off", None).await;
                    });
                }
                "blackout" => {
                    let st = Arc::clone(&self.state);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.blackout = Some(true);
                        st.apply_state_patch(patch, Some("timecode".to_string())).await;
                    });
                }
                "off-fx" => {
                    self.handle_fx_action(FxAction::StopAll, &fx_presets, &fx_instances);
                }
                "macro" => {
                    self.execute_ma3_macro(&ev.target_id);
                }
                "scene" => {
                    if !ev.target_id.is_empty() {
                        self.handle_scene_action(SceneViewAction::TriggerScene(ev.target_id));
                    }
                }
                "group" => {
                    if let Some(g) = self.ma3_tools.data.groups.iter().find(|g| g.id == ev.target_id)
                    {
                        let valid: Vec<String> = g
                            .fixture_ids
                            .iter()
                            .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                            .cloned()
                            .collect();
                        if !valid.is_empty() {
                            self.selected_fixture_id = valid.first().cloned();
                            self.selection_anchor_id = valid.first().cloned();
                            self.selected_fixture_ids = valid;
                        }
                    }
                }
                _ => {}
            }
        }
        let tools_path = self.state.state_file_path().with_file_name("ma3-tools.json");
        self.ma3_tools.save_if_dirty(&tools_path);

        // Poll incoming hardware MIDI events (globally active across all tabs)
        self.process_incoming_midi(
            &fixtures,
            &scenes,
            &fx_presets,
            &fx_instances,
            &ma3_faders,
            blackout,
        );

        // Request smooth repaint rate (60Hz while animating/fading, 30Hz for live FX scene previews, 4Hz when idle)
        let has_fx_scene_preview = matches!(self.tab, ConsoleTab::Scenes | ConsoleTab::Workspace)
            && scenes.iter().any(|s| {
                s.fx_snapshot
                    .as_ref()
                    .map(|v| v.iter().any(|i| i.enabled && i.level.unwrap_or(100.0) > 0.0))
                    .unwrap_or(false)
            });
        if has_playback || self.active_fade.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if has_fx_scene_preview
            || self.ma3_tools.needs_fast_repaint()
            || self.midi_ui.workspace_learn_mode
            || self.dmx_test_ui.sweep_running
            || (self.tab == ConsoleTab::DmxTest && self.dmx_test_ui.active)
            || (self.midi_store.enabled && self.midi_engine.is_input_connected())
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.settings_form.share_busy {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // ── Unified Top Hardware Console Header (fixed 3-zone layout, zero overlap) ──
        let header_resp = egui::TopBottomPanel::top("top_header")
            .frame(
                egui::Frame::new()
                    .fill(MA_BAR)
                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                let total_w = ui.available_width();
                let left_w = 248.0_f32;
                let nav_w = 640.0_f32;
                let right_min_w = 446.0_f32;
                let single_row = total_w >= left_w + nav_w + right_min_w + 24.0;

                if single_row {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        // Zone 1: DESKONTROLLED STAGES Horizontal Logo + Project Save + Art-Net LED
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 44.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_max_width(left_w);
                                ui.spacing_mut().item_spacing.x = 8.0;
                                self.brand.show_horizontal(ui, 114.0, 42.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if ui
                                            .small_button(egui::RichText::new("Guardar").size(10.0).color(MA_TEXT))
                                            .clicked()
                                        {
                                            self.save_current_project();
                                        }
                                        if project_dirty {
                                            ui.label(egui::RichText::new("*").size(11.0).strong().color(MA_YELLOW));
                                        }
                                    });
                                    let led_col = match artnet_status.last_mode.as_str() {
                                        "live" => MA_GREEN,
                                        "error" => MA_RED,
                                        _ => MA_MUTED,
                                    };
                                    let art_lbl = format!("Art-Net: {}", artnet_status.last_mode.to_uppercase());
                                    status_led(ui, artnet_status.last_mode == "live", led_col, &art_lbl);
                                });
                            },
                        );

                        ui.separator();

                        // Zone 2: Hardware Keycap Navigation (F1 - F6)
                        ui.allocate_ui_with_layout(
                            Vec2::new(nav_w, 40.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let nav_items = [
                                    (ConsoleTab::Scenes, "F1", "ESCENAS"),
                                    (ConsoleTab::Manual, "F2", "MANUAL"),
                                    (ConsoleTab::Fx, "F3", "FX"),
                                    (ConsoleTab::Cues, "F4", "CUELISTS"),
                                    (ConsoleTab::Workspace, "F5", "WORKSPACE"),
                                    (ConsoleTab::Settings, "F6", "PATCH / NET"),
                                    (ConsoleTab::Midi, "F7", "MIDI"),
                                    (ConsoleTab::DmxTest, "F8", "TEST DMX"),
                                ];
                                for (t, key_h, lbl) in nav_items {
                                    if keycap_nav(ui, key_h, lbl, self.tab == t).clicked() {
                                        self.tab = t;
                                    }
                                }
                            },
                        );

                        ui.separator();

                        // Zone 3: Master + Blackout + Full On + Fade + BPM/TAP (strictly horizontal!)
                        let rem_w = (total_w - left_w - nav_w - 36.0).max(right_min_w);
                        ui.allocate_ui_with_layout(
                            Vec2::new(rem_w, 40.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Fullscreen toggle button (F11) with crisp GPU-painted corner brackets
                                if fullscreen_icon_button(ui, self.is_fullscreen).clicked() {
                                    self.toggle_fullscreen(ctx);
                                }

                                // BPM + TAP pill
                                egui::Frame::new()
                                    .fill(MA_VOID)
                                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        if ui
                                            .add(
                                                egui::Button::new(egui::RichText::new("TAP").size(10.0).strong().color(MA_CYAN))
                                                    .fill(MA_KEY)
                                                    .min_size(Vec2::new(34.0, 22.0)),
                                            )
                                            .on_hover_text("Tecla T: sincronizar BPM")
                                            .clicked()
                                        {
                                            self.trigger_tap_bpm();
                                        }
                                        let bpm_txt = format!("{global_bpm:.0} BPM");
                                        ui.label(egui::RichText::new(bpm_txt).size(11.0).strong().monospace().color(MA_TEXT));
                                    });

                                // Compact Fade control
                                egui::Frame::new()
                                    .fill(MA_VOID)
                                    .stroke(Stroke::new(1.0_f32, MA_BORDER))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let mut fade_sec = fade_ms as f32 / 1000.0;
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut fade_sec)
                                                    .range(0.0..=10.0)
                                                    .speed(0.1)
                                                    .suffix("s"),
                                            )
                                            .changed()
                                        {
                                            let st = Arc::clone(&self.state);
                                            let next_ms = (fade_sec * 1000.0).round() as u32;
                                            self.rt.spawn(async move {
                                                let mut patch = empty_patch();
                                                patch.fade_ms = Some(next_ms);
                                                st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                            });
                                        }
                                        ui.label(egui::RichText::new("FADE").size(9.5).strong().color(MA_MUTED));
                                    });

                                // FULL ON amber button (clean ASCII text, no missing glyph)
                                let full_btn = egui::Button::new(
                                    egui::RichText::new("FULL ON").size(10.0).strong().color(MA_YELLOW),
                                )
                                .fill(Color32::from_rgb(0x2A, 0x24, 0x16))
                                .stroke(Stroke::new(1.0_f32, MA_YELLOW))
                                .min_size(Vec2::new(64.0, 30.0));
                                if ui.add(full_btn).on_hover_text("Todos los focos al 100% y quitar Blackout").clicked() {
                                    let st = Arc::clone(&self.state);
                                    self.active_fade = None;
                                    self.rt.spawn(async move {
                                        let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                                        let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                                        for f in fxs {
                                            let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                                            e.dim = 255;
                                            e.r = 255;
                                            e.g = 246;
                                            e.b = 234;
                                        }
                                        let mut patch = empty_patch();
                                        patch.live_values = Some(lv);
                                        patch.blackout = Some(false);
                                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                    });
                                }

                                // BLACKOUT button
                                let bo_btn = egui::Button::new(
                                    egui::RichText::new(if blackout { "BLACKOUT ON" } else { "BLACKOUT" })
                                        .size(10.0)
                                        .strong()
                                        .color(if blackout { Color32::WHITE } else { MA_RED }),
                                )
                                .fill(if blackout { MA_RED } else { MA_KEY })
                                .stroke(Stroke::new(1.0_f32, if blackout { MA_RED } else { MA_BORDER }))
                                .min_size(Vec2::new(72.0, 30.0));
                                if ui.add(bo_btn).on_hover_text("Espacio: alternar Blackout").clicked() {
                                    let st = Arc::clone(&self.state);
                                    self.rt.spawn(async move {
                                        let mut patch = empty_patch();
                                        patch.blackout = Some(!blackout);
                                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                    });
                                }

                                // Inline MASTER dimmer slider (horizontal, never wraps!)
                                let mut m = master_dimmer as f32;
                                let m_pct = format!("{master_dimmer}%");
                                ui.label(egui::RichText::new(m_pct).size(10.5).strong().monospace().color(MA_YELLOW));
                                if ui
                                    .add_sized([82.0, 18.0], egui::Slider::new(&mut m, 0.0..=100.0).show_value(false))
                                    .changed()
                                {
                                    let st = Arc::clone(&self.state);
                                    let mv = m.round() as u8;
                                    self.rt.spawn(async move {
                                        let mut patch = empty_patch();
                                        patch.master_dimmer = Some(mv);
                                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                    });
                                }
                                ui.label(egui::RichText::new("MASTER").size(9.5).strong().color(MA_MUTED));
                            },
                        );
                    });
                } else {
                    // Two-row compact fallback for narrow windows (< 1160px)
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        ui.horizontal_wrapped(|ui| {
                            self.brand.show_icon(ui, 24.0);
                            self.brand.show_wordmark(ui, 92.0, 22.0);
                            if ui.small_button("Guardar").clicked() {
                                self.save_current_project();
                            }
                            let led_col = match artnet_status.last_mode.as_str() {
                                "live" => MA_GREEN,
                                "error" => MA_RED,
                                _ => MA_MUTED,
                            };
                            let art_lbl = format!("Art-Net: {}", artnet_status.last_mode.to_uppercase());
                            status_led(ui, artnet_status.last_mode == "live", led_col, &art_lbl);
                            ui.separator();
                            ui.label(egui::RichText::new("MASTER").size(9.5).strong().color(MA_MUTED));
                            let mut m = master_dimmer as f32;
                            if ui.add_sized([90.0, 18.0], egui::Slider::new(&mut m, 0.0..=100.0).suffix("%")).changed() {
                                let st = Arc::clone(&self.state);
                                let mv = m.round() as u8;
                                self.rt.spawn(async move {
                                    let mut patch = empty_patch();
                                    patch.master_dimmer = Some(mv);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("BLACKOUT").size(10.0).strong().color(if blackout { Color32::WHITE } else { MA_RED })).fill(if blackout { MA_RED } else { MA_KEY })).clicked() {
                                let st = Arc::clone(&self.state);
                                self.rt.spawn(async move {
                                    let mut patch = empty_patch();
                                    patch.blackout = Some(!blackout);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("FULL ON").size(10.0).strong().color(MA_YELLOW)).fill(Color32::from_rgb(0x2A, 0x24, 0x16))).clicked() {
                                let st = Arc::clone(&self.state);
                                self.active_fade = None;
                                self.rt.spawn(async move {
                                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                                    let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                                    for f in fxs {
                                        let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                                        e.dim = 255;
                                        e.r = 255;
                                        e.g = 246;
                                        e.b = 234;
                                    }
                                    let mut patch = empty_patch();
                                    patch.live_values = Some(lv);
                                    patch.blackout = Some(false);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            let bpm_txt = format!("{global_bpm:.0} BPM");
                            ui.label(egui::RichText::new(bpm_txt).size(10.5).monospace().color(MA_CYAN));
                            if ui.small_button("TAP").clicked() {
                                self.trigger_tap_bpm();
                            }
                            if fullscreen_icon_button(ui, self.is_fullscreen).clicked() {
                                self.toggle_fullscreen(ctx);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let nav_items = [
                                (ConsoleTab::Scenes, "F1", "ESCENAS"),
                                (ConsoleTab::Manual, "F2", "MANUAL"),
                                (ConsoleTab::Fx, "F3", "FX"),
                                (ConsoleTab::Cues, "F4", "CUELISTS"),
                                (ConsoleTab::Workspace, "F5", "WORKSPACE"),
                                (ConsoleTab::Settings, "F6", "PATCH / NET"),
                                (ConsoleTab::Midi, "F7", "MIDI"),
                                (ConsoleTab::DmxTest, "F8", "TEST DMX"),
                            ];
                            for (t, key_h, lbl) in nav_items {
                                if keycap_nav(ui, key_h, lbl, self.tab == t).clicked() {
                                    self.tab = t;
                                }
                            }
                        });
                    });
                }
            });
        // Signature neon brand gradient energy line below header bar
        let hrect = header_resp.response.rect;
        let hp = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("ds_header_brand_line"),
        ));
        draw_neon_brand_line(&hp, hrect.left(), hrect.right(), hrect.bottom() - 2.0, 2.0);

        // ── Bottom Bar: Full-width Docked MA3 Fader Wing on Workspace tab, Status Strip elsewhere ──
        let ws_midi_learn = WorkspaceMidiLearn::from_store(
            &self.midi_store,
            self.midi_ui.workspace_learn_mode,
            self.midi_ui.learn_action_target.clone(),
            self.midi_engine.is_input_connected(),
        );
        if self.tab == ConsoleTab::Workspace {
            if let Some(dock_act) = show_ws_fader_dock(
                ctx,
                &mut self.fader_dock,
                &ma3_faders,
                &scenes,
                &cue_lists,
                &fx_presets,
                global_bpm,
                master_dimmer,
                blackout,
                self.ma3_tools.data.active_fader_page,
                &ws_midi_learn,
            ) {
                self.handle_fader_dock_action(dock_act);
            }
        } else {
            egui::TopBottomPanel::bottom("master_bar")
                .frame(
                    egui::Frame::new()
                        .fill(MA_BAR)
                        .stroke(Stroke::new(1.0_f32, MA_BORDER))
                        .inner_margin(Margin::symmetric(12, 4)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        self.brand.show_icon(ui, 15.0);
                        draw_ds_inline_wordmark(ui, 9.5);
                        ui.separator();
                        let proj_txt = format!("{project_name} · F1-F8 Vistas · F11 Pantalla completa · 1-9 Escenas · G Go · B Back · T Tap BPM · Espacio Blackout");
                        ui.label(egui::RichText::new(proj_txt).size(10.0).color(MA_DIM));
                        if self.dmx_test_ui.active && self.tab != ConsoleTab::DmxTest {
                            ui.separator();
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(format!(
                                            "● TEST DMX U{} ACTIVO",
                                            self.dmx_test_ui.universe
                                        ))
                                        .size(9.8)
                                        .strong()
                                        .color(Color32::BLACK),
                                    )
                                    .fill(MA_YELLOW),
                                )
                                .on_hover_text("Ir a F8 Test DMX")
                                .clicked()
                            {
                                self.tab = ConsoleTab::DmxTest;
                            }
                        }

                        if let Some((ref msg, col, until)) = self.toast {
                            if now_ms() < until {
                                ui.separator();
                                ui.label(egui::RichText::new(msg).color(col).size(11.0).strong());
                            } else {
                                self.toast = None;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button(if self.stage_popout_open { "Cerrar Stage" } else { "Stage [Pop]" })
                                .on_hover_text("Abrir escenario en ventana independiente (multimonitor)")
                                .clicked()
                            {
                                self.stage_popout_open = !self.stage_popout_open;
                            }
                            if ui
                                .small_button(if self.show_stage_dock { "Ocultar Stage" } else { "Mostrar Stage" })
                                .clicked()
                            {
                                self.show_stage_dock = !self.show_stage_dock;
                            }
                        });
                    });
                });
        }

        // ── Optional Dockable Right Stage Plot Panel (hidden on Workspace, MIDI & DMX Test so they get 100% width) ──
        if !matches!(self.tab, ConsoleTab::Workspace | ConsoleTab::Midi | ConsoleTab::DmxTest)
            && self.show_stage_dock
            && !self.stage_popout_open
        {
            egui::SidePanel::right("stage_dock_panel")
                .resizable(true)
                .default_width(390.0)
                .min_width(260.0)
                .frame(
                    egui::Frame::new()
                        .fill(MA_PANEL)
                        .stroke(Stroke::new(1.0_f32, MA_BORDER))
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        self.brand.show_icon(ui, 18.0);
                        ui.label(egui::RichText::new("ESCENARIO EN VIVO").font(stages_font(12.0)).color(DS_CYAN));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.toggle_value(&mut self.stage_edit_mode, "Editar pos");
                        });
                    });
                    ui.separator();

                    if let Some(act) = show_stage_plot(
                        ui,
                        &fixtures,
                        &blended_values,
                        &library,
                        master_dimmer,
                        blackout,
                        self.selected_fixture_id.as_deref(),
                        self.stage_edit_mode,
                        &mut self.stage_drag,
                        320.0,
                    ) {
                        self.handle_stage_action(act);
                    }

                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if self.stage_edit_mode {
                            "Arrastra los focos o sus puntos cian de puntería para recolocarlos."
                        } else {
                            "Haz clic en un foco para seleccionarlo. Usa 'Stage [Pop]' para segundo monitor."
                        })
                        .size(11.0)
                        .color(MA_MUTED),
                    );
                });
        }

        // ── Native Multi-Monitor Pop-Out Stage Plot Window ──
        if self.stage_popout_open {
            let vp_id = egui::ViewportId::from_hash_of("escenadmx_stage_popout");
            let mut builder = egui::ViewportBuilder::default()
                .with_title("DESKONTROLLED STAGES — Escenario en Vivo")
                .with_inner_size([840.0, 390.0])
                .with_min_inner_size([480.0, 240.0]);
            if let Some(icon) = load_window_icon() {
                builder = builder.with_icon(Arc::new(icon));
            }
            let mut close_pop = false;
            ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
                if vctx.input(|i| i.viewport().close_requested()) {
                    close_pop = true;
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(MA_SCREEN).inner_margin(Margin::same(10)))
                    .show(vctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("DESKONTROLLED STAGES  ·  ESCENARIO EN VIVO").font(stages_font(12.5)).color(DS_CYAN));
                            ui.toggle_value(&mut self.stage_edit_mode, "Editar posiciones");
                        });
                        if let Some(act) = show_stage_plot(
                            ui,
                            &fixtures,
                            &blended_values,
                            &library,
                            master_dimmer,
                            blackout,
                            self.selected_fixture_id.as_deref(),
                            self.stage_edit_mode,
                            &mut self.stage_drag,
                            720.0,
                        ) {
                            self.handle_stage_action(act);
                        }
                    });
            });
            if close_pop {
                self.stage_popout_open = false;
            }
        }

        // ── Main Central Workspace ──
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(MA_SCREEN).inner_margin(Margin::same(10)))
            .show(ctx, |ui| match self.tab {
                ConsoleTab::Scenes => {
                    let clock_opts = FxClockOptions {
                        global_bpm,
                        bpm_epoch_ms,
                        audio_beat_count: audio_beats,
                        audio_last_beat_at: audio_last,
                    };
                    if let Some(act) = show_scenes_view(
                        ui,
                        &scenes,
                        &fixtures,
                        &library,
                        clock_opts,
                        shared.active_scene_id.as_deref(),
                        &scene_faders,
                        &mut self.scene_filter,
                        false,
                    ) {
                        self.handle_scene_action(act);
                    }
                }
                ConsoleTab::Manual => {
                    if let Some(act) = show_manual_view(
                        ui,
                        &fixtures,
                        &self.ma3_tools.data.groups,
                        &blended_values,
                        &library,
                        &mut self.selected_fixture_id,
                        &mut self.selected_fixture_ids,
                        &mut self.selection_anchor_id,
                    ) {
                        let st = Arc::clone(&self.state);
                        match act {
                            ManualAction::ApplyPatchSelected { ids, patch } => {
                                if !ids.is_empty() && !patch.is_empty() {
                                    self.active_fade = None;
                                    self.rt.spawn(async move {
                                        let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                                        for id in ids {
                                            if patch.clear_all {
                                                lv.insert(id, FixtureValues::off());
                                                continue;
                                            }
                                            let entry = lv.entry(id).or_insert_with(FixtureValues::off);
                                            if let Some(v) = patch.dim { entry.dim = v; }
                                            if let Some(v) = patch.r { entry.r = v; }
                                            if let Some(v) = patch.g { entry.g = v; }
                                            if let Some(v) = patch.b { entry.b = v; }
                                            if let Some(v) = patch.uv { entry.uv = v; }
                                            if let Some(v) = patch.shutter { entry.shutter = v; }
                                            if let Some(v) = patch.macro_color { entry.macro_color = v; }
                                            if let Some(v) = patch.macro_speed { entry.macro_speed = v; }
                                            if !patch.raw_updates.is_empty() {
                                                let raw = entry.raw.get_or_insert_with(HashMap::new);
                                                for &(off, val) in &patch.raw_updates {
                                                    raw.insert(off, val);
                                                }
                                            }
                                        }
                                        let mut sp = empty_patch();
                                        sp.live_values = Some(lv);
                                        st.apply_state_patch(sp, Some("desktop".to_string())).await;
                                    });
                                }
                            }
                            ManualAction::ApplySwatchSelected { ids, r, g, b, uv } => {
                                if !ids.is_empty() {
                                    self.active_fade = None;
                                    self.rt.spawn(async move {
                                        let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                                        for id in ids {
                                            let entry = lv.entry(id).or_insert_with(FixtureValues::off);
                                            entry.r = r;
                                            entry.g = g;
                                            entry.b = b;
                                            entry.uv = uv;
                                            if entry.dim == 0 {
                                                entry.dim = 220;
                                            }
                                        }
                                        let mut patch = empty_patch();
                                        patch.live_values = Some(lv);
                                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                    });
                                }
                            }
                            ManualAction::SetAllDim(dim) => {
                                self.active_fade = None;
                                self.rt.spawn(async move {
                                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                                    let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                                    for f in fxs {
                                        let entry = lv.entry(f.id).or_insert_with(FixtureValues::off);
                                        entry.dim = dim;
                                    }
                                    let mut patch = empty_patch();
                                    patch.live_values = Some(lv);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            ManualAction::OpenSaveScene => {
                                self.save_scene_name.clear();
                                self.save_scene_subtitle.clear();
                                self.save_scene_scope = ParameterScope::full();
                                let preselected: Vec<String> = self
                                    .selected_fixture_ids
                                    .iter()
                                    .filter(|id| fixtures.iter().any(|f| &f.id == *id))
                                    .cloned()
                                    .collect();
                                self.save_scene_fixture_ids = if preselected.is_empty() {
                                    fixtures.iter().map(|f| f.id.clone()).collect()
                                } else {
                                    preselected
                                };
                                self.save_scene_modal = true;
                            }
                            ManualAction::OpenGroupEditor(gid_opt) => {
                                if let Some(gid) = gid_opt {
                                    self.ma3_tools.open_edit_group_editor(&gid);
                                } else {
                                    let initial = self.selected_fixture_ids.clone();
                                    self.ma3_tools.open_new_group_editor(initial);
                                }
                            }
                        }
                    }
                }
                ConsoleTab::Fx => {
                    if let Some(act) = show_fx_view(
                        ui,
                        &fixtures,
                        &fx_presets,
                        &fx_instances,
                        &mut self.selected_fx_id,
                        &mut self.fx_rack_tab,
                        global_bpm,
                        bpm_epoch_ms,
                        audio_beats,
                        audio_last,
                        &default_palette,
                    ) {
                        self.handle_fx_action(act, &fx_presets, &fx_instances);
                    }
                }
                ConsoleTab::Cues => {
                    if let Some(act) = show_cues_view(
                        ui,
                        &cue_lists,
                        &mut self.active_cuelist_id,
                        &ma3_faders,
                        &scenes,
                        &fx_presets,
                        &mix_mode,
                        &mut self.new_cue_scene_id,
                    ) {
                        let st = Arc::clone(&self.state);
                        match act {
                            CuesAction::Transport { cue_list_id, action, index } => {
                                self.rt.spawn(async move {
                                    trigger_cue_list_transport(&st, &cue_list_id, &action, index).await;
                                });
                            }
                            CuesAction::FaderLive { fader_id, level, flash } => {
                                let now = now_ms();
                                self.rt.spawn(async move {
                                    let snap = {
                                        let mut s = st.shared.write().await;
                                        if let Some(ref mut faders) = s.ma3_faders {
                                            if let Some(fd) = faders.iter_mut().find(|f| f.id == fader_id) {
                                                let prev_active = fd.active;
                                                fd.level = level;
                                                fd.flash = flash;
                                                let now_active = level > 0 || flash;
                                                fd.active = now_active;
                                                if !prev_active && now_active {
                                                    fd.activated_at = now;
                                                } else if !now_active {
                                                    fd.activated_at = 0;
                                                }
                                            }
                                        }
                                        s.revision += 1;
                                        s.clone()
                                    };
                                    st.schedule_persist();
                                    st.broadcast_json(&serde_json::json!({"type": "state:patch", "state": snap}));
                                });
                            }
                            CuesAction::SetFaderTarget { fader_id, target_type, target_id, label } => {
                                self.rt.spawn(async move {
                                    let mut faders = st.shared.read().await.ma3_faders.clone().unwrap_or_default();
                                    if let Some(fd) = faders.iter_mut().find(|f| f.id == fader_id) {
                                        fd.target_type = target_type;
                                        fd.target_id = target_id;
                                        fd.label = label;
                                    }
                                    let mut patch = empty_patch();
                                    patch.ma3_faders = Some(faders);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            CuesAction::SetMixMode(m) => {
                                self.rt.spawn(async move {
                                    let mut patch = empty_patch();
                                    patch.mix_mode = Some(m);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                            CuesAction::AddCueFromScene { cue_list_id, scene_id } => {
                                self.rt.spawn(async move {
                                    let (mut cls, sc_opt) = {
                                        let s = st.shared.read().await;
                                        (
                                            s.cue_lists.clone().unwrap_or_default(),
                                            s.scenes.as_ref().and_then(|v| v.iter().find(|sc| sc.id == scene_id).cloned()),
                                        )
                                    };
                                    if let (Some(cl), Some(sc)) = (cls.iter_mut().find(|c| c.id == cue_list_id), sc_opt) {
                                        let next_num = cl.cues.len() as f64 + 1.0;
                                        cl.cues.push(crate::types::CueItem {
                                            id: format!("cue-{}", now_ms()),
                                            number: next_num,
                                            name: sc.name,
                                            scene_id: Some(sc.id),
                                            scope: None,
                                            fade_ms: sc.fade_ms.unwrap_or(1500),
                                            delay_ms: 0,
                                            trigger: "manual".to_string(),
                                        });
                                        let mut patch = empty_patch();
                                        patch.cue_lists = Some(cls);
                                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                    }
                                });
                            }
                            CuesAction::DeleteCue { cue_list_id, cue_id } => {
                                self.rt.spawn(async move {
                                    let mut cls = st.shared.read().await.cue_lists.clone().unwrap_or_default();
                                    if let Some(cl) = cls.iter_mut().find(|c| c.id == cue_list_id) {
                                        cl.cues.retain(|c| c.id != cue_id);
                                    }
                                    let mut patch = empty_patch();
                                    patch.cue_lists = Some(cls);
                                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                                });
                            }
                        }
                    }
                }
                ConsoleTab::Workspace => {
                    let mut wctx = WorkspaceCtx {
                        workspaces: &workspaces,
                        active_workspace_id: &mut self.active_workspace_id,
                        fixtures: &fixtures,
                        library: &library,
                        scenes: &scenes,
                        fx_presets: &fx_presets,
                        fx_instances: &fx_instances,
                        cue_lists: &cue_lists,
                        active_cuelist_id: &mut self.active_cuelist_id,
                        ma3_faders: &ma3_faders,
                        blended_values: &blended_values,
                        dmx_buffer: &dmx_buffer,
                        scene_faders: &scene_faders,
                        active_scene_id: shared.active_scene_id.as_deref(),
                        selected_fixture_id: &mut self.selected_fixture_id,
                        selected_fixture_ids: &mut self.selected_fixture_ids,
                        ma3_tools: &mut self.ma3_tools,
                        fx_rack_tab: &mut self.fx_rack_tab,
                        stage_edit_mode: self.stage_edit_mode,
                        stage_drag: &mut self.stage_drag,
                        master_dimmer,
                        blackout,
                        fade_ms,
                        mix_mode: &mix_mode,
                        global_bpm,
                        bpm_epoch_ms,
                        audio_beats,
                        audio_last,
                        default_palette: &default_palette,
                        midi_learn: ws_midi_learn.clone(),
                    };
                    if let Some(act) = show_workspace_view(ui, &mut self.workspace_ui, &mut wctx) {
                        self.handle_workspace_action(act, &fixtures, &scenes, &fx_presets, &fx_instances, global_bpm);
                    }
                }
                ConsoleTab::Settings => {
                    if let Some(act) = show_settings_view(
                        ui,
                        &self.brand,
                        &mut self.settings_form,
                        &artnet_status,
                        &dmx_buffer,
                        &fixtures,
                        &library,
                        &self.projects_cache,
                        shared.active_project_id.as_deref(),
                        &project_name,
                    ) {
                        self.handle_settings_action(act);
                    }
                }
                ConsoleTab::Midi => {
                    let midi_actions = show_midi_view(
                        ui,
                        &mut self.midi_store,
                        &self.midi_engine,
                        &mut self.midi_ui,
                        &scenes,
                        &self.ma3_tools.data.groups,
                    );
                    for mact in midi_actions {
                        self.handle_midi_view_action(
                            mact,
                            &fixtures,
                            &scenes,
                            &fx_presets,
                            &fx_instances,
                            &ma3_faders,
                            blackout,
                        );
                    }
                }
                ConsoleTab::DmxTest => {
                    if let Some(dact) = show_dmx_test_view(
                        ui,
                        &mut self.dmx_test_ui,
                        &artnet_status,
                        &fixtures,
                        &library,
                    ) {
                        let st = Arc::clone(&self.state);
                        match dact {
                            DmxTestAction::ApplyTestOutput {
                                active,
                                universe,
                                channels,
                            } => {
                                self.rt.spawn(async move {
                                    st.set_dmx_test_state(active, universe, channels).await;
                                });
                            }
                            DmxTestAction::ExitTestMode => {
                                self.rt.spawn(async move {
                                    {
                                        let mut t = st.dmx_test.write().await;
                                        t.active = false;
                                    }
                                    st.rebuild_and_send_dmx(None).await;
                                });
                                self.set_toast("Modo Test DMX desactivado — salida en directo restaurada", MA_CYAN);
                            }
                            DmxTestAction::OpenNetworkSettings => {
                                self.tab = ConsoleTab::Settings;
                            }
                        }
                    }
                }
            });

        // ── Save Scene Modal ──
        if self.save_scene_modal {
            let mut open = self.save_scene_modal;
            let mut close_after_save = false;
            // Keep selected fixture IDs valid if patch changed while modal is open
            self.save_scene_fixture_ids
                .retain(|id| fixtures.iter().any(|f| &f.id == id));
            egui::Window::new("Guardar escena actual")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_min_width(340.0);
                    ui.horizontal(|ui| {
                        ui.label("Nombre:");
                        ui.text_edit_singleline(&mut self.save_scene_name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Subtítulo:");
                        ui.text_edit_singleline(&mut self.save_scene_subtitle);
                    });
                    ui.separator();
                    ui.label("Parámetros incluidos:");
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.save_scene_scope.intensity, "Intensidad");
                        ui.checkbox(&mut self.save_scene_scope.color, "Color");
                        ui.checkbox(&mut self.save_scene_scope.position, "Posición");
                        ui.checkbox(&mut self.save_scene_scope.optics, "Óptica");
                        ui.checkbox(&mut self.save_scene_scope.fx, "FX activos");
                    });
                    ui.separator();
                    render_fixture_target_selector(
                        ui,
                        "save_scene_fixtures",
                        &fixtures,
                        &self.selected_fixture_ids,
                        &mut self.save_scene_fixture_ids,
                    );
                    ui.add_space(6.0);
                    let can_save = !self.save_scene_name.trim().is_empty()
                        && !self.save_scene_fixture_ids.is_empty();
                    if self.save_scene_fixture_ids.is_empty() {
                        ui.label(
                            egui::RichText::new("Selecciona al menos un aparato.")
                                .size(11.0)
                                .color(MA_YELLOW),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_save, egui::Button::new("Guardar escena"))
                            .clicked()
                        {
                            let name = self.save_scene_name.trim().to_string();
                            let all_count = fixtures.len();
                            let chosen_ids = self.save_scene_fixture_ids.clone();
                            let sub = if self.save_scene_subtitle.trim().is_empty() {
                                if chosen_ids.len() < all_count {
                                    format!("{} de {} focos", chosen_ids.len(), all_count)
                                } else {
                                    "Escena personalizada".to_string()
                                }
                            } else {
                                self.save_scene_subtitle.trim().to_string()
                            };
                            let scope = self.save_scene_scope.clone();
                            let all_ids: Vec<String> =
                                fixtures.iter().map(|f| f.id.clone()).collect();
                            let vals: HashMap<String, FixtureValues> = chosen_ids
                                .iter()
                                .filter_map(|id| {
                                    blended_values.get(id).map(|v| (id.clone(), v.clone()))
                                })
                                .collect();
                            let fx_snap = if scope.fx {
                                Some(scope_fx_snapshot(&fx_instances, &chosen_ids, &all_ids))
                            } else {
                                None
                            };
                            let sc = ScenePreset {
                                id: format!("scene-custom-{}", now_ms()),
                                name,
                                subtitle: sub,
                                tone: "amber".to_string(),
                                shortcut: None,
                                fade_ms: Some(fade_ms),
                                is_custom: Some(true),
                                scene_kind: None,
                                scope: Some(scope),
                                fx_snapshot: fx_snap,
                                values: vals,
                            };
                            let st = Arc::clone(&self.state);
                            self.rt.spawn(async move {
                                let mut list =
                                    st.shared.read().await.scenes.clone().unwrap_or_default();
                                list.push(sc);
                                let mut patch = empty_patch();
                                patch.scenes = Some(list);
                                st.apply_state_patch(patch, Some("desktop".to_string()))
                                    .await;
                            });
                            close_after_save = true;
                            self.set_toast(
                                format!("Escena guardada ({} focos)", chosen_ids.len()),
                                MA_GREEN,
                            );
                        }
                        if ui.button("Cancelar").clicked() {
                            close_after_save = true;
                        }
                    });
                });
            if !open || close_after_save {
                self.save_scene_modal = false;
            }
        }

        // ── Edit Scene Modal ──
        if let Some(edit_id) = self.edit_scene_id.clone() {
            let mut open = true;
            let mut close_after_save = false;
            self.edit_scene_fixture_ids
                .retain(|id| fixtures.iter().any(|f| &f.id == id));
            egui::Window::new("Editar escena")
                .id(egui::Id::new("edit_scene_modal"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_min_width(340.0);
                    egui::Grid::new("edit_scene_grid")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Nombre:");
                            ui.text_edit_singleline(&mut self.edit_scene_name);
                            ui.end_row();

                            ui.label("Subtítulo:");
                            ui.text_edit_singleline(&mut self.edit_scene_subtitle);
                            ui.end_row();

                            ui.label("Tono:");
                            egui::ComboBox::from_id_salt("edit_scene_tone_cb")
                                .selected_text(self.edit_scene_tone.as_str())
                                .show_ui(ui, |ui| {
                                    for t in ["amber", "blue", "uv", "mixed", "red", "green", "pink", "neutral"] {
                                        ui.selectable_value(&mut self.edit_scene_tone, t.to_string(), t);
                                    }
                                });
                            ui.end_row();

                            ui.label("Atajo (1-9):");
                            ui.text_edit_singleline(&mut self.edit_scene_shortcut);
                            ui.end_row();

                            ui.label("Fade (s):");
                            let mut fade_s = self.edit_scene_fade_ms as f32 / 1000.0;
                            if ui.add(egui::DragValue::new(&mut fade_s).range(0.0..=30.0).speed(0.1).suffix("s")).changed() {
                                self.edit_scene_fade_ms = (fade_s * 1000.0).round() as u32;
                            }
                            ui.end_row();
                        });
                    ui.separator();
                    ui.label("Parámetros incluidos (Scope):");
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.edit_scene_scope.intensity, "Intensidad");
                        ui.checkbox(&mut self.edit_scene_scope.color, "Color");
                        ui.checkbox(&mut self.edit_scene_scope.position, "Posición");
                        ui.checkbox(&mut self.edit_scene_scope.optics, "Óptica");
                        ui.checkbox(&mut self.edit_scene_scope.fx, "FX activos");
                    });
                    ui.separator();
                    render_fixture_target_selector(
                        ui,
                        "edit_scene_fixtures",
                        &fixtures,
                        &self.selected_fixture_ids,
                        &mut self.edit_scene_fixture_ids,
                    );
                    ui.checkbox(&mut self.edit_scene_overwrite_values, "Sobrescribir valores y FX con la salida actual");
                    ui.add_space(6.0);
                    let can_save = !self.edit_scene_name.trim().is_empty()
                        && !self.edit_scene_fixture_ids.is_empty();
                    if self.edit_scene_fixture_ids.is_empty() {
                        ui.label(
                            egui::RichText::new("Selecciona al menos un aparato.")
                                .size(11.0)
                                .color(MA_YELLOW),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_save, egui::Button::new("Guardar cambios"))
                            .clicked()
                        {
                            let new_name = self.edit_scene_name.trim().to_string();
                            let new_sub = self.edit_scene_subtitle.trim().to_string();
                            let new_tone = self.edit_scene_tone.clone();
                            let new_shortcut = {
                                let t = self.edit_scene_shortcut.trim();
                                if t.is_empty() { None } else { Some(t.to_string()) }
                            };
                            let new_fade = self.edit_scene_fade_ms;
                            let new_scope = self.edit_scene_scope.clone();
                            let overwrite = self.edit_scene_overwrite_values;
                            let chosen_ids = self.edit_scene_fixture_ids.clone();
                            let all_ids: Vec<String> =
                                fixtures.iter().map(|f| f.id.clone()).collect();
                            let vals_snap: HashMap<String, FixtureValues> = chosen_ids
                                .iter()
                                .filter_map(|id| {
                                    blended_values.get(id).map(|v| (id.clone(), v.clone()))
                                })
                                .collect();
                            let fx_snap = if new_scope.fx {
                                Some(scope_fx_snapshot(&fx_instances, &chosen_ids, &all_ids))
                            } else {
                                None
                            };
                            let st = Arc::clone(&self.state);
                            let eid = edit_id.clone();
                            self.rt.spawn(async move {
                                let mut list = st.shared.read().await.scenes.clone().unwrap_or_default();
                                if let Some(sc) = list.iter_mut().find(|s| s.id == eid) {
                                    sc.name = new_name;
                                    sc.subtitle = new_sub;
                                    sc.tone = new_tone;
                                    sc.shortcut = new_shortcut;
                                    sc.fade_ms = Some(new_fade);
                                    sc.scope = Some(new_scope);
                                    if overwrite {
                                        sc.values = vals_snap;
                                        sc.fx_snapshot = fx_snap;
                                    } else {
                                        // Preserve existing values for kept fixtures, drop unchecked, seed newly checked
                                        sc.values.retain(|k, _| chosen_ids.iter().any(|c| c == k));
                                        for id in &chosen_ids {
                                            if !sc.values.contains_key(id) {
                                                if let Some(v) = vals_snap.get(id) {
                                                    sc.values.insert(id.clone(), v.clone());
                                                }
                                            }
                                        }
                                        if let Some(ref existing_fx) = sc.fx_snapshot {
                                            sc.fx_snapshot = Some(scope_fx_snapshot(
                                                existing_fx,
                                                &chosen_ids,
                                                &all_ids,
                                            ));
                                        }
                                    }
                                }
                                let mut patch = empty_patch();
                                patch.scenes = Some(list);
                                st.apply_state_patch(patch, Some("desktop".to_string())).await;
                            });
                            close_after_save = true;
                            self.set_toast("Escena actualizada", MA_GREEN);
                        }
                        if ui.button("Cancelar").clicked() {
                            close_after_save = true;
                        }
                    });
                });
            if !open || close_after_save {
                self.edit_scene_id = None;
            }
        }

        if let Some(ev) = render_group_editor_modal(
            ctx,
            &mut self.ma3_tools,
            &fixtures,
            &self.selected_fixture_ids,
        ) {
            match ev {
                GroupEditorEvent::Saved {
                    name,
                    fixture_ids,
                    is_new,
                } => {
                    if !fixture_ids.is_empty() {
                        self.selected_fixture_id = fixture_ids.first().cloned();
                        self.selection_anchor_id = fixture_ids.first().cloned();
                        self.selected_fixture_ids = fixture_ids;
                    }
                    let msg = if is_new {
                        format!("Grupo creado: {name}")
                    } else {
                        format!("Grupo actualizado: {name}")
                    };
                    self.set_toast(msg, MA_GREEN);
                }
                GroupEditorEvent::Duplicated { name } => {
                    self.set_toast(format!("Grupo duplicado: {name}"), MA_CYAN);
                }
                GroupEditorEvent::Deleted { name, removed_refs } => {
                    let msg = if removed_refs > 0 {
                        format!("Grupo eliminado: {name} ({removed_refs} ref. limpiadas)")
                    } else {
                        format!("Grupo eliminado: {name}")
                    };
                    self.set_toast(msg, MA_MUTED);
                }
            }
        }
    }
}

impl EscenaDmxApp {
    fn handle_scene_action(&mut self, act: SceneViewAction) {
        let st = Arc::clone(&self.state);
        match act {
            SceneViewAction::TriggerScene(id) => self.trigger_scene(&id),
            SceneViewAction::OpenSaveModal => {
                self.save_scene_name.clear();
                self.save_scene_subtitle.clear();
                self.save_scene_scope = ParameterScope::full();
                self.save_scene_fixture_ids = self.rt.block_on(async {
                    st.shared
                        .read()
                        .await
                        .fixtures
                        .as_ref()
                        .map(|v| v.iter().map(|f| f.id.clone()).collect())
                        .unwrap_or_default()
                });
                self.save_scene_modal = true;
            }
            SceneViewAction::OpenEditModal(id) => {
                let (sc_opt, all_ids) = self.rt.block_on(async {
                    let s = st.shared.read().await;
                    let sc = s
                        .scenes
                        .as_ref()
                        .and_then(|v| v.iter().find(|s| s.id == id).cloned());
                    let ids: Vec<String> = s
                        .fixtures
                        .as_ref()
                        .map(|v| v.iter().map(|f| f.id.clone()).collect())
                        .unwrap_or_default();
                    (sc, ids)
                });
                if let Some(sc) = sc_opt {
                    let scope = crate::types::infer_scene_scope(&sc);
                    let existing_ids: Vec<String> = all_ids
                        .iter()
                        .filter(|fid| sc.values.contains_key(*fid))
                        .cloned()
                        .collect();
                    self.edit_scene_fixture_ids = if existing_ids.is_empty() {
                        all_ids
                    } else {
                        existing_ids
                    };
                    self.edit_scene_id = Some(sc.id);
                    self.edit_scene_name = sc.name;
                    self.edit_scene_subtitle = sc.subtitle;
                    self.edit_scene_tone = sc.tone;
                    self.edit_scene_shortcut = sc.shortcut.unwrap_or_default();
                    self.edit_scene_fade_ms = sc.fade_ms.unwrap_or(1500);
                    self.edit_scene_scope = scope;
                    self.edit_scene_overwrite_values = false;
                }
            }
            SceneViewAction::DeleteScene(id) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.scenes.clone().unwrap_or_default();
                    list.retain(|s| s.id != id);
                    st.scene_faders.write().await.remove(&id);
                    let mut patch = empty_patch();
                    patch.scenes = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast("Escena eliminada", MA_MUTED);
            }
            SceneViewAction::SceneFaderLive { scene_id, level, flash } => {
                let now = now_ms();
                self.rt.spawn(async move {
                    let mut sf = st.scene_faders.write().await;
                    if level == 0 && !flash {
                        sf.remove(&scene_id);
                    } else {
                        let prev_ts = sf.get(&scene_id).map(|v| v.2).filter(|&t| t > 0).unwrap_or(now);
                        sf.insert(scene_id, (level, flash, prev_ts));
                    }
                    drop(sf);
                    if !st.has_any_active_playback().await {
                        st.rebuild_and_send_dmx(None).await;
                    }
                });
            }
            SceneViewAction::ClearAllSceneFaders => {
                self.rt.spawn(async move {
                    st.scene_faders.write().await.clear();
                    if !st.has_any_active_playback().await {
                        st.rebuild_and_send_dmx(None).await;
                    }
                });
                self.set_toast("Faders de escena en 0%", MA_MUTED);
            }
        }
    }

    fn handle_fx_action(
        &mut self,
        act: FxAction,
        fx_presets: &[FxPreset],
        fx_instances: &[crate::types::FxInstance],
    ) {
        let st = Arc::clone(&self.state);
        match act {
            FxAction::AddFromPreset(pid) => {
                if let Some(preset) = fx_presets.iter().find(|p| p.id == pid).cloned() {
                    let inst = fx_instance_from_preset(&preset, fx_instances.len() as f64 + 1.0, None);
                    let new_id = inst.id.clone();
                    self.selected_fx_id = Some(new_id);
                    self.rt.spawn(async move {
                        let mut list = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                        list.push(inst);
                        let mut patch = empty_patch();
                        patch.fx_instances = Some(list);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    });
                }
            }
            FxAction::AddFromPresetWithAlgo { preset_id, algo } => {
                if let Some(preset) = fx_presets.iter().find(|p| p.id == preset_id).cloned() {
                    let mut inst = fx_instance_from_preset(&preset, fx_instances.len() as f64 + 1.0, None);
                    inst.algorithm = Some(algo);
                    let new_id = inst.id.clone();
                    self.selected_fx_id = Some(new_id);
                    self.rt.spawn(async move {
                        let mut list = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                        list.push(inst);
                        let mut patch = empty_patch();
                        patch.fx_instances = Some(list);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    });
                }
            }
            FxAction::UpdateInstance(edited) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                    if let Some(item) = list.iter_mut().find(|i| i.id == edited.id) {
                        *item = edited;
                    }
                    let mut patch = empty_patch();
                    patch.fx_instances = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FxAction::DeleteInstance(id) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                    list.retain(|i| i.id != id);
                    let mut patch = empty_patch();
                    patch.fx_instances = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FxAction::StopAll => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.fx_instances = Some(Vec::new());
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FxAction::TapBpm => self.trigger_tap_bpm(),
            FxAction::AudioPulse => {
                self.state.audio_beat_count.fetch_add(1, Ordering::Relaxed);
                self.state.audio_last_beat_at.store(now_ms().max(0) as u64, Ordering::Relaxed);
            }
            FxAction::SetGlobalBpm(bpm) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.global_bpm = Some(bpm);
                    patch.bpm_epoch_ms = Some(now_ms());
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
        }
    }

    fn handle_workspace_action(
        &mut self,
        act: WorkspaceAction,
        fixtures: &[crate::types::FixtureConfig],
        scenes: &[ScenePreset],
        fx_presets: &[FxPreset],
        fx_instances: &[crate::types::FxInstance],
        global_bpm: f64,
    ) {
        let st = Arc::clone(&self.state);
        match act {
            WorkspaceAction::SelectWorkspace(id) => {
                self.active_workspace_id = id.clone();
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.active_workspace_id = Some(id);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::CreateWorkspace(name) => {
                let id = format!("ws-{}", now_ms());
                self.active_workspace_id = id.clone();
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.workspaces.clone().unwrap_or_default();
                    list.push(WorkspaceLayout { id: id.clone(), name, widgets: Vec::new() });
                    let mut patch = empty_patch();
                    patch.workspaces = Some(list);
                    patch.active_workspace_id = Some(id);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.workspace_ui.edit_mode = true;
                self.workspace_ui.picker_open = true;
            }
            WorkspaceAction::DuplicateWorkspace(src_id) => {
                let new_id = format!("ws-{}", now_ms());
                self.active_workspace_id = new_id.clone();
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.workspaces.clone().unwrap_or_default();
                    if let Some(src) = list.iter().find(|w| w.id == src_id).cloned() {
                        let widgets = src
                            .widgets
                            .into_iter()
                            .enumerate()
                            .map(|(i, mut w)| {
                                w.id = format!("w-dup-{}-{i}", now_ms());
                                w
                            })
                            .collect();
                        list.push(WorkspaceLayout {
                            id: new_id.clone(),
                            name: format!("{} (copia)", src.name),
                            widgets,
                        });
                        let mut patch = empty_patch();
                        patch.workspaces = Some(list);
                        patch.active_workspace_id = Some(new_id);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    }
                });
            }
            WorkspaceAction::DeleteWorkspace(id) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.workspaces.clone().unwrap_or_default();
                    if list.len() > 1 {
                        list.retain(|w| w.id != id);
                        let next_id = list.first().map(|w| w.id.clone());
                        let mut patch = empty_patch();
                        patch.workspaces = Some(list);
                        patch.active_workspace_id = next_id;
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    }
                });
            }
            WorkspaceAction::UpdateWidgets { workspace_id, widgets } => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.workspaces.clone().unwrap_or_default();
                    if let Some(w) = list.iter_mut().find(|w| w.id == workspace_id) {
                        w.widgets = widgets;
                    }
                    let mut patch = empty_patch();
                    patch.workspaces = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetMasterDimmer(mv) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.master_dimmer = Some(mv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::ToggleBlackout => {
                self.rt.spawn(async move {
                    let cur = st.shared.read().await.blackout.unwrap_or(false);
                    let mut patch = empty_patch();
                    patch.blackout = Some(!cur);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::FullOnAll => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    for f in fxs {
                        let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                        e.dim = 255;
                        e.r = 255;
                        e.g = 246;
                        e.b = 234;
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    patch.blackout = Some(false);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetFadeMs(ms) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.fade_ms = Some(ms);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetMixMode(m) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.mix_mode = Some(m);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetFixtureDim { fixture_id, dim } => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    lv.entry(fixture_id).or_insert_with(FixtureValues::off).dim = dim;
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::ApplySwatchAll { r, g, b, uv } => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    for f in fxs {
                        let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                        e.r = r;
                        e.g = g;
                        e.b = b;
                        e.uv = uv;
                        if e.dim == 0 {
                            e.dim = 220;
                        }
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::UpdateFixture(edited) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    if let Some(f) = list.iter_mut().find(|fx| fx.id == edited.id) {
                        *f = edited;
                    }
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::DeleteFixture(id) => {
                self.selected_fixture_ids.retain(|fid| fid != &id);
                if self.selected_fixture_id.as_deref() == Some(id.as_str()) {
                    self.selected_fixture_id = self.selected_fixture_ids.first().cloned();
                }
                self.ma3_tools.remove_fixture_from_groups(&id);
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    list.retain(|f| f.id != id);
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::Scene(sa) => self.handle_scene_action(sa),
            WorkspaceAction::Fx(fa) => self.handle_fx_action(fa, fx_presets, fx_instances),
            WorkspaceAction::Stage(sta) => self.handle_stage_action(sta),
            WorkspaceAction::SelectCueList(id) => {
                self.active_cuelist_id = id.clone();
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.active_cue_list_id = Some(id);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::CueTransport { cue_list_id, action, index } => {
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cue_list_id, &action, index).await;
                });
            }
            WorkspaceAction::SelectFixtures(ids) => {
                self.selected_fixture_id = ids.first().cloned();
                self.selection_anchor_id = ids.first().cloned();
                self.selected_fixture_ids = ids;
            }
            WorkspaceAction::PatchFixtureValues { fixture_ids, dim, rgb, shutter, raw_updates } => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for fid in fixture_ids {
                        let e = lv.entry(fid).or_insert_with(FixtureValues::off);
                        if let Some(d) = dim {
                            e.dim = d;
                        }
                        if let Some((r, g, b, uv)) = rgb {
                            e.r = r;
                            e.g = g;
                            e.b = b;
                            e.uv = uv;
                        }
                        if let Some(sh) = shutter {
                            e.shutter = sh;
                        }
                        if !raw_updates.is_empty() {
                            let map = e.raw.get_or_insert_with(HashMap::new);
                            for &(off, val) in &raw_updates {
                                map.insert(off, val);
                            }
                        }
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetFixtureDimMap(entries) => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for (fid, d) in entries {
                        lv.entry(fid).or_insert_with(FixtureValues::off).dim = d;
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::SetFixtureColorMap(entries) => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for (fid, r, g, b, uv) in entries {
                        let e = lv.entry(fid).or_insert_with(FixtureValues::off);
                        e.r = r;
                        e.g = g;
                        e.b = b;
                        e.uv = uv;
                        if e.dim == 0 {
                            e.dim = 220;
                        }
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::ApplyAimBatch { fixture_ids, aim_x, aim_y, fan } => {
                let count = fixture_ids.len().max(1);
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    for (i, fid) in fixture_ids.iter().enumerate() {
                        if let Some(f) = list.iter_mut().find(|fx| &fx.id == fid) {
                            let mut sp = fixture_stage_pos(f);
                            let t = if count > 1 {
                                (i as f32 / (count - 1) as f32) * 2.0 - 1.0
                            } else {
                                0.0
                            };
                            let ax = (aim_x + t * fan * 0.5).clamp(0.05, 0.95);
                            let ay = aim_y.clamp(0.05, 0.98);
                            sp.aim_x = (ax * STAGE_W) as f64;
                            sp.aim_y = (ay * STAGE_H) as f64;
                            f.stage_pos = Some(sp);
                        }
                    }
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            WorkspaceAction::RunMacro(mac_id) => {
                self.execute_ma3_macro(&mac_id);
            }
            WorkspaceAction::ExecuteCli(cmd_str) => {
                self.execute_ma3_cli(&cmd_str, fixtures, scenes, fx_presets, fx_instances);
            }
            WorkspaceAction::SetRackRate { rack, rate } => {
                let prev = match rack.as_str() {
                    "move" => {
                        let p = self.ma3_tools.rate_move_prev.max(0.1);
                        self.ma3_tools.rate_move = rate;
                        if rate > 0.01 {
                            self.ma3_tools.rate_move_prev = rate;
                        }
                        p
                    }
                    "color" => {
                        let p = self.ma3_tools.rate_color_prev.max(0.1);
                        self.ma3_tools.rate_color = rate;
                        if rate > 0.01 {
                            self.ma3_tools.rate_color_prev = rate;
                        }
                        p
                    }
                    "beam" => {
                        let p = self.ma3_tools.rate_beam_prev.max(0.1);
                        self.ma3_tools.rate_beam = rate;
                        if rate > 0.01 {
                            self.ma3_tools.rate_beam_prev = rate;
                        }
                        p
                    }
                    _ => {
                        let p = self.ma3_tools.rate_optics_prev.max(0.1);
                        self.ma3_tools.rate_optics = rate;
                        if rate > 0.01 {
                            self.ma3_tools.rate_optics_prev = rate;
                        }
                        p
                    }
                };
                let scale = rate / prev;
                let rack_owned = rack.clone();
                self.rt.spawn(async move {
                    let mut insts = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                    let mut changed = false;
                    for inst in &mut insts {
                        if infer_wolfmix_rack(inst) == rack_owned.as_str() {
                            if rate <= 0.01 {
                                inst.enabled = false;
                            } else {
                                inst.enabled = true;
                                let next_pct = (inst.speed_pct.unwrap_or(100.0) * scale as f64).clamp(5.0, 250.0);
                                inst.speed_pct = Some(next_pct);
                                inst.speed = (next_pct / 100.0 * 0.6).clamp(0.05, 4.0);
                            }
                            changed = true;
                        }
                    }
                    if changed {
                        let mut patch = empty_patch();
                        patch.fx_instances = Some(insts);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    }
                });
            }
            WorkspaceAction::ToggleFreeze => {
                if self.ma3_tools.freeze_active {
                    self.ma3_tools.freeze_active = false;
                    let bpm = self.ma3_tools.freeze_prev_bpm.clamp(40.0, 240.0);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.global_bpm = Some(bpm);
                        patch.bpm_epoch_ms = Some(now_ms());
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    });
                    self.set_toast("Freeze OFF", MA_GREEN);
                } else {
                    self.ma3_tools.freeze_active = true;
                    self.ma3_tools.freeze_prev_bpm = global_bpm;
                    self.active_fade = None;
                    self.set_toast("FREEZE activo", MA_CYAN);
                }
            }
            WorkspaceAction::TriggerBump { id, label: _, dim, rgb, shutter } => {
                self.active_fade = None;
                let backup = self.rt.block_on(async {
                    st.shared.read().await.live_values.clone().unwrap_or_default()
                });
                if self.ma3_tools.bump_backup_values.is_none() {
                    self.ma3_tools.bump_backup_values = Some(backup);
                }
                self.ma3_tools.active_bump_id = Some(id);
                let target_ids = if self.selected_fixture_ids.is_empty() {
                    fixtures.iter().map(|f| f.id.clone()).collect()
                } else {
                    self.selected_fixture_ids.clone()
                };
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for fid in target_ids {
                        let e = lv.entry(fid).or_insert_with(FixtureValues::off);
                        if let Some(d) = dim {
                            e.dim = d;
                        }
                        if let Some((r, g, b, uv)) = rgb {
                            e.r = r;
                            e.g = g;
                            e.b = b;
                            e.uv = uv;
                        }
                        if let Some(sh) = shutter {
                            e.shutter = sh;
                        }
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    patch.blackout = Some(false);
                    st.apply_state_patch(patch, Some("desktop-bump".to_string())).await;
                });
            }
            WorkspaceAction::ReleaseBump => {
                self.ma3_tools.active_bump_id = None;
                if let Some(prev) = self.ma3_tools.bump_backup_values.take() {
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.live_values = Some(prev);
                        st.apply_state_patch(patch, Some("desktop-bump".to_string())).await;
                    });
                }
            }
            WorkspaceAction::StopAllFx => {
                self.handle_fx_action(FxAction::StopAll, fx_presets, fx_instances);
            }
            WorkspaceAction::CueActiveTransport(tr) => {
                let cl_id = self.active_cuelist_id.clone();
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cl_id, &tr, None).await;
                });
            }
            WorkspaceAction::ToggleMidiLearn => {
                let next = !self.midi_ui.workspace_learn_mode;
                self.midi_ui.workspace_learn_mode = next;
                self.midi_ui.learn_action_target = None;
                self.midi_ui.learn_control_id = None;
                if next {
                    if self.midi_engine.is_input_connected() {
                        self.set_toast(
                            "MIDI Learn activo — haz clic en un control resaltado",
                            MA_CYAN,
                        );
                    } else {
                        self.set_toast(
                            "MIDI Learn activo — conecta un controlador en F7 MIDI",
                            MA_YELLOW,
                        );
                    }
                } else {
                    self.set_toast("MIDI Learn desactivado", MA_MUTED);
                }
            }
            WorkspaceAction::CancelMidiLearn => {
                self.midi_ui.learn_action_target = None;
                self.set_toast("Aprendizaje cancelado", MA_MUTED);
            }
            WorkspaceAction::ArmMidiLearn { action, label } => {
                self.midi_ui.workspace_learn_mode = true;
                self.midi_ui.learn_control_id = None;
                self.midi_ui.learn_action_target = Some((action, label.clone()));
                self.set_toast(
                    format!("Esperando MIDI para «{label}»..."),
                    MA_YELLOW,
                );
            }
            WorkspaceAction::UnbindMidiAction(target_action) => {
                let removed = self.midi_store.unbind_action(&target_action);
                if removed > 0 {
                    self.save_midi_store();
                    self.set_toast(
                        format!("MIDI eliminado ({removed} control/es)"),
                        MA_CYAN,
                    );
                }
                self.midi_ui.learn_action_target = None;
            }
            WorkspaceAction::OpenMidiTab => {
                self.midi_ui.learn_action_target = None;
                self.tab = ConsoleTab::Midi;
            }
        }
    }

    fn execute_ma3_macro(&mut self, macro_id: &str) {
        let Some(mac) = self
            .ma3_tools
            .data
            .macros
            .iter()
            .find(|m| m.id == macro_id)
            .cloned()
        else {
            return;
        };
        let st = Arc::clone(&self.state);
        for step in mac.steps {
            match step {
                MacroStep::Blackout(b) => {
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.blackout = Some(b);
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::FullOn => {
                    self.active_fade = None;
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut lv = s2.shared.read().await.live_values.clone().unwrap_or_default();
                        let fxs = s2.shared.read().await.fixtures.clone().unwrap_or_default();
                        for f in fxs {
                            let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                            e.dim = 255;
                            e.r = 255;
                            e.g = 246;
                            e.b = 234;
                        }
                        let mut patch = empty_patch();
                        patch.live_values = Some(lv);
                        patch.blackout = Some(false);
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::Master(mv) => {
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.master_dimmer = Some(mv);
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::Bpm(bpm) => {
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.global_bpm = Some(bpm.clamp(40.0, 240.0));
                        patch.bpm_epoch_ms = Some(now_ms());
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::FadeMs(ms) => {
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.fade_ms = Some(ms);
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::Swatch { r, g, b, uv } => {
                    self.active_fade = None;
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut lv = s2.shared.read().await.live_values.clone().unwrap_or_default();
                        let fxs = s2.shared.read().await.fixtures.clone().unwrap_or_default();
                        for f in fxs {
                            let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                            e.r = r;
                            e.g = g;
                            e.b = b;
                            e.uv = uv;
                            if e.dim == 0 {
                                e.dim = 220;
                            }
                        }
                        let mut patch = empty_patch();
                        patch.live_values = Some(lv);
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::StopAllFx => {
                    let s2 = Arc::clone(&st);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.fx_instances = Some(Vec::new());
                        s2.apply_state_patch(patch, Some("macro".to_string())).await;
                    });
                }
                MacroStep::CueGo => {
                    let s2 = Arc::clone(&st);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&s2, &cl_id, "go", None).await;
                    });
                }
                MacroStep::CueBack => {
                    let s2 = Arc::clone(&st);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&s2, &cl_id, "back", None).await;
                    });
                }
                MacroStep::CueOffAll => {
                    let s2 = Arc::clone(&st);
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&s2, &cl_id, "off", None).await;
                    });
                }
                MacroStep::TriggerScene(sc_id) => {
                    self.handle_scene_action(SceneViewAction::TriggerScene(sc_id));
                }
            }
        }
        self.set_toast(format!("Macro: {}", mac.name), MA_YELLOW);
    }

    fn execute_ma3_cli(
        &mut self,
        input: &str,
        fixtures: &[crate::types::FixtureConfig],
        scenes: &[ScenePreset],
        fx_presets: &[FxPreset],
        fx_instances: &[crate::types::FxInstance],
    ) {
        self.ma3_tools.log_cmd(format!("> {input}"), true);
        let cmd = match parse_ma3_command(input) {
            Ok(c) => c,
            Err(err) => {
                self.ma3_tools.log_cmd(err, false);
                return;
            }
        };

        let resolve_nums = |nums: Option<Vec<i32>>| -> Vec<String> {
            match nums {
                None => fixtures.iter().map(|f| f.id.clone()).collect(),
                Some(v) => fixtures
                    .iter()
                    .filter(|f| v.contains(&f.number))
                    .map(|f| f.id.clone())
                    .collect(),
            }
        };

        let st = Arc::clone(&self.state);
        match cmd {
            CliCommand::Help => {
                self.ma3_tools.log_cmd(
                    "Ej: 1 THRU 4 AT 80 · 1+3 CYAN · ALL FULL · GO · BACK · OFF FX · BO · BPM 128 · FADE 2 · GROUP 1 · MACRO 1 · SCENE 1 · PAGE 2",
                    true,
                );
            }
            CliCommand::SelectNumbers(nums) => {
                let ids = resolve_nums(Some(nums));
                self.ma3_tools.log_cmd(format!("Seleccionados {} focos", ids.len()), true);
                self.selected_fixture_id = ids.first().cloned();
                self.selected_fixture_ids = ids;
            }
            CliCommand::SelectAll => {
                let ids = resolve_nums(None);
                self.ma3_tools.log_cmd(format!("Todos seleccionados ({})", ids.len()), true);
                self.selected_fixture_id = ids.first().cloned();
                self.selected_fixture_ids = ids;
            }
            CliCommand::SetDimPct { target_nums, pct } => {
                let ids = resolve_nums(target_nums);
                let dim = ((pct as f32 / 100.0) * 255.0).round() as u8;
                self.ma3_tools.log_cmd(format!("{} focos → Dim {pct}%", ids.len()), true);
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for id in ids {
                        lv.entry(id).or_insert_with(FixtureValues::off).dim = dim;
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
            }
            CliCommand::SetColor { target_nums, r, g, b, uv, label } => {
                let ids = resolve_nums(target_nums);
                self.ma3_tools.log_cmd(format!("{} focos → {label}", ids.len()), true);
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    for id in ids {
                        let e = lv.entry(id).or_insert_with(FixtureValues::off);
                        e.r = r;
                        e.g = g;
                        e.b = b;
                        e.uv = uv;
                        if e.dim == 0 {
                            e.dim = 220;
                        }
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
            }
            CliCommand::Blackout(b) => {
                self.ma3_tools.log_cmd(if b { "Blackout ON" } else { "Blackout OFF" }, true);
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.blackout = Some(b);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
            }
            CliCommand::ToggleBlackout => {
                self.ma3_tools.log_cmd("Blackout alternado", true);
                self.rt.spawn(async move {
                    let cur = st.shared.read().await.blackout.unwrap_or(false);
                    let mut patch = empty_patch();
                    patch.blackout = Some(!cur);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
            }
            CliCommand::FullOn => {
                self.ma3_tools.log_cmd("Full On", true);
                self.handle_fader_dock_action(FaderDockAction::FullOnAll);
            }
            CliCommand::ClearSelection => {
                self.selected_fixture_id = None;
                self.selected_fixture_ids.clear();
                self.ma3_tools.log_cmd("Selección limpiada", true);
            }
            CliCommand::CueGo => {
                let cl_id = self.active_cuelist_id.clone();
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cl_id, "go", None).await;
                });
                self.ma3_tools.log_cmd("GO Cue", true);
            }
            CliCommand::CueBack => {
                let cl_id = self.active_cuelist_id.clone();
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cl_id, "back", None).await;
                });
                self.ma3_tools.log_cmd("BACK Cue", true);
            }
            CliCommand::CuePause => {
                let cl_id = self.active_cuelist_id.clone();
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cl_id, "pause", None).await;
                });
                self.ma3_tools.log_cmd("PAUSE Cue", true);
            }
            CliCommand::CueOffAll => {
                let cl_id = self.active_cuelist_id.clone();
                self.rt.spawn(async move {
                    trigger_cue_list_transport(&st, &cl_id, "off", None).await;
                });
                self.ma3_tools.log_cmd("OFF CueList", true);
            }
            CliCommand::StopAllFx => {
                self.handle_fx_action(FxAction::StopAll, fx_presets, fx_instances);
                self.ma3_tools.log_cmd("Capas FX detenidas", true);
            }
            CliCommand::SetMaster(mv) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.master_dimmer = Some(mv);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
                self.ma3_tools.log_cmd(format!("Master → {mv}%"), true);
            }
            CliCommand::SetBpm(bpm) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.global_bpm = Some(bpm);
                    patch.bpm_epoch_ms = Some(now_ms());
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
                self.ma3_tools.log_cmd(format!("BPM → {bpm:.0}"), true);
            }
            CliCommand::SetFadeMs(ms) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.fade_ms = Some(ms);
                    st.apply_state_patch(patch, Some("cli".to_string())).await;
                });
                self.ma3_tools.log_cmd(format!("Fade → {:.1}s", ms as f32 / 1000.0), true);
            }
            CliCommand::SelectGroupIndex(idx) => {
                let mut all_groups: Vec<(String, Vec<String>)> = compute_auto_groups(fixtures)
                    .into_iter()
                    .map(|(_, n, ids)| (n, ids))
                    .collect();
                for g in &self.ma3_tools.data.groups {
                    let valid: Vec<String> = g
                        .fixture_ids
                        .iter()
                        .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                        .cloned()
                        .collect();
                    all_groups.push((g.name.clone(), valid));
                }
                if let Some((name, ids)) = all_groups.get(idx) {
                    self.selected_fixture_id = ids.first().cloned();
                    self.selected_fixture_ids = ids.clone();
                    self.ma3_tools.log_cmd(format!("Grupo G{}: {name} ({} focos)", idx + 1, ids.len()), true);
                } else {
                    self.ma3_tools.log_cmd(format!("Grupo G{} no existe", idx + 1), false);
                }
            }
            CliCommand::RunMacroIndex(idx) => {
                if let Some(m) = self.ma3_tools.data.macros.get(idx).map(|x| x.id.clone()) {
                    self.execute_ma3_macro(&m);
                    self.ma3_tools.log_cmd(format!("Macro M{} ejecutada", idx + 1), true);
                } else {
                    self.ma3_tools.log_cmd(format!("Macro M{} no existe", idx + 1), false);
                }
            }
            CliCommand::TriggerSceneIndex(idx) => {
                if let Some(sc) = scenes.get(idx) {
                    self.handle_scene_action(SceneViewAction::TriggerScene(sc.id.clone()));
                    self.ma3_tools.log_cmd(format!("Escena {}: {}", idx + 1, sc.name), true);
                } else {
                    self.ma3_tools.log_cmd(format!("Escena {} no existe", idx + 1), false);
                }
            }
            CliCommand::SwitchFaderPage(pg) => {
                self.handle_fader_dock_action(FaderDockAction::SwitchPage(pg));
                self.ma3_tools.log_cmd(format!("Página de faders P{}", pg + 1), true);
            }
        }
    }

    fn save_midi_store(&mut self) {
        let path = self.state.state_file_path().with_file_name("midi-mappings.json");
        if let Err(err) = self.midi_store.save_to_path(&path) {
            self.set_toast(err, MA_RED);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_midi_view_action(
        &mut self,
        act: MidiViewAction,
        fixtures: &[FixtureConfig],
        scenes: &[ScenePreset],
        fx_presets: &[FxPreset],
        fx_instances: &[FxInstance],
        ma3_faders: &[Ma3FaderSlot],
        blackout: bool,
    ) {
        match act {
            MidiViewAction::RefreshPorts => {
                self.midi_engine.refresh_ports();
                self.set_toast(
                    format!(
                        "Puertos MIDI actualizados ({} entrada / {} salida)",
                        self.midi_engine.in_ports.len(),
                        self.midi_engine.out_ports.len()
                    ),
                    MA_CYAN,
                );
            }
            MidiViewAction::ConnectInput(port) => match self.midi_engine.connect_input(&port) {
                Ok(()) => self.set_toast(format!("Entrada MIDI conectada: {port}"), MA_GREEN),
                Err(e) => self.set_toast(e, MA_RED),
            },
            MidiViewAction::DisconnectInput => {
                self.midi_engine.disconnect_input();
                self.set_toast("Entrada MIDI desconectada", MA_MUTED);
            }
            MidiViewAction::ConnectOutput(port) => match self.midi_engine.connect_output(&port) {
                Ok(()) => self.set_toast(format!("Salida MIDI conectada: {port}"), MA_GREEN),
                Err(e) => self.set_toast(e, MA_RED),
            },
            MidiViewAction::DisconnectOutput => {
                self.midi_engine.disconnect_output();
                self.set_toast("Salida MIDI desconectada", MA_MUTED);
            }
            MidiViewAction::AutoConnectActiveMachine => {
                self.midi_engine.refresh_ports();
                let hint = self
                    .midi_store
                    .active_machine()
                    .map(|m| m.port_hint.clone())
                    .unwrap_or_default();
                let mut found_any = false;
                if let Some(p) = MidiEngine::find_port_by_hint(&self.midi_engine.in_ports, &hint) {
                    if self.midi_engine.connect_input(&p).is_ok() {
                        self.midi_store.selected_in_port = Some(p);
                        found_any = true;
                    }
                }
                if let Some(p) = MidiEngine::find_port_by_hint(&self.midi_engine.out_ports, &hint) {
                    if self.midi_engine.connect_output(&p).is_ok() {
                        self.midi_store.selected_out_port = Some(p);
                        found_any = true;
                    }
                }
                if found_any {
                    self.save_midi_store();
                    self.set_toast(format!("Auto-conectado a '{hint}'"), MA_GREEN);
                } else {
                    self.set_toast(
                        format!("No se encontró puerto MIDI que coincida con '{hint}'"),
                        MA_YELLOW,
                    );
                }
            }
            MidiViewAction::SendApc40Init(mode_byte) => {
                let tpl = self
                    .midi_store
                    .active_machine()
                    .and_then(|m| m.builtin_template.as_deref());
                if let Some(sysex) = apc40_mode_sysex(tpl, mode_byte) {
                    match self.midi_engine.send_bytes(&sysex) {
                        Ok(()) => {
                            self.set_toast("APC40 inicializado en modo control LED", MA_GREEN)
                        }
                        Err(e) => self.set_toast(e, MA_RED),
                    }
                }
            }
            MidiViewAction::SaveStore => {
                self.save_midi_store();
            }
            MidiViewAction::SimulateControl {
                action,
                value,
                is_note_off,
                invert,
            } => {
                let v = if invert { 127u8.saturating_sub(value) } else { value };
                self.execute_midi_action(
                    &action,
                    v,
                    is_note_off,
                    MidiButtonMode::Trigger,
                    fixtures,
                    scenes,
                    fx_presets,
                    fx_instances,
                    ma3_faders,
                    blackout,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn process_incoming_midi(
        &mut self,
        fixtures: &[FixtureConfig],
        scenes: &[ScenePreset],
        fx_presets: &[FxPreset],
        fx_instances: &[FxInstance],
        ma3_faders: &[Ma3FaderSlot],
        mut blackout: bool,
    ) {
        let events = self.midi_engine.drain_events();
        if events.is_empty() {
            return;
        }
        let now = now_ms();
        let mut store_changed = false;

        for ev in events {
            self.midi_ui.last_event = Some((ev, now));

            // 1. MIDI Learn captures the very next hardware press/move
            if let Some(learn_id) = self.midi_ui.learn_control_id.clone() {
                if ev.is_note_off {
                    continue;
                }
                if let Some(m) = self.midi_store.active_machine_mut() {
                    if let Some(ctrl) = m.controls.iter_mut().find(|c| c.id == learn_id) {
                        ctrl.channel = ev.channel;
                        ctrl.msg_kind = ev.msg_kind;
                        ctrl.number = ev.number;
                        self.midi_ui.live_values.insert(ctrl.id.clone(), ev.value);
                        self.midi_ui.last_hit_ms.insert(ctrl.id.clone(), now);
                        let lbl = ctrl.label.clone();
                        self.set_toast(
                            format!("MIDI Learn OK: {lbl} → {}", ev.format_short()),
                            MA_GREEN,
                        );
                        store_changed = true;
                    }
                }
                self.midi_ui.learn_control_id = None;
                continue;
            }

            // 1b. Workspace MIDI Learn binds the next incoming message to the clicked Workspace/Fader control
            if let Some((target_action, target_label)) = self.midi_ui.learn_action_target.clone() {
                if ev.is_note_off {
                    continue;
                }
                if let Some((ctrl_id, created_new)) =
                    self.midi_store
                        .bind_incoming_to_action(&ev, target_action, &target_label)
                {
                    self.midi_ui.live_values.insert(ctrl_id.clone(), ev.value);
                    self.midi_ui.last_hit_ms.insert(ctrl_id.clone(), now);
                    self.midi_ui.selected_control_id = Some(ctrl_id);
                    let suffix = if created_new { " (nuevo)" } else { "" };
                    self.set_toast(
                        format!("MIDI Learn OK: {target_label} ↔ {}{suffix}", ev.format_short()),
                        MA_GREEN,
                    );
                    store_changed = true;
                } else {
                    self.set_toast("Crea o selecciona una máquina en F7 MIDI", MA_YELLOW);
                }
                self.midi_ui.learn_action_target = None;
                continue;
            }

            if !self.midi_store.enabled {
                continue;
            }

            // 2. Match incoming event against active machine profile
            let matched_controls = self
                .midi_store
                .active_machine()
                .map(|m| {
                    find_matching_control_indices(m, &ev)
                        .into_iter()
                        .map(|i| m.controls[i].clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            for ctrl in matched_controls {
                let effective_val = if ctrl.invert {
                    127u8.saturating_sub(ev.value)
                } else {
                    ev.value
                };
                self.midi_ui.live_values.insert(ctrl.id.clone(), effective_val);
                self.midi_ui.last_hit_ms.insert(ctrl.id.clone(), now);

                // Two-way workflow: moving/pressing a physical control selects it in the MIDI preview
                if self.tab == ConsoleTab::Midi && self.midi_ui.auto_select_from_hardware {
                    self.midi_ui.selected_control_id = Some(ctrl.id.clone());
                }

                if matches!(ctrl.action, MidiAction::BlackoutToggle) && !ev.is_note_off {
                    blackout = !blackout;
                    let bo_now = blackout;
                    let st = Arc::clone(&self.state);
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.blackout = Some(bo_now);
                        st.apply_state_patch(patch, Some("midi".to_string())).await;
                    });
                    if self.midi_store.send_led_feedback {
                        let led_val = if bo_now { 3 } else { 1 };
                        self.midi_engine
                            .send_feedback(ctrl.channel, ctrl.msg_kind, ctrl.number, led_val);
                    }
                    continue;
                }

                self.execute_midi_action(
                    &ctrl.action,
                    effective_val,
                    ev.is_note_off,
                    ctrl.button_mode,
                    fixtures,
                    scenes,
                    fx_presets,
                    fx_instances,
                    ma3_faders,
                    blackout,
                );

                if self.midi_store.send_led_feedback && !ctrl.shape.is_continuous() {
                    let led_val = if ev.is_note_off { 0 } else { 1 };
                    self.midi_engine
                        .send_feedback(ctrl.channel, ctrl.msg_kind, ctrl.number, led_val);
                }
            }
        }

        if store_changed {
            self.save_midi_store();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_midi_action(
        &mut self,
        action: &MidiAction,
        value: u8,
        is_note_off: bool,
        button_mode: MidiButtonMode,
        fixtures: &[FixtureConfig],
        scenes: &[ScenePreset],
        fx_presets: &[FxPreset],
        fx_instances: &[FxInstance],
        ma3_faders: &[Ma3FaderSlot],
        blackout: bool,
    ) {
        let st = Arc::clone(&self.state);
        let norm = (value as f32 / 127.0).clamp(0.0, 1.0);
        let is_trigger = !is_note_off;

        match action {
            MidiAction::None => {}
            MidiAction::MasterDimmer => {
                let pct = (norm * 100.0).round().clamp(0.0, 100.0) as u8;
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.master_dimmer = Some(pct);
                    st.apply_state_patch(patch, Some("midi".to_string())).await;
                });
            }
            MidiAction::BlackoutToggle => {
                if is_trigger {
                    let next = !blackout;
                    self.rt.spawn(async move {
                        let mut patch = empty_patch();
                        patch.blackout = Some(next);
                        st.apply_state_patch(patch, Some("midi".to_string())).await;
                    });
                }
            }
            MidiAction::FullOn => {
                if is_trigger {
                    self.active_fade = None;
                    self.rt.spawn(async move {
                        let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                        let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                        for f in fxs {
                            lv.entry(f.id).or_insert_with(FixtureValues::off).dim = 255;
                        }
                        let mut patch = empty_patch();
                        patch.blackout = Some(false);
                        patch.master_dimmer = Some(100);
                        patch.live_values = Some(lv);
                        st.apply_state_patch(patch, Some("midi".to_string())).await;
                    });
                }
            }
            MidiAction::Bpm => {
                let bpm = (40.0 + norm as f64 * 200.0).round().clamp(40.0, 240.0);
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.global_bpm = Some(bpm);
                    patch.bpm_epoch_ms = Some(now_ms());
                    st.apply_state_patch(patch, Some("midi".to_string())).await;
                });
            }
            MidiAction::TapTempo => {
                if is_trigger {
                    self.trigger_tap_bpm();
                }
            }
            MidiAction::FadeTime => {
                let ms = (norm * 10_000.0).round() as u32;
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.fade_ms = Some(ms);
                    st.apply_state_patch(patch, Some("midi".to_string())).await;
                });
            }
            MidiAction::CueGo => {
                if is_trigger {
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "go", None).await;
                    });
                }
            }
            MidiAction::CueBack => {
                if is_trigger {
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "back", None).await;
                    });
                }
            }
            MidiAction::CuePause => {
                if is_trigger {
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "pause", None).await;
                    });
                }
            }
            MidiAction::CueOff => {
                if is_trigger {
                    let cl_id = self.active_cuelist_id.clone();
                    self.rt.spawn(async move {
                        trigger_cue_list_transport(&st, &cl_id, "off", None).await;
                    });
                }
            }
            MidiAction::StopAllFx => {
                if is_trigger {
                    self.handle_fx_action(FxAction::StopAll, fx_presets, fx_instances);
                }
            }
            MidiAction::SceneIndex { index } => {
                if is_trigger {
                    if let Some(sc) = scenes.get(*index) {
                        self.handle_scene_action(SceneViewAction::TriggerScene(sc.id.clone()));
                    }
                }
            }
            MidiAction::SceneId { scene_id } => {
                if is_trigger && !scene_id.is_empty() {
                    self.handle_scene_action(SceneViewAction::TriggerScene(scene_id.clone()));
                }
            }
            MidiAction::GroupSelectIndex { index } => {
                if is_trigger {
                    let mut all: Vec<Vec<String>> = compute_auto_groups(fixtures)
                        .into_iter()
                        .map(|(_, _, ids)| ids)
                        .collect();
                    for g in &self.ma3_tools.data.groups {
                        let valid = g
                            .fixture_ids
                            .iter()
                            .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                            .cloned()
                            .collect();
                        all.push(valid);
                    }
                    if let Some(ids) = all.get(*index) {
                        if !ids.is_empty() {
                            self.selected_fixture_id = ids.first().cloned();
                            self.selection_anchor_id = ids.first().cloned();
                            self.selected_fixture_ids = ids.clone();
                        }
                    }
                }
            }
            MidiAction::GroupDimmerIndex { index } => {
                let mut all: Vec<(Vec<String>, u8)> = compute_auto_groups(fixtures)
                    .into_iter()
                    .map(|(_, _, ids)| (ids, 100u8))
                    .collect();
                for g in &self.ma3_tools.data.groups {
                    let valid = g
                        .fixture_ids
                        .iter()
                        .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                        .cloned()
                        .collect();
                    all.push((valid, g.master_pct.min(100)));
                }
                if let Some((ids, master_pct)) = all.get(*index) {
                    if !ids.is_empty() {
                        let dim = (norm * (*master_pct as f32 / 100.0) * 255.0)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        let ids_owned = ids.clone();
                        self.rt.spawn(async move {
                            let mut lv =
                                st.shared.read().await.live_values.clone().unwrap_or_default();
                            for fid in ids_owned {
                                lv.entry(fid).or_insert_with(FixtureValues::off).dim = dim;
                            }
                            let mut patch = empty_patch();
                            patch.live_values = Some(lv);
                            st.apply_state_patch(patch, Some("midi".to_string())).await;
                        });
                    }
                }
            }
            MidiAction::GroupIdSelect { group_id } => {
                if is_trigger {
                    if let Some(g) = self.ma3_tools.data.groups.iter().find(|g| g.id == *group_id) {
                        let valid: Vec<String> = g
                            .fixture_ids
                            .iter()
                            .filter(|fid| fixtures.iter().any(|f| &f.id == *fid))
                            .cloned()
                            .collect();
                        if !valid.is_empty() {
                            self.selected_fixture_id = valid.first().cloned();
                            self.selection_anchor_id = valid.first().cloned();
                            self.selected_fixture_ids = valid;
                        }
                    }
                }
            }
            MidiAction::FaderLevel { slot } => {
                if let Some(fd) = ma3_faders.get(*slot) {
                    let level = (norm * 100.0).round().clamp(0.0, 100.0) as u8;
                    self.handle_fader_dock_action(FaderDockAction::FaderLive {
                        fader_id: fd.id.clone(),
                        level,
                        flash: fd.flash,
                    });
                }
            }
            MidiAction::FaderFlash { slot } => {
                if let Some(fd) = ma3_faders.get(*slot) {
                    let flash = match button_mode {
                        MidiButtonMode::Momentary => !is_note_off,
                        MidiButtonMode::Toggle => {
                            if is_note_off {
                                return;
                            }
                            !fd.flash
                        }
                        MidiButtonMode::Trigger => !is_note_off,
                    };
                    self.handle_fader_dock_action(FaderDockAction::FaderLive {
                        fader_id: fd.id.clone(),
                        level: fd.level,
                        flash,
                    });
                }
            }
            MidiAction::FaderPage { page } => {
                if is_trigger {
                    self.handle_fader_dock_action(FaderDockAction::SwitchPage(
                        (*page).min(FADER_PAGE_COUNT.saturating_sub(1)),
                    ));
                }
            }
            MidiAction::MacroIndex { index } => {
                if is_trigger {
                    if let Some(mid) = self.ma3_tools.data.macros.get(*index).map(|m| m.id.clone())
                    {
                        self.execute_ma3_macro(&mid);
                    }
                }
            }
            MidiAction::ColorSwatch { index } => {
                if is_trigger {
                    let swatches: [(u8, u8, u8, u8); 8] = [
                        (255, 246, 234, 0),
                        (255, 196, 120, 0),
                        (255, 152, 36, 0),
                        (105, 185, 255, 20),
                        (28, 112, 255, 55),
                        (98, 56, 220, 180),
                        (255, 48, 196, 25),
                        (255, 38, 52, 0),
                    ];
                    let (r, g, b, uv) = swatches[(*index).min(7)];
                    self.active_fade = None;
                    self.rt.spawn(async move {
                        let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                        let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                        for f in fxs {
                            let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                            e.r = r;
                            e.g = g;
                            e.b = b;
                            e.uv = uv;
                            if e.dim == 0 {
                                e.dim = 220;
                            }
                        }
                        let mut patch = empty_patch();
                        patch.live_values = Some(lv);
                        st.apply_state_patch(patch, Some("midi".to_string())).await;
                    });
                }
            }
            MidiAction::FxLevel { rack } => {
                let lvl = (norm * 100.0).round().clamp(0.0, 100.0) as f64;
                let rack_owned = rack.clone();
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fx_instances.clone().unwrap_or_default();
                    let mut changed = false;
                    for inst in &mut list {
                        if infer_wolfmix_rack(inst) == rack_owned {
                            inst.level = Some(lvl);
                            inst.enabled = lvl > 0.0;
                            changed = true;
                        }
                    }
                    if changed {
                        let mut patch = empty_patch();
                        patch.fx_instances = Some(list);
                        st.apply_state_patch(patch, Some("midi".to_string())).await;
                    }
                });
            }
            MidiAction::SwitchTab { tab } => {
                if is_trigger {
                    self.tab = match *tab {
                        0 => ConsoleTab::Scenes,
                        1 => ConsoleTab::Manual,
                        2 => ConsoleTab::Fx,
                        3 => ConsoleTab::Cues,
                        4 => ConsoleTab::Workspace,
                        5 => ConsoleTab::Settings,
                        _ => ConsoleTab::Midi,
                    };
                }
            }
        }
    }

    fn handle_fader_dock_action(&mut self, act: FaderDockAction) {
        let st = Arc::clone(&self.state);
        match act {
            FaderDockAction::FaderLive { fader_id, level, flash } => {
                let now = now_ms();
                self.rt.spawn(async move {
                    let snap = {
                        let mut s = st.shared.write().await;
                        if let Some(ref mut faders) = s.ma3_faders {
                            if let Some(fd) = faders.iter_mut().find(|f| f.id == fader_id) {
                                let prev_active = fd.active;
                                fd.level = level;
                                fd.flash = flash;
                                let now_active = level > 0 || flash;
                                fd.active = now_active;
                                if !prev_active && now_active {
                                    fd.activated_at = now;
                                } else if !now_active {
                                    fd.activated_at = 0;
                                }
                            }
                        }
                        s.revision += 1;
                        s.clone()
                    };
                    st.schedule_persist();
                    st.broadcast_json(&serde_json::json!({"type": "state:patch", "state": snap}));
                });
            }
            FaderDockAction::AddSlot => {
                let now = now_ms();
                self.rt.spawn(async move {
                    let mut faders = st.shared.read().await.ma3_faders.clone().unwrap_or_default();
                    if faders.len() < 16 {
                        let idx = faders.len() as i32;
                        faders.push(crate::types::Ma3FaderSlot {
                            id: format!("fader-{now}"),
                            label: format!("Fader {}", idx + 1),
                            slot_index: idx,
                            target_type: "none".to_string(),
                            target_id: None,
                            cue_id: None,
                            level: 0,
                            flash: false,
                            mix_mode: "inherit".to_string(),
                            active: false,
                            activated_at: 0,
                        });
                        let mut patch = empty_patch();
                        patch.ma3_faders = Some(faders);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    }
                });
            }
            FaderDockAction::RemoveSlot(fader_id) => {
                self.rt.spawn(async move {
                    let mut faders = st.shared.read().await.ma3_faders.clone().unwrap_or_default();
                    if faders.len() > 1 {
                        faders.retain(|f| f.id != fader_id);
                        for (i, fd) in faders.iter_mut().enumerate() {
                            fd.slot_index = i as i32;
                        }
                        let mut patch = empty_patch();
                        patch.ma3_faders = Some(faders);
                        st.apply_state_patch(patch, Some("desktop".to_string())).await;
                    }
                });
            }
            FaderDockAction::UpdateSlotConfig {
                fader_id,
                label,
                target_type,
                target_id,
                mix_mode,
            } => {
                self.rt.spawn(async move {
                    let mut faders = st.shared.read().await.ma3_faders.clone().unwrap_or_default();
                    if let Some(fd) = faders.iter_mut().find(|f| f.id == fader_id) {
                        fd.label = label;
                        fd.target_type = target_type;
                        fd.target_id = target_id;
                        fd.mix_mode = mix_mode;
                    }
                    let mut patch = empty_patch();
                    patch.ma3_faders = Some(faders);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FaderDockAction::SetGlobalBpm(bpm) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.global_bpm = Some(bpm.clamp(40.0, 240.0));
                    patch.bpm_epoch_ms = Some(now_ms());
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FaderDockAction::TapBpm => self.trigger_tap_bpm(),
            FaderDockAction::SetMasterDimmer(mv) => {
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.master_dimmer = Some(mv);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FaderDockAction::FullOnAll => {
                self.active_fade = None;
                self.rt.spawn(async move {
                    let mut lv = st.shared.read().await.live_values.clone().unwrap_or_default();
                    let fxs = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    for f in fxs {
                        let e = lv.entry(f.id).or_insert_with(FixtureValues::off);
                        e.dim = 255;
                        e.r = 255;
                        e.g = 246;
                        e.b = 234;
                    }
                    let mut patch = empty_patch();
                    patch.live_values = Some(lv);
                    patch.blackout = Some(false);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FaderDockAction::ToggleBlackout => {
                self.rt.spawn(async move {
                    let cur = st.shared.read().await.blackout.unwrap_or(false);
                    let mut patch = empty_patch();
                    patch.blackout = Some(!cur);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            FaderDockAction::SwitchPage(next_pg) => {
                let target_pg = next_pg.min(FADER_PAGE_COUNT - 1);
                let old_pg = self.ma3_tools.data.active_fader_page.min(FADER_PAGE_COUNT - 1);
                if target_pg == old_pg {
                    return;
                }
                while self.ma3_tools.data.fader_pages.len() < FADER_PAGE_COUNT {
                    self.ma3_tools.data.fader_pages.push(Vec::new());
                }
                let cur_faders = self.rt.block_on(async {
                    st.shared.read().await.ma3_faders.clone().unwrap_or_default()
                });
                self.ma3_tools.data.fader_pages[old_pg] = cur_faders;
                let mut next_faders = self.ma3_tools.data.fader_pages[target_pg].clone();
                if next_faders.is_empty() {
                    let now = now_ms();
                    for i in 0..6i32 {
                        next_faders.push(crate::types::Ma3FaderSlot {
                            id: format!("p{}-fader-{i}-{now}", target_pg + 1),
                            label: format!("P{} F{}", target_pg + 1, i + 1),
                            slot_index: i,
                            target_type: "none".to_string(),
                            target_id: None,
                            cue_id: None,
                            level: 0,
                            flash: false,
                            mix_mode: "inherit".to_string(),
                            active: false,
                            activated_at: 0,
                        });
                    }
                }
                self.ma3_tools.data.active_fader_page = target_pg;
                self.ma3_tools.dirty = true;
                self.rt.spawn(async move {
                    let mut patch = empty_patch();
                    patch.ma3_faders = Some(next_faders);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast(format!("Página Faders P{}", target_pg + 1), MA_CYAN);
            }
            FaderDockAction::ArmMidiLearn { action, label } => {
                self.midi_ui.workspace_learn_mode = true;
                self.midi_ui.learn_control_id = None;
                self.midi_ui.learn_action_target = Some((action, label.clone()));
                self.set_toast(
                    format!("Esperando MIDI para «{label}»..."),
                    MA_YELLOW,
                );
            }
        }
    }

    fn handle_stage_action(&mut self, act: StagePlotAction) {
        match act {
            StagePlotAction::SelectFixture(id) => {
                self.selected_fixture_id = Some(id.clone());
                self.selected_fixture_ids = vec![id.clone()];
                self.selection_anchor_id = Some(id);
            }
            StagePlotAction::MoveFixture { id, pos } => {
                let st = Arc::clone(&self.state);
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    if let Some(f) = list.iter_mut().find(|fx| fx.id == id) {
                        f.stage_pos = Some(pos);
                    }
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
        }
    }

    fn handle_settings_action(&mut self, act: SettingsAction) {
        let st = Arc::clone(&self.state);
        match act {
            SettingsAction::SaveArtNet(cfg) => {
                let avail = get_available_interfaces();
                if cfg.interface_ip != "0.0.0.0" && !avail.iter().any(|i| i.address == cfg.interface_ip) {
                    self.set_toast("Interfaz de red no disponible", MA_RED);
                    return;
                }
                if !is_valid_ipv4(&cfg.target_ip) || !is_valid_port(cfg.port) || !is_valid_universe(cfg.universe) {
                    self.set_toast("Configuración Art-Net inválida", MA_RED);
                    return;
                }
                let ok = self.rt.block_on(async {
                    let changed = {
                        let mut art = st.artnet.write().await;
                        let c = art.config.interface_ip != cfg.interface_ip || !art.socket_ready;
                        art.config = cfg.clone();
                        c
                    };
                    if changed {
                        if let Err(err) = st.bind_udp_socket(&cfg.interface_ip).await {
                            return Err(err);
                        }
                    }
                    if cfg.enabled {
                        let _ = st.send_artdmx_frame().await;
                    }
                    st.schedule_persist();
                    let status = st.public_artnet_status().await;
                    st.broadcast_json(&serde_json::json!({"type": "artnet:status", "status": status}));
                    Ok(())
                });
                match ok {
                    Ok(()) => self.set_toast("Art-Net actualizado", MA_GREEN),
                    Err(e) => self.set_toast(format!("Error Art-Net: {e}"), MA_RED),
                }
            }
            SettingsAction::TestArtNet => {
                self.rt.spawn(async move {
                    let _ = st.send_artdmx_frame().await;
                });
                self.set_toast("Trama Art-Net enviada", MA_CYAN);
            }
            SettingsAction::UpdateFixture(edited) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    if let Some(f) = list.iter_mut().find(|fx| fx.id == edited.id) {
                        *f = edited;
                    }
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
            }
            SettingsAction::AddFixture(fixture) => {
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    list.push(fixture);
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast("Fixture añadido al patch", MA_GREEN);
            }
            SettingsAction::DeleteFixture(id) => {
                self.selected_fixture_ids.retain(|fid| fid != &id);
                if self.selected_fixture_id.as_deref() == Some(id.as_str()) {
                    self.selected_fixture_id = self.selected_fixture_ids.first().cloned();
                }
                self.ma3_tools.remove_fixture_from_groups(&id);
                self.rt.spawn(async move {
                    let mut list = st.shared.read().await.fixtures.clone().unwrap_or_default();
                    list.retain(|f| f.id != id);
                    let mut patch = empty_patch();
                    patch.fixtures = Some(list);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast("Fixture eliminado del patch", MA_MUTED);
            }
            SettingsAction::SaveGdtfProfile(def) => {
                let name = def.name.clone();
                self.rt.spawn(async move {
                    let mut lib = st.shared.read().await.fixture_library.clone().unwrap_or_default();
                    if let Some(existing) = lib.iter_mut().find(|d| d.id == def.id) {
                        *existing = def;
                    } else {
                        lib.push(def);
                    }
                    let mut patch = empty_patch();
                    patch.fixture_library = Some(lib);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast(format!("Perfil GDTF guardado: {name}"), MA_GREEN);
            }
            SettingsAction::DeleteGdtfProfile(id) => {
                self.rt.spawn(async move {
                    let mut lib = st.shared.read().await.fixture_library.clone().unwrap_or_default();
                    lib.retain(|d| d.id != id);
                    let mut patch = empty_patch();
                    patch.fixture_library = Some(lib);
                    st.apply_state_patch(patch, Some("desktop".to_string())).await;
                });
                self.set_toast("Perfil GDTF eliminado", MA_MUTED);
            }
            SettingsAction::GdtfShareLogin { user, password } => {
                self.settings_form.share_busy = true;
                self.settings_form.share_status_msg = Some(("Conectando con gdtf-share.com...".to_string(), false));
                let tx = self.gdtf_tx.clone();
                self.rt.spawn(async move {
                    match crate::gdtf::login_gdtf_share(&st, &user, &password).await {
                        Ok(()) => {
                            let _ = tx.send(GdtfUiEvent::LoginResult(Ok(user)));
                        }
                        Err(e) => {
                            let _ = tx.send(GdtfUiEvent::LoginResult(Err(e)));
                        }
                    }
                });
            }
            SettingsAction::GdtfShareLogout => {
                self.settings_form.share_logged_in = false;
                self.settings_form.share_username = None;
                self.settings_form.share_results.clear();
                self.settings_form.share_status_msg = Some(("Sesión de GDTF Share cerrada.".to_string(), false));
                self.rt.spawn(async move {
                    let mut gs = st.gdtf_session.write().await;
                    gs.cookie = None;
                    gs.username = None;
                    gs.cached_list.clear();
                    gs.cached_at = 0;
                });
                self.set_toast("Sesión cerrada en GDTF Share", MA_MUTED);
            }
            SettingsAction::GdtfShareRefreshList => {
                self.settings_form.share_busy = true;
                self.settings_form.share_status_msg = Some(("Actualizando catálogo de gdtf-share.com...".to_string(), false));
                let tx = self.gdtf_tx.clone();
                self.rt.spawn(async move {
                    {
                        let mut gs = st.gdtf_session.write().await;
                        gs.cached_at = 0;
                    }
                    let res = crate::gdtf::fetch_gdtf_share_list(&st).await;
                    let _ = tx.send(GdtfUiEvent::ListResult(res));
                });
            }
            SettingsAction::GdtfShareImport { rid } => {
                self.settings_form.share_busy = true;
                self.settings_form.share_status_msg = Some((format!("Descargando e importando GDTF rid={rid}..."), false));
                let tx = self.gdtf_tx.clone();
                self.rt.spawn(async move {
                    match crate::gdtf::download_and_parse_gdtf(&st, rid).await {
                        Ok(def) => {
                            let mut lib = st.shared.read().await.fixture_library.clone().unwrap_or_default();
                            lib.push(def.clone());
                            let mut patch = empty_patch();
                            patch.fixture_library = Some(lib);
                            st.apply_state_patch(patch, Some("desktop".to_string())).await;
                            let _ = tx.send(GdtfUiEvent::ImportResult(Ok(def)));
                        }
                        Err(e) => {
                            let _ = tx.send(GdtfUiEvent::ImportResult(Err(e)));
                        }
                    }
                });
            }
            SettingsAction::SaveProject => self.save_current_project(),
            SettingsAction::SaveProjectAs { name } => {
                let ok = self.rt.block_on(async {
                    st.ensure_projects_dir();
                    let id = slugify_project_id(&name);
                    let file = st.build_project_from_current(id.clone(), name, String::new(), None).await;
                    let Some(path) = st.resolve_project_path(&id) else {
                        return false;
                    };
                    let Ok(json) = serde_json::to_string_pretty(&file) else {
                        return false;
                    };
                    if write_text_atomic(&path, &json).is_err() {
                        return false;
                    }
                    let mut s = st.shared.write().await;
                    s.active_project_id = Some(id);
                    s.active_project_name = Some(file.name);
                    s.project_dirty = Some(false);
                    s.revision += 1;
                    st.schedule_persist();
                    true
                });
                self.refresh_projects();
                self.set_toast(if ok { "Copia guardada" } else { "Error guardando copia" }, if ok { MA_GREEN } else { MA_RED });
            }
            SettingsAction::NewProject { name } => {
                self.rt.block_on(async {
                    st.ensure_projects_dir();
                    let cfg = st.artnet.read().await.config.clone();
                    let file = build_template_project(&name, "", "4par", cfg.universe, cfg);
                    if let (Some(path), Ok(json)) = (st.resolve_project_path(&file.id), serde_json::to_string_pretty(&file)) {
                        let _ = write_text_atomic(&path, &json);
                        st.apply_loaded_project(&file).await;
                    }
                });
                self.refresh_projects();
                self.set_toast("Nuevo proyecto creado", MA_GREEN);
            }
            SettingsAction::OpenProject(id) => {
                if let Some(file) = self.state.read_project_by_id(&id) {
                    self.rt.block_on(self.state.apply_loaded_project(&file));
                    self.settings_form.initialized = false;
                    self.refresh_projects();
                    self.set_toast(format!("Abierto: {}", file.name), MA_GREEN);
                }
            }
            SettingsAction::DeleteProject(id) => {
                if let Some(path) = self.state.resolve_project_path(&id) {
                    let _ = fs::remove_file(path);
                    self.refresh_projects();
                    self.set_toast("Proyecto eliminado", MA_MUTED);
                }
            }
        }
    }
}

fn empty_patch() -> SharedConsoleState {
    SharedConsoleState {
        fixtures: None,
        fixture_library: None,
        scenes: None,
        fx_presets: None,
        active_fx: None,
        fx_instances: None,
        cue_lists: None,
        active_cue_list_id: None,
        ma3_faders: None,
        mix_mode: None,
        global_bpm: None,
        bpm_epoch_ms: None,
        color_fx_palette: None,
        workspaces: None,
        active_workspace_id: None,
        active_project_id: None,
        active_project_name: None,
        active_project_description: None,
        project_dirty: None,
        fade_ms: None,
        master_dimmer: None,
        blackout: None,
        active_scene_id: None,
        live_values: None,
        stage_placement: None,
        stage_minimized: None,
        revision: 0,
        updated_by: None,
    }
}

fn render_fixture_target_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    fixtures: &[crate::types::FixtureConfig],
    current_selection: &[String],
    target_ids: &mut Vec<String>,
) {
    ui.horizontal(|ui| {
        ui.label(format!(
            "Aparatos afectados ({}/{}):",
            target_ids.len(),
            fixtures.len()
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !current_selection.is_empty() && ui.small_button("Selección actual").clicked() {
                *target_ids = fixtures
                    .iter()
                    .filter(|f| current_selection.iter().any(|id| id == &f.id))
                    .map(|f| f.id.clone())
                    .collect();
            }
            if ui.small_button("Ninguno").clicked() {
                target_ids.clear();
            }
            if ui.small_button("Todos").clicked() {
                *target_ids = fixtures.iter().map(|f| f.id.clone()).collect();
            }
        });
    });
    ui.add_space(3.0);
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(140.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for f in fixtures {
                    let is_on = target_ids.iter().any(|id| id == &f.id);
                    let mut checked = is_on;
                    let label = format!("{} (D{})", f.name, f.start_address);
                    if ui.checkbox(&mut checked, label).changed() {
                        if checked {
                            if !is_on {
                                target_ids.push(f.id.clone());
                            }
                        } else {
                            target_ids.retain(|id| id != &f.id);
                        }
                    }
                }
            });
        });
}

fn scope_fx_snapshot(
    fx_instances: &[crate::types::FxInstance],
    chosen_ids: &[String],
    all_fixture_ids: &[String],
) -> Vec<crate::types::FxInstance> {
    let all_selected = !all_fixture_ids.is_empty()
        && all_fixture_ids
            .iter()
            .all(|fid| chosen_ids.iter().any(|c| c == fid));
    if all_selected {
        return fx_instances.to_vec();
    }
    fx_instances
        .iter()
        .filter_map(|inst| {
            let mut cloned = inst.clone();
            if inst.target_ids.is_empty() {
                cloned.target_ids = chosen_ids.to_vec();
                Some(cloned)
            } else {
                let intersected: Vec<String> = inst
                    .target_ids
                    .iter()
                    .filter(|tid| chosen_ids.iter().any(|c| c == *tid))
                    .cloned()
                    .collect();
                if intersected.is_empty() {
                    None
                } else {
                    cloned.target_ids = intersected;
                    Some(cloned)
                }
            }
        })
        .collect()
}

fn fullscreen_icon_button(ui: &mut egui::Ui, is_fullscreen: bool) -> egui::Response {
    let size = Vec2::new(30.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if is_fullscreen {
            Color32::from_rgb(0x16, 0x2B, 0x38)
        } else if resp.hovered() {
            Color32::from_rgb(0x2B, 0x35, 0x45)
        } else {
            MA_KEY
        };
        let border = if is_fullscreen {
            MA_CYAN
        } else if resp.hovered() {
            MA_YELLOW
        } else {
            MA_BORDER
        };
        let fg = if is_fullscreen {
            MA_CYAN
        } else if resp.hovered() {
            Color32::WHITE
        } else {
            MA_MUTED
        };

        p.rect(
            rect,
            CornerRadius::same(5),
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );

        let icon = rect.shrink(7.5);
        let stroke = Stroke::new(1.6_f32, fg);
        let arm = 4.5_f32;

        if is_fullscreen {
            // Inward corner brackets (exit fullscreen)
            let mx = icon.left() + arm;
            let rx = icon.right() - arm;
            let my = icon.top() + arm;
            let by = icon.bottom() - arm;
            // top-left
            p.line_segment([egui::Pos2::new(icon.left(), my), egui::Pos2::new(mx, my)], stroke);
            p.line_segment([egui::Pos2::new(mx, icon.top()), egui::Pos2::new(mx, my)], stroke);
            // top-right
            p.line_segment([egui::Pos2::new(icon.right(), my), egui::Pos2::new(rx, my)], stroke);
            p.line_segment([egui::Pos2::new(rx, icon.top()), egui::Pos2::new(rx, my)], stroke);
            // bottom-left
            p.line_segment([egui::Pos2::new(icon.left(), by), egui::Pos2::new(mx, by)], stroke);
            p.line_segment([egui::Pos2::new(mx, icon.bottom()), egui::Pos2::new(mx, by)], stroke);
            // bottom-right
            p.line_segment([egui::Pos2::new(icon.right(), by), egui::Pos2::new(rx, by)], stroke);
            p.line_segment([egui::Pos2::new(rx, icon.bottom()), egui::Pos2::new(rx, by)], stroke);
        } else {
            // Outward corner brackets (enter fullscreen)
            // top-left
            p.line_segment([icon.left_top(), egui::Pos2::new(icon.left() + arm, icon.top())], stroke);
            p.line_segment([icon.left_top(), egui::Pos2::new(icon.left(), icon.top() + arm)], stroke);
            // top-right
            p.line_segment([icon.right_top(), egui::Pos2::new(icon.right() - arm, icon.top())], stroke);
            p.line_segment([icon.right_top(), egui::Pos2::new(icon.right(), icon.top() + arm)], stroke);
            // bottom-left
            p.line_segment([icon.left_bottom(), egui::Pos2::new(icon.left() + arm, icon.bottom())], stroke);
            p.line_segment([icon.left_bottom(), egui::Pos2::new(icon.left(), icon.bottom() - arm)], stroke);
            // bottom-right
            p.line_segment([icon.right_bottom(), egui::Pos2::new(icon.right() - arm, icon.bottom())], stroke);
            p.line_segment([icon.right_bottom(), egui::Pos2::new(icon.right(), icon.bottom() - arm)], stroke);
        }
    }
    let tip = if is_fullscreen {
        "Salir de pantalla completa (F11)"
    } else {
        "Pantalla completa (F11)"
    };
    resp.on_hover_text(tip)
}

#[allow(dead_code)]
fn _assert_dmx_len(_: &[u8; DMX_UNIVERSE_SIZE]) {}
