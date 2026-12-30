use crate::defaults::builtin_fixture_library;
use crate::dmx::{
    get_available_interfaces, get_lan_urls, is_valid_ipv4, is_valid_port, is_valid_universe,
    DMX_UNIVERSE_SIZE,
};
use crate::gdtf::{download_and_parse_gdtf, fetch_gdtf_share_list, login_gdtf_share};
use crate::state::{
    build_template_project, is_safe_project_id, slugify_project_id, to_project_summary,
    write_text_atomic, AppState,
};
use crate::types::{clamp_byte_f64, now_ms, ProjectFile, SharedConsoleState};
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::fs;
use std::sync::Arc;

pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/artnet/status", get(artnet_status))
        .route("/api/artnet/interfaces", get(artnet_interfaces))
        .route("/api/artnet/config", post(artnet_config))
        .route("/api/artnet/send", post(artnet_send))
        .route("/api/artnet/test", post(artnet_test))
        .route("/api/state", get(get_state))
        .route("/api/state/sync", post(sync_state))
        .route("/api/projects", get(list_projects))
        .route("/api/projects/:id", get(get_project))
        .route("/api/projects/:id", delete(delete_project))
        .route("/api/projects/new", post(new_project))
        .route("/api/projects/save", post(save_project))
        .route("/api/projects/save-as", post(save_project_as))
        .route("/api/projects/open", post(open_project))
        .route("/api/projects/import", post(import_project))
        .route("/api/gdtf/status", get(gdtf_status))
        .route("/api/gdtf/login", post(gdtf_login))
        .route("/api/gdtf/logout", post(gdtf_logout))
        .route("/api/gdtf/search", get(gdtf_search))
        .route("/api/gdtf/import-share", post(gdtf_import_share))
}

fn json_err(status: StatusCode, msg: &str) -> Response {
    (status, Json(serde_json::json!({ "error": msg }))).into_response()
}

async fn artnet_status(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    Json(app.public_artnet_status().await)
}

async fn artnet_interfaces(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "interfaces": get_available_interfaces(),
        "lanUrls": get_lan_urls(app.port),
        "serverPort": app.port,
    }))
}

async fn get_state(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    Json(app.shared.read().await.clone())
}

async fn sync_state(
    State(app): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let updated_by = body
        .get("clientId")
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(64).collect());
    let Ok(patch) = serde_json::from_value::<SharedConsoleState>(body) else {
        return json_err(StatusCode::BAD_REQUEST, "Estado inválido");
    };
    app.apply_state_patch(patch, updated_by).await;
    let rev = app.shared.read().await.revision;
    Json(serde_json::json!({ "ok": true, "revision": rev })).into_response()
}

// ────────────────────── Projects ──────────────────────

async fn list_projects(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    let projects = app.list_saved_projects().await;
    let s = app.shared.read().await;
    Json(serde_json::json!({
        "projects": projects,
        "activeProjectId": s.active_project_id,
        "activeProjectName": s.active_project_name.clone().unwrap_or_else(|| "Proyecto principal".to_string()),
        "activeProjectDescription": s.active_project_description.clone().unwrap_or_default(),
        "projectDirty": s.project_dirty.unwrap_or(false),
    }))
}

async fn get_project(
    State(app): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if !is_safe_project_id(&id) {
        return json_err(StatusCode::BAD_REQUEST, "Identificador de proyecto inválido.");
    }
    match app.read_project_by_id(&id) {
        Some(file) => Json(file).into_response(),
        None => json_err(StatusCode::NOT_FOUND, "Proyecto no encontrado en el servidor."),
    }
}

#[derive(Deserialize)]
struct NewProjectReq {
    name: Option<String>,
    description: Option<String>,
    template: Option<String>,
}

