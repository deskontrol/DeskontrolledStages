mod api;
mod defaults;
mod dmx;
mod fx_engine;
mod gdtf;
mod midi_engine;
mod midi_map;
mod mixer;
mod state;
mod types;
mod ui;
mod ws;

use crate::dmx::get_lan_urls;
use crate::mixer::compute_blended_output_frame;
use crate::state::{slugify_project_id, write_text_atomic, AppState};
use crate::types::now_ms;
use axum::routing::get;
use axum::Router;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower_http::services::{ServeDir, ServeFile};

const FX_TICK_MS: u64 = 33; // ~30 Hz authoritative mixing & FX engine
const KEEPALIVE_INTERVAL_MS: u64 = 1000;
const PERSIST_DEBOUNCE_MS: u64 = 250;

fn resolve_dist_dir(base_dir: &PathBuf) -> Option<PathBuf> {
    let local = base_dir.join("dist");
    if local.join("index.html").exists() {
        return Some(local);
    }
    let parent = base_dir.join("..").join("dist");
    if parent.join("index.html").exists() {
        return Some(parent);
    }
    None
}

async fn boot_background_services(app: Arc<AppState>, start_http_server: bool) {
    app.ensure_projects_dir();
    app.load_persisted_state().await;

    if app.list_saved_projects().await.is_empty() {
        let (name, desc) = {
            let s = app.shared.read().await;
            (
                s.active_project_name
                    .clone()
                    .unwrap_or_else(|| "Proyecto principal".to_string()),
                s.active_project_description
                    .clone()
                    .unwrap_or_else(|| "Escenas y configuración inicial".to_string()),
            )
        };
        let initial_id = slugify_project_id(&name);
        let file = app
            .build_project_from_current(initial_id.clone(), name, desc, None)
            .await;
        if let Some(path) = app.resolve_project_path(&initial_id) {
            if let Ok(json) = serde_json::to_string_pretty(&file) {
                let _ = write_text_atomic(&path, &json);
                let mut s = app.shared.write().await;
                s.active_project_id = Some(initial_id);
                s.project_dirty = Some(false);
            }
        }
    }

    let iface_ip = app.artnet.read().await.config.interface_ip.clone();
    if let Err(err) = app.bind_udp_socket(&iface_ip).await {
        tracing::warn!("Socket Art-Net inicial no disponible en {iface_ip}: {err}");
    }

    if let (Ok(u), Ok(p)) = (
        std::env::var("GDTF_SHARE_USER"),
        std::env::var("GDTF_SHARE_PASS"),
    ) {
        let app_login = Arc::clone(&app);
        tokio::spawn(async move {
            let _ = crate::gdtf::login_gdtf_share(&app_login, &u, &p).await;
        });
    }

    app.rebuild_and_send_dmx(None).await;

    // 30 Hz Blended Mixing & Wolfmix W1 FX loop
    let app_fx = Arc::clone(&app);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(FX_TICK_MS));
        let mut frame_counter: u64 = 0;
        let mut was_playing = false;

        loop {
            interval.tick().await;
            let now = now_ms();
            // Always drive scene crossfades & F8 DMX test sweeps independently of UI focus
            let _ = app_fx.tick_active_fade(now).await;
            let _ = app_fx.tick_dmx_test_sweep(now).await;

            let active = app_fx.has_any_active_playback().await;
            if !active {
                if was_playing {
                    was_playing = false;
                    app_fx.rebuild_and_send_dmx(None).await;
                    app_fx.broadcast_json(&serde_json::json!({
                        "type": "fx:frame",
                        "values": serde_json::Value::Null,
                    }));
                }
                continue;
            }
            was_playing = true;
            if app_fx.shared.read().await.blackout.unwrap_or(false) {
                continue;
            }

            let output = compute_blended_output_frame(&app_fx, now).await;
            app_fx.rebuild_and_send_dmx(Some(&output)).await;

            frame_counter += 1;
            if frame_counter % 2 == 0 {
                app_fx.broadcast_json(&serde_json::json!({
                    "type": "fx:frame",
                    "values": output,
                }));
            }
        }
    });

    // 1 Hz Art-Net keepalive + periodic off-thread network interface cache refresh
    let app_ka = Arc::clone(&app);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(KEEPALIVE_INTERVAL_MS));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count += 1;
            if tick_count % 10 == 0 {
                app_ka.refresh_network_cache().await;
            }
            let should_send = {
                let art = app_ka.artnet.read().await;
                art.config.enabled && art.config.keepalive && art.socket_ready
            };
            if should_send && !app_ka.has_any_active_playback().await {
                let _ = app_ka.send_artdmx_frame().await;
            }
        }
    });

    // Debounced atomic persistence flush
    let app_persist = Arc::clone(&app);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(PERSIST_DEBOUNCE_MS));
        loop {
            interval.tick().await;
            app_persist.flush_persist_if_dirty().await;
        }
    });

    if start_http_server {
        let port = app.port;
        let mut router = Router::new()
            .route("/ws", get(ws::ws_handler))
            .merge(api::api_router());

        if let Some(dist_dir) = resolve_dist_dir(&app.base_dir) {
            let index_file = dist_dir.join("index.html");
            let spa_service = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(index_file));
            router = router.fallback_service(spa_service);
        }

        let router = router.with_state(Arc::clone(&app));
        let bind_addr = format!("0.0.0.0:{port}");
        if let Ok(listener) = tokio::net::TcpListener::bind(&bind_addr).await {
            tracing::info!("Servidor Wi-Fi/API activo en http://localhost:{port}");
            for url in get_lan_urls(port) {
                tracing::info!("  → Acceso móvil / tablet: {url}");
            }
            tokio::spawn(async move {
                let _ = axum::serve(listener, router).await;
            });
        } else {
            tracing::warn!("Puerto {port} ocupado; continuando en modo escritorio local sin servidor Wi-Fi.");
        }
    }
}

fn main() -> eframe::Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "escenadmx_desktop=info,tower_http=warn".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless");

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);

    let base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let rt = tokio::runtime::Runtime::new().expect("No se pudo iniciar Tokio");
    let app_state = AppState::new(port, base_dir);

    rt.block_on(boot_background_services(Arc::clone(&app_state), true));

    if headless {
        println!("EscenaDMX ejecutándose en modo servidor headless en puerto {port}. Pulsa Ctrl+C para salir.");
        rt.block_on(async {
            let _ = tokio::signal::ctrl_c().await;
            app_state.flush_persist_if_dirty().await;
        });
        return Ok(());
    }

    let handle = rt.handle().clone();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("DESKONTROLLED STAGES — Consola DMX Art-Net")
        .with_inner_size([1440.0, 860.0])
        .with_min_inner_size([1024.0, 640.0]);
    if let Some(icon) = ui::brand::load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let native_options = eframe::NativeOptions {
        viewport,
        // Disable vsync so Windows DWM/WGL never stalls SwapBuffers indefinitely
        // when the window is minimized, occluded, or loses foreground focus.
        // Frame pacing is handled smoothly by request_repaint_after().
        vsync: false,
        ..Default::default()
    };

    let app_for_exit = Arc::clone(&app_state);
    let result = eframe::run_native(
        "DESKONTROLLED STAGES",
        native_options,
        Box::new(move |cc| Ok(Box::new(ui::app::EscenaDmxApp::new(cc, Arc::clone(&app_state), handle)))),
    );

    // Ensure pending state flushes cleanly on exit
    rt.block_on(async {
        app_for_exit.flush_persist_if_dirty().await;
    });

    result
}
