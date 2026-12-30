use crate::dmx::lerp_values_map;
use crate::fx_engine::{evaluate_fx_instances, fx_instance_from_preset, FxClockOptions};
use crate::state::{AppState, CueRuntimeState};
use crate::types::{
    apply_scoped_fixture_values, infer_scene_kind, infer_scene_scope, now_ms, FixtureValues,
    FxInstance, ParameterScope, ScenePreset,
};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

struct ActiveLayer {
    scene: ScenePreset,
    scope: ParameterScope,
    level01: f64,
    mix_mode: String,
    activated_at: i64,
    runtime_key: Option<String>,
    fade_ms: u32,
    cue_id: Option<String>,
    owner_id: String,
}

/// Computes the single authoritative blended DMX fixture frame:
/// Base Live Scene -> Active CueLists (with fade & follow/loop) -> Active MA3 Faders -> Wolfmix W1 FX Layers
pub async fn compute_blended_output_frame(app: &AppState, now_ms_val: i64) -> HashMap<String, FixtureValues> {
    let (fixtures, scenes, fx_presets, library, global_mix, live_values, cue_lists, faders, fx_instances, global_bpm, bpm_epoch) = {
        let s = app.shared.read().await;
        (
            s.fixtures.clone().unwrap_or_default(),
            s.scenes.clone().unwrap_or_default(),
            s.fx_presets.clone().unwrap_or_default(),
            s.fixture_library.clone().unwrap_or_default(),
            s.mix_mode.clone().unwrap_or_else(|| "htp-dim-ltp-rest".to_string()),
            s.live_values.clone().unwrap_or_default(),
            s.cue_lists.clone().unwrap_or_default(),
            s.ma3_faders.clone().unwrap_or_default(),
            s.fx_instances.clone().unwrap_or_default(),
            s.global_bpm.unwrap_or(120.0),
            s.bpm_epoch_ms.unwrap_or(app.fx_start_time),
        )
    };

    let mut frame: HashMap<String, FixtureValues> = fixtures
        .iter()
        .map(|f| {
            let base = live_values
                .get(&f.id)
                .cloned()
                .unwrap_or_else(FixtureValues::off);
            (f.id.clone(), base)
        })
        .collect();

    let mut layers: Vec<ActiveLayer> = Vec::new();
    let mut transient_fx: Vec<FxInstance> = Vec::new();
    let mut follow_triggers: Vec<(String, usize)> = Vec::new();

    // 1) Active CueLists
    {
        let mut rt_map = app.cue_runtime.write().await;
        for cl in &cue_lists {
            if cl.status != "playing"
                || cl.active_cue_index < 0
                || cl.active_cue_index as usize >= cl.cues.len()
                || cl.level == 0
            {
                continue;
            }
            let idx = cl.active_cue_index as usize;
            let cue = &cl.cues[idx];
            let Some(scene) = scenes.iter().find(|sc| Some(sc.id.as_str()) == cue.scene_id.as_deref()) else {
                continue;
            };
            let scope = cue.scope.clone().unwrap_or_else(|| infer_scene_scope(scene));
            let eff_mix = if cl.mix_mode == "inherit" {
                global_mix.clone()
            } else {
                cl.mix_mode.clone()
            };
            let rt_key = format!("cl:{}", cl.id);

            layers.push(ActiveLayer {
                scene: scene.clone(),
                scope,
                level01: (cl.level as f64 / 100.0).clamp(0.0, 1.0),
                mix_mode: eff_mix,
                activated_at: cl.activated_at,
                runtime_key: Some(rt_key.clone()),
                fade_ms: cue.fade_ms,
                cue_id: Some(cue.id.clone()),
                owner_id: cl.id.clone(),
            });

            if let Some(rt) = rt_map.get_mut(&rt_key) {
                if rt.cue_id == cue.id
                    && !rt.follow_fired
                    && (cue.trigger == "follow" || cue.trigger == "loop")
                    && now_ms_val >= rt.started_at + (cue.fade_ms.max(200) as i64) + (cue.delay_ms as i64)
                {
                    rt.follow_fired = true;
                    let next_idx = idx + 1;
                    if next_idx < cl.cues.len() {
                        follow_triggers.push((cl.id.clone(), next_idx));
                    } else if cue.trigger == "loop" && !cl.cues.is_empty() {
                        follow_triggers.push((cl.id.clone(), 0));
                    }
                }
            }
        }
    }

    // 2) Active / Flashing MA3 Faders
    for fd in &faders {
        let eff_level = if fd.flash { 100 } else { fd.level };
        if fd.target_type == "none" || fd.target_id.is_none() || (!fd.active && !fd.flash) || eff_level == 0 {
            continue;
        }
        let target_id = fd.target_id.as_deref().unwrap_or_default();
        let level01 = (eff_level as f64 / 100.0).clamp(0.0, 1.0);
        let eff_mix = if fd.mix_mode == "inherit" {
            global_mix.clone()
        } else {
            fd.mix_mode.clone()
        };

        match fd.target_type.as_str() {
            "scene" => {
                if let Some(scene) = scenes.iter().find(|sc| sc.id == target_id) {
                    layers.push(ActiveLayer {
                        scene: scene.clone(),
                        scope: infer_scene_scope(scene),
                        level01,
                        mix_mode: eff_mix,
                        activated_at: fd.activated_at,
                        runtime_key: None,
                        fade_ms: 0,
                        cue_id: None,
                        owner_id: fd.id.clone(),
                    });
                }
            }
            "cue" => {
                if let Some(cl) = cue_lists.iter().find(|c| c.id == target_id) {
                    let cue = fd
                        .cue_id
                        .as_deref()
                        .and_then(|cid| cl.cues.iter().find(|c| c.id == cid))
                        .or_else(|| cl.cues.first());
                    if let Some(cue) = cue {
                        if let Some(scene) = scenes.iter().find(|sc| Some(sc.id.as_str()) == cue.scene_id.as_deref()) {
                            layers.push(ActiveLayer {
                                scene: scene.clone(),
                                scope: cue.scope.clone().unwrap_or_else(|| infer_scene_scope(scene)),
                                level01,
                                mix_mode: eff_mix,
                                activated_at: fd.activated_at,
                                runtime_key: None,
                                fade_ms: 0,
                                cue_id: Some(cue.id.clone()),
                                owner_id: fd.id.clone(),
                            });
                        }
                    }
                }
            }
            "cuelist" => {
                if let Some(cl) = cue_lists.iter().find(|c| c.id == target_id) {
                    if !cl.cues.is_empty() {
                        let idx = if cl.active_cue_index >= 0 && (cl.active_cue_index as usize) < cl.cues.len() {
                            cl.active_cue_index as usize
                        } else {
                            0
                        };
                        let cue = &cl.cues[idx];
                        if let Some(scene) = scenes.iter().find(|sc| Some(sc.id.as_str()) == cue.scene_id.as_deref()) {
                            layers.push(ActiveLayer {
                                scene: scene.clone(),
                                scope: cue.scope.clone().unwrap_or_else(|| infer_scene_scope(scene)),
                                level01,
                                mix_mode: eff_mix,
                                activated_at: if fd.activated_at > 0 { fd.activated_at } else { cl.activated_at },
                                runtime_key: None,
                                fade_ms: 0,
                                cue_id: Some(cue.id.clone()),
                                owner_id: fd.id.clone(),
                            });
                        }
                    }
                }
            }
            "fx" => {
                if let Some(preset) = fx_presets.iter().find(|p| p.id == target_id) {
                    let mut inst = fx_instance_from_preset(preset, 100.0 + fd.slot_index as f64, Some(fd.id.clone()));
                    inst.id = format!("fader-fx-{}", fd.id);
                    inst.started_at = if fd.activated_at > 0 { fd.activated_at } else { app.fx_start_time };
                    inst.level = Some(eff_level as f64);
                    transient_fx.push(inst);
                }
            }
            _ => {}
        }
    }

    // 2b) Active / Flashing Scene Executor Faders
    {
        let sf_map = app.scene_faders.read().await.clone();
        for (scene_id, (lvl, flash, activated_at)) in sf_map {
            let eff_level = if flash { 100 } else { lvl };
            if eff_level == 0 {
                continue;
            }
            if let Some(scene) = scenes.iter().find(|sc| sc.id == scene_id) {
                layers.push(ActiveLayer {
                    scene: scene.clone(),
                    scope: infer_scene_scope(scene),
                    level01: (eff_level as f64 / 100.0).clamp(0.0, 1.0),
                    mix_mode: global_mix.clone(),
                    activated_at,
                    runtime_key: None,
                    fade_ms: 0,
                    cue_id: None,
                    owner_id: format!("sf:{scene_id}"),
                });
            }
        }
    }

    // Sort by activation order (LTP)
    layers.sort_by_key(|l| l.activated_at);

    // Apply Exclusive override when present
    let active_layers: Vec<&ActiveLayer> = if global_mix == "exclusive" && !layers.is_empty() {
        vec![layers.last().unwrap()]
    } else if let Some(last_excl) = layers.iter().rev().find(|l| l.mix_mode == "exclusive") {
        vec![last_excl]
    } else {
        layers.iter().collect()
    };

    let rt_snapshot = app.cue_runtime.read().await.clone();

    for layer in active_layers {
        let kind = infer_scene_kind(&layer.scene);
        if kind != "fx-only" {
            let mut interpolated_map: Option<HashMap<String, FixtureValues>> = None;
            if let Some(ref rt_key) = layer.runtime_key {
                if layer.fade_ms > 0 {
                    if let Some(rt) = rt_snapshot.get(rt_key) {
                        if Some(rt.cue_id.as_str()) == layer.cue_id.as_deref() {
                            let progress = ((now_ms_val - rt.started_at) as f64 / layer.fade_ms as f64).clamp(0.0, 1.0);
                            if progress < 1.0 {
                                interpolated_map = Some(lerp_values_map(&rt.from_values, &layer.scene.values, progress, &fixtures));
                            }
                        }
                    }
                }
            }

            let incoming_map = interpolated_map.as_ref().unwrap_or(&layer.scene.values);
            let use_htp_dimmer = layer.mix_mode == "htp-dim-ltp-rest";

            for f in &fixtures {
                let Some(incoming) = incoming_map.get(&f.id) else {
                    continue;
                };
                if let Some(current) = frame.get_mut(&f.id) {
                    *current = apply_scoped_fixture_values(current, incoming, &layer.scope, layer.level01, use_htp_dimmer);
                }
            }
        }

        if kind == "fx-only" || layer.scope.fx {
            if let Some(ref snaps) = layer.scene.fx_snapshot {
                for (i, snap) in snaps.iter().enumerate() {
                    let mut cloned = snap.clone();
                    cloned.id = format!("{}-snap-{i}", layer.owner_id);
                    cloned.enabled = true;
                    cloned.level = Some((snap.level.unwrap_or(100.0) * layer.level01).round());
                    cloned.order = 200.0 + i as f64;
                    if cloned.started_at == 0 {
                        cloned.started_at = if layer.activated_at > 0 {
                            layer.activated_at
                        } else {
                            app.fx_start_time
                        };
                    }
                    transient_fx.push(cloned);
                }
            }
        }
    }

    // 3) Evaluate active Wolfmix W1 FX layers + transient Cue/Fader FX layers
    let mut all_fx = fx_instances;
    all_fx.extend(transient_fx);

    let output = evaluate_fx_instances(
        &all_fx,
        now_ms_val,
        &fixtures,
        &frame,
        &library,
        FxClockOptions {
            global_bpm,
            bpm_epoch_ms: bpm_epoch,
            audio_beat_count: app.audio_beat_count.load(Ordering::Relaxed),
            audio_last_beat_at: app.audio_last_beat_at.load(Ordering::Relaxed) as i64,
        },
    );

    *app.last_blended.write().await = output.clone();

    // Fire follow / loop transitions after updating last_blended
    for (cl_id, next_idx) in follow_triggers {
        trigger_cue_list_transport(app, &cl_id, "jump", Some(next_idx)).await;
    }

    output
}