async fn new_project(
    State(app): State<Arc<AppState>>,
    Json(body): Json<NewProjectReq>,
) -> Response {
    let name = body
        .name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Nuevo proyecto".to_string());
    let description = body.description.unwrap_or_default();
    let template = if body.template.as_deref() == Some("empty") {
        "empty"
    } else {
        "4par"
    };

    app.ensure_projects_dir();
    let cfg = app.artnet.read().await.config.clone();
    let file = build_template_project(&name, &description, template, cfg.universe, cfg);
    let Some(path) = app.resolve_project_path(&file.id) else {
        return json_err(StatusCode::BAD_REQUEST, "Nombre de proyecto inválido.");
    };
    let Ok(json) = serde_json::to_string_pretty(&file) else {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Error serializando proyecto.");
    };
    if write_text_atomic(&path, &json).is_err() {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo crear el archivo de proyecto.");
    }
    app.apply_loaded_project(&file).await;
    let state_snap = app.shared.read().await.clone();
    Json(serde_json::json!({
        "ok": true,
        "project": to_project_summary(&file),
        "state": state_snap,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct SaveProjectReq {
    name: Option<String>,
    description: Option<String>,
}

async fn save_project(
    State(app): State<Arc<AppState>>,
    Json(body): Json<SaveProjectReq>,
) -> Response {
    app.ensure_projects_dir();
    let (existing_id, cur_name, cur_desc) = {
        let s = app.shared.read().await;
        (
            s.active_project_id.clone().filter(|id| is_safe_project_id(id)),
            s.active_project_name
                .clone()
                .unwrap_or_else(|| "Proyecto principal".to_string()),
            s.active_project_description.clone().unwrap_or_default(),
        )
    };
    let existing_created = existing_id
        .as_deref()
        .and_then(|id| app.read_project_by_id(id))
        .map(|f| f.created_at);
    let name = body.name.filter(|s| !s.trim().is_empty()).unwrap_or(cur_name);
    let description = body.description.unwrap_or(cur_desc);
    let id = existing_id.unwrap_or_else(|| slugify_project_id(&name));

    let Some(path) = app.resolve_project_path(&id) else {
        return json_err(StatusCode::BAD_REQUEST, "Identificador de proyecto inválido.");
    };
    let file = app
        .build_project_from_current(id.clone(), name, description, existing_created)
        .await;
    let Ok(json) = serde_json::to_string_pretty(&file) else {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Error serializando proyecto.");
    };
    if write_text_atomic(&path, &json).is_err() {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar el archivo de proyecto.");
    }

    let snap = {
        let mut s = app.shared.write().await;
        s.active_project_id = Some(id);
        s.active_project_name = Some(file.name.clone());
        s.active_project_description = Some(file.description.clone());
        s.project_dirty = Some(false);
        s.revision += 1;
        s.clone()
    };
    app.schedule_persist();
    app.broadcast_json(&serde_json::json!({ "type": "state:patch", "state": snap }));
    Json(serde_json::json!({
        "ok": true,
        "project": to_project_summary(&file),
        "state": snap,
    }))
    .into_response()
}

async fn save_project_as(
    State(app): State<Arc<AppState>>,
    Json(body): Json<SaveProjectReq>,
) -> Response {
    let Some(name) = body.name.filter(|s| !s.trim().is_empty()) else {
        return json_err(StatusCode::BAD_REQUEST, "Introduce un nombre para el nuevo proyecto.");
    };
    let description = body.description.unwrap_or_default();
    app.ensure_projects_dir();
    let id = slugify_project_id(&name);
    let Some(path) = app.resolve_project_path(&id) else {
        return json_err(StatusCode::BAD_REQUEST, "No se pudo generar un identificador seguro.");
    };
    let file = app
        .build_project_from_current(id.clone(), name, description, None)
        .await;
    let Ok(json) = serde_json::to_string_pretty(&file) else {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Error serializando proyecto.");
    };
    if write_text_atomic(&path, &json).is_err() {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar la copia del proyecto.");
    }

    let snap = {
        let mut s = app.shared.write().await;
        s.active_project_id = Some(id);
        s.active_project_name = Some(file.name.clone());
        s.active_project_description = Some(file.description.clone());
        s.project_dirty = Some(false);
        s.revision += 1;
        s.clone()
    };
    app.schedule_persist();
    app.broadcast_json(&serde_json::json!({ "type": "state:patch", "state": snap }));
    Json(serde_json::json!({
        "ok": true,
        "project": to_project_summary(&file),
        "state": snap,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct OpenProjectReq {
    id: String,
}

async fn open_project(
    State(app): State<Arc<AppState>>,
    Json(body): Json<OpenProjectReq>,
) -> Response {
    if !is_safe_project_id(&body.id) {
        return json_err(StatusCode::BAD_REQUEST, "Identificador de proyecto inválido.");
    }
    let Some(file) = app.read_project_by_id(&body.id) else {
        return json_err(StatusCode::NOT_FOUND, "No se encontró el proyecto solicitado.");
    };
    app.apply_loaded_project(&file).await;
    let snap = app.shared.read().await.clone();
    Json(serde_json::json!({
        "ok": true,
        "project": to_project_summary(&file),
        "state": snap,
    }))
    .into_response()
}

async fn import_project(
    State(app): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let raw = body.get("project").cloned().unwrap_or(body);
    let Ok(mut file) = serde_json::from_value::<ProjectFile>(raw) else {
        return json_err(StatusCode::BAD_REQUEST, "El archivo no tiene formato de proyecto EscenaDMX.");
    };
    if file.format != "escenadmx-project" {
        return json_err(StatusCode::BAD_REQUEST, "Formato inválido: se esperaba \"escenadmx-project\".");
    }
    app.ensure_projects_dir();
    let safe_id = slugify_project_id(&file.name);
    file.id = safe_id.clone();
    file.updated_at = now_ms();
    let Some(path) = app.resolve_project_path(&safe_id) else {
        return json_err(StatusCode::BAD_REQUEST, "Identificador de proyecto inválido.");
    };
    let Ok(json) = serde_json::to_string_pretty(&file) else {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Error serializando proyecto.");
    };
    if write_text_atomic(&path, &json).is_err() {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo importar el proyecto.");
    }
    app.apply_loaded_project(&file).await;
    let snap = app.shared.read().await.clone();
    Json(serde_json::json!({
        "ok": true,
        "project": to_project_summary(&file),
        "state": snap,
    }))
    .into_response()
}

async fn delete_project(
    State(app): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if !is_safe_project_id(&id) {
        return json_err(StatusCode::BAD_REQUEST, "Identificador de proyecto inválido.");
    }
    let Some(path) = app.resolve_project_path(&id) else {
        return json_err(StatusCode::BAD_REQUEST, "Identificador inválido.");
    };
    if !path.exists() {
        return json_err(StatusCode::NOT_FOUND, "Proyecto no encontrado.");
    }
    if fs::remove_file(&path).is_err() {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo eliminar el archivo de proyecto.");
    }

    let maybe_patch = {
        let mut s = app.shared.write().await;
        if s.active_project_id.as_deref() == Some(id.as_str()) {
            s.active_project_id = None;
            s.project_dirty = Some(true);
            s.revision += 1;
            Some(s.clone())
        } else {
            None
        }
    };
    if let Some(snap) = maybe_patch {
        app.schedule_persist();
        app.broadcast_json(&serde_json::json!({ "type": "state:patch", "state": snap }));
    }
    let projects = app.list_saved_projects().await;
    Json(serde_json::json!({ "ok": true, "projects": projects })).into_response()
}

// ────────────────────── Art-Net Config & Send ──────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtNetConfigReq {
    enabled: Option<bool>,
    interface_ip: Option<String>,
    target_ip: Option<String>,
    port: Option<u16>,
    universe: Option<u16>,
    keepalive: Option<bool>,
}

async fn artnet_config(
    State(app): State<Arc<AppState>>,
    Json(body): Json<ArtNetConfigReq>,
) -> Response {
    let cur = app.artnet.read().await.config.clone();
    let next_enabled = body.enabled.unwrap_or(cur.enabled);
    let next_keepalive = body.keepalive.unwrap_or(cur.keepalive);
    let next_iface = body
        .interface_ip
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| cur.interface_ip.clone());
    let next_ip = body
        .target_ip
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| cur.target_ip.clone());
    let next_port = body.port.unwrap_or(cur.port);
    let next_universe = body.universe.unwrap_or(cur.universe);

    let available = get_available_interfaces();
    if next_iface != "0.0.0.0" && !available.iter().any(|i| i.address == next_iface) {
        return json_err(
            StatusCode::BAD_REQUEST,
            "La tarjeta de red seleccionada no existe o no está activa.",
        );
    }
    if !is_valid_ipv4(&next_ip) {
        return json_err(
            StatusCode::BAD_REQUEST,
            "Dirección IP destino inválida (formato IPv4, ej. 192.168.1.255).",
        );
    }
    if !is_valid_port(next_port) {
        return json_err(StatusCode::BAD_REQUEST, "Puerto UDP inválido (1–65535).");
    }
    if !is_valid_universe(next_universe) {
        return json_err(StatusCode::BAD_REQUEST, "Universo Art-Net inválido (0–32767).");
    }

    let iface_changed = {
        let mut art = app.artnet.write().await;
        let changed = next_iface != art.config.interface_ip || !art.socket_ready;
        art.config.enabled = next_enabled;
        art.config.interface_ip = next_iface.clone();
        art.config.target_ip = next_ip;
        art.config.port = next_port;
        art.config.universe = next_universe;
        art.config.keepalive = next_keepalive;
        changed
    };

    if iface_changed {
        if let Err(err) = app.bind_udp_socket(&next_iface).await {
            let status = app.public_artnet_status().await;
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": format!("No se pudo abrir la tarjeta de red {next_iface}: {err}"),
                    "status": status,
                })),
            )
                .into_response();
        }
    }

    if !next_enabled {
        let mut art = app.artnet.write().await;
        art.last_mode = "simulation".to_string();
        art.last_error = None;
    } else {
        let _ = app.send_artdmx_frame().await;
    }

    let snap = {
        let mut s = app.shared.write().await;
        s.project_dirty = Some(true);
        s.revision += 1;
        s.clone()
    };
    app.schedule_persist();
    let status = app.public_artnet_status().await;
    app.broadcast_json(&serde_json::json!({ "type": "artnet:status", "status": status }));
    app.broadcast_json(&serde_json::json!({ "type": "state:patch", "state": snap }));
    Json(status).into_response()
}

#[derive(Deserialize)]
struct ArtNetSendReq {
    channels: Vec<f64>,
    universe: Option<u16>,
}

async fn artnet_send(
    State(app): State<Arc<AppState>>,
    Json(body): Json<ArtNetSendReq>,
) -> Response {
    if body.channels.len() > DMX_UNIVERSE_SIZE {
        return json_err(StatusCode::BAD_REQUEST, "Se superó el límite de 512 canales DMX");
    }
    if let Some(uni) = body.universe {
        if !is_valid_universe(uni) {
            return json_err(StatusCode::BAD_REQUEST, "Universo inválido");
        }
        app.artnet.write().await.config.universe = uni;
    }
    let mut next_buf = [0u8; DMX_UNIVERSE_SIZE];
    for (i, v) in body.channels.iter().enumerate() {
        next_buf[i] = clamp_byte_f64(*v);
    }
    app.artnet.write().await.dmx_buffer = next_buf;
    let (ok, mode, error) = app.send_artdmx_frame().await;
    let art = app.artnet.read().await;
    Json(serde_json::json!({
        "ok": ok,
        "mode": mode,
        "error": error,
        "packetsSent": art.packets_sent,
        "lastSentAt": art.last_sent_at,
        "sequence": art.sequence,
        "boundAddress": art.bound_address,
        "socketReady": art.socket_ready,
    }))
    .into_response()
}

async fn artnet_test(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    let (ready, iface) = {
        let art = app.artnet.read().await;
        (art.socket_ready, art.config.interface_ip.clone())
    };
    if !ready {
        let _ = app.bind_udp_socket(&iface).await;
    }
    let (ok, mode, error) = app.send_artdmx_frame().await;
    let mut val = serde_json::to_value(app.public_artnet_status().await).unwrap_or_default();
    if let Some(obj) = val.as_object_mut() {
        obj.insert("ok".to_string(), serde_json::json!(ok));
        obj.insert("mode".to_string(), serde_json::json!(mode));
        obj.insert("error".to_string(), serde_json::json!(error));
    }
    Json(val)
}

// ────────────────────── GDTF Share Proxy ──────────────────────

async fn gdtf_status(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    let s = app.gdtf_session.read().await;
    Json(serde_json::json!({
        "authenticated": s.cookie.is_some(),
        "username": s.username,
        "cachedCount": s.cached_list.len(),
    }))
}

#[derive(Deserialize)]
struct GdtfLoginReq {
    user: String,
    password: String,
}

async fn gdtf_login(
    State(app): State<Arc<AppState>>,
    Json(body): Json<GdtfLoginReq>,
) -> Response {
    let user = body.user.trim();
    if user.is_empty() || body.password.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Introduce usuario y contraseña de GDTF Share.");
    }
    match login_gdtf_share(&app, user, &body.password).await {
        Ok(()) => Json(serde_json::json!({ "ok": true, "username": user })).into_response(),
        Err(msg) => json_err(StatusCode::UNAUTHORIZED, &msg),
    }
}

