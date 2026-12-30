use crate::mixer::trigger_cue_list_transport;
use crate::state::AppState;
use crate::types::{now_ms, FixtureValues, SharedConsoleState};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(app): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, app))
}

async fn handle_socket(socket: WebSocket, app: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = app.ws_tx.subscribe();

    let count = app.ws_clients.fetch_add(1, Ordering::Relaxed) + 1;
    app.broadcast_json(&serde_json::json!({ "type": "clients", "count": count }));

    // Immediate authoritative full sync on connect
    let init_payload = serde_json::json!({
        "type": "init",
        "state": app.shared.read().await.clone(),
        "artnet": app.public_artnet_status().await,
    });
    if let Ok(text) = serde_json::to_string(&init_payload) {
        let _ = sender.send(Message::Text(text)).await;
    }

    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                Ok(msg) = rx.recv() => {
                    if sender.send(Message::Text(msg)).await.is_err() {
                        break;
                    }
                }
                Some(msg) = direct_rx.recv() => {
                    if sender.send(Message::Text(msg)).await.is_err() {
                        break;
                    }
                }
                else => break,
            }
        }
    });

    let app_recv = Arc::clone(&app);
    let mut client_id: Option<String> = None;

    while let Some(Ok(frame)) = receiver.next().await {
        let Message::Text(text) = frame else {
            continue;
        };
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if let Some(cid) = msg.get("clientId").and_then(|v| v.as_str()) {
            client_id = Some(cid.chars().take(64).collect());
        }
        let msg_type = msg.get("type").and_then(|v| v.as_str()).unwrap_or_default();

        match msg_type {
            "ping" => {
                if let Ok(payload) = serde_json::to_string(&serde_json::json!({ "type": "pong", "t": now_ms() })) {
                    let _ = direct_tx.send(payload);
                }
            }
            "init:request" => {
                let init = serde_json::json!({
                    "type": "init",
                    "state": app_recv.shared.read().await.clone(),
                    "artnet": app_recv.public_artnet_status().await,
                });
                if let Ok(payload) = serde_json::to_string(&init) {
                    let _ = direct_tx.send(payload);
                }
            }
            "fx:beat" => {
                let c = app_recv.audio_beat_count.fetch_add(1, Ordering::Relaxed) + 1;
                let now = now_ms();
                app_recv
                    .audio_last_beat_at
                    .store(now.max(0) as u64, Ordering::Relaxed);
                app_recv.broadcast_json(&serde_json::json!({
                    "type": "fx:beat",
                    "count": c,
                    "at": now,
                }));
            }
            "cue:transport" => {
                let Some(cl_id) = msg.get("cueListId").and_then(|v| v.as_str()) else {
                    continue;
                };
                let Some(action) = msg.get("action").and_then(|v| v.as_str()) else {
                    continue;
                };
                let index = msg.get("index").and_then(|v| v.as_u64()).map(|i| i as usize);
                trigger_cue_list_transport(&app_recv, cl_id, action, index).await;
            }
            "fader:live" => {
                let Some(fader_id) = msg.get("faderId").and_then(|v| v.as_str()) else {
                    continue;
                };
                let now = now_ms();
                let next_snap = {
                    let mut s = app_recv.shared.write().await;
                    let Some(ref mut faders) = s.ma3_faders else {
                        continue;
                    };
                    let Some(fd) = faders.iter_mut().find(|f| f.id == fader_id) else {
                        continue;
                    };
                    let prev_active = fd.active;
                    if let Some(lvl) = msg.get("level").and_then(|v| v.as_f64()) {
                        fd.level = lvl.round().clamp(0.0, 100.0) as u8;
                    }
                    if let Some(fl) = msg.get("flash").and_then(|v| v.as_bool()) {
                        fd.flash = fl;
                    }
                    let now_active = fd.level > 0 || fd.flash;
                    let became_active = !prev_active && now_active;
                    fd.active = now_active;
                    if became_active {
                        fd.activated_at = now;
                    } else if !now_active {
                        fd.activated_at = 0;
                    }
                    s.revision += 1;
                    s.updated_by = client_id.clone();
                    s.clone()
                };
                app_recv.schedule_persist();
                app_recv.broadcast_json(&serde_json::json!({
                    "type": "state:patch",
                    "state": next_snap,
                }));
                if !app_recv.has_any_active_playback().await {
                    app_recv.rebuild_and_send_dmx(None).await;
                    app_recv.broadcast_json(&serde_json::json!({
                        "type": "fx:frame",
                        "values": serde_json::Value::Null,
                    }));
                }
            }
            "state:patch" => {
                if let Some(patch_val) = msg.get("patch") {
                    if let Ok(patch) = serde_json::from_value::<SharedConsoleState>(patch_val.clone()) {
                        app_recv.apply_state_patch(patch, client_id.clone()).await;
                    }
                }
            }
            "dmx:live" => {
                let Some(patch_val) = msg.get("patch") else {
                    continue;
                };
                let Some(lv_val) = patch_val.get("liveValues") else {
                    continue;
                };
                let Ok(clean) = serde_json::from_value::<HashMap<String, FixtureValues>>(lv_val.clone()) else {
                    continue;
                };
                let (active_scene_id, updated_by) = {
                    let mut s = app_recv.shared.write().await;
                    s.live_values = Some(clean.clone());
                    if let Some(sid) = patch_val.get("activeSceneId").and_then(|v| v.as_str()) {
                        s.active_scene_id = Some(sid.to_string());
                    }
                    s.revision += 1;
                    s.updated_by = client_id.clone();
                    (s.active_scene_id.clone(), s.updated_by.clone())
                };
                if !app_recv.has_any_active_playback().await {
                    app_recv.rebuild_and_send_dmx(None).await;
                }
                app_recv.schedule_persist();
                app_recv.broadcast_json(&serde_json::json!({
                    "type": "dmx:live",
                    "liveValues": clean,
                    "activeSceneId": active_scene_id,
                    "updatedBy": updated_by,
                }));
            }
            _ => {}
        }
    }

    send_task.abort();
    let remaining = app.ws_clients.fetch_sub(1, Ordering::Relaxed).saturating_sub(1);
    app.broadcast_json(&serde_json::json!({ "type": "clients", "count": remaining }));
}