pub async fn trigger_cue_list_transport(
    app: &AppState,
    cue_list_id: &str,
    action: &str,
    jump_index: Option<usize>,
) {
    let now = now_ms();
    let prev_blended = app.last_blended.read().await.clone();

    let (next_state, rt_update) = {
        let mut s = app.shared.write().await;
        let Some(ref mut lists) = s.cue_lists else {
            return;
        };
        let Some(cl) = lists.iter_mut().find(|c| c.id == cue_list_id) else {
            return;
        };
        if cl.cues.is_empty() && action != "off" {
            return;
        }

        let mut rt_action: Option<(String, Option<CueRuntimeState>)> = None;
        match action {
            "off" => {
                cl.active_cue_index = -1;
                cl.status = "stopped".to_string();
                rt_action = Some((format!("cl:{}", cl.id), None));
            }
            "pause" => {
                cl.status = if cl.status == "paused" {
                    "playing".to_string()
                } else {
                    "paused".to_string()
                };
            }
            "go" => {
                let next_i = if cl.active_cue_index + 1 >= cl.cues.len() as i32 {
                    0
                } else {
                    cl.active_cue_index + 1
                };
                cl.active_cue_index = next_i;
                cl.status = "playing".to_string();
                cl.activated_at = now;
            }
            "back" => {
                let next_i = if cl.active_cue_index - 1 < 0 {
                    cl.cues.len() as i32 - 1
                } else {
                    cl.active_cue_index - 1
                };
                cl.active_cue_index = next_i;
                cl.status = "playing".to_string();
                cl.activated_at = now;
            }
            "jump" => {
                if let Some(ji) = jump_index {
                    if ji < cl.cues.len() {
                        cl.active_cue_index = ji as i32;
                        cl.status = "playing".to_string();
                        cl.activated_at = now;
                    }
                }
            }
            _ => {}
        }

        if cl.status == "playing" && cl.active_cue_index >= 0 && (cl.active_cue_index as usize) < cl.cues.len() {
            let cue = &cl.cues[cl.active_cue_index as usize];
            rt_action = Some((
                format!("cl:{}", cl.id),
                Some(CueRuntimeState {
                    cue_id: cue.id.clone(),
                    started_at: now,
                    fade_ms: cue.fade_ms,
                    delay_ms: cue.delay_ms,
                    from_values: prev_blended,
                    follow_fired: false,
                }),
            ));
        }

        s.active_cue_list_id = Some(cue_list_id.to_string());
        s.revision += 1;
        s.updated_by = Some("server-cue".to_string());
        (s.clone(), rt_action)
    };

    if let Some((key, maybe_rt)) = rt_update {
        let mut rt_map = app.cue_runtime.write().await;
        match maybe_rt {
            Some(rt) => {
                rt_map.insert(key, rt);
            }
            None => {
                rt_map.remove(&key);
            }
        }
    }

    app.schedule_persist();
    app.broadcast_json(&serde_json::json!({
        "type": "state:patch",
        "state": next_state,
    }));

    if !app.has_any_active_playback().await {
        app.rebuild_and_send_dmx(None).await;
    }
}