async fn gdtf_logout(State(app): State<Arc<AppState>>) -> impl IntoResponse {
    let mut s = app.gdtf_session.write().await;
    s.cookie = None;
    s.username = None;
    s.cached_list.clear();
    s.cached_at = 0;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct GdtfSearchQuery {
    q: Option<String>,
}

async fn gdtf_search(
    State(app): State<Arc<AppState>>,
    Query(query): Query<GdtfSearchQuery>,
) -> Response {
    let q = query.q.unwrap_or_default().trim().to_lowercase();
    match fetch_gdtf_share_list(&app).await {
        Ok(list) => {
            let filtered: Vec<_> = if q.is_empty() {
                list
            } else {
                list.into_iter()
                    .filter(|item| {
                        let modes_str: String = item
                            .modes
                            .iter()
                            .map(|m| m.name.as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let hay = format!(
                            "{} {} {} {}",
                            item.fixture, item.manufacturer, item.creator, modes_str
                        )
                        .to_lowercase();
                        hay.contains(&q)
                    })
                    .collect()
            };
            let total = filtered.len();
            let items: Vec<_> = filtered.into_iter().take(60).collect();
            Json(serde_json::json!({ "total": total, "items": items })).into_response()
        }
        Err(msg) => json_err(StatusCode::UNAUTHORIZED, &msg),
    }
}

#[derive(Deserialize)]
struct GdtfImportReq {
    rid: i64,
}

async fn gdtf_import_share(
    State(app): State<Arc<AppState>>,
    Json(body): Json<GdtfImportReq>,
) -> Response {
    if body.rid <= 0 {
        return json_err(StatusCode::BAD_REQUEST, "Revision ID (rid) inválido.");
    }
    match download_and_parse_gdtf(&app, body.rid).await {
        Ok(fixture_def) => {
            let mut next_lib = app
                .shared
                .read()
                .await
                .fixture_library
                .clone()
                .unwrap_or_else(builtin_fixture_library);
            next_lib.retain(|d| d.id != fixture_def.id);
            next_lib.push(fixture_def.clone());

            let patch = SharedConsoleState {
                fixtures: None,
                fixture_library: Some(next_lib),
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
            };
            app.apply_state_patch(patch, Some("server-gdtf".to_string()))
                .await;
            Json(serde_json::json!({ "ok": true, "fixture": fixture_def })).into_response()
        }
        Err(msg) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &msg),
    }
}
