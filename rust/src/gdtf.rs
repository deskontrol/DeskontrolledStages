use crate::state::AppState;
use crate::types::{
    now_ms, GdtfChannelFunction, GdtfDmxChannel, GdtfDmxMode, GdtfFixtureDefinition,
    GdtfLogicalChannel, GdtfPhysical, GdtfShareItem,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Cursor, Read};
use uuid::Uuid;
use zip::ZipArchive;

pub const GDTF_SHARE_BASE: &str = "https://gdtf-share.com/apis/public";
pub const GDTF_MAX_DOWNLOAD_BYTES: usize = 12 * 1024 * 1024;

fn extract_cookie_header(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let cookies: Vec<String> = headers
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .map(|s| s.to_string())
        .collect();
    if cookies.is_empty() {
        None
    } else {
        Some(cookies.join("; "))
    }
}

pub async fn login_gdtf_share(app: &AppState, user: &str, password: &str) -> Result<(), String> {
    let res = app
        .http_client
        .post(format!("{GDTF_SHARE_BASE}/login.php"))
        .json(&serde_json::json!({"user": user, "password": password}))
        .send()
        .await
        .map_err(|_| "No se pudo conectar con gdtf-share.com.".to_string())?;

    if !res.status().is_success() {
        let code = res.status().as_u16();
        return Err(if code == 401 {
            "Usuario o contraseña incorrectos en GDTF Share.".to_string()
        } else {
            format!("Error de GDTF Share ({code}).")
        });
    }

    let cookie = extract_cookie_header(res.headers())
        .ok_or_else(|| "GDTF Share no devolvió cookie de sesión.".to_string())?;

    let mut session = app.gdtf_session.write().await;
    session.cookie = Some(cookie);
    session.username = Some(user.to_string());
    session.cached_at = 0;
    Ok(())
}

pub async fn fetch_gdtf_share_list(app: &AppState) -> Result<Vec<GdtfShareItem>, String> {
    let (cookie, cached, cached_at) = {
        let s = app.gdtf_session.read().await;
        (s.cookie.clone(), s.cached_list.clone(), s.cached_at)
    };
    let Some(cookie) = cookie else {
        return Err("Inicia sesión en GDTF Share para buscar en el catálogo online.".to_string());
    };
    let now = now_ms();
    if !cached.is_empty() && now - cached_at < 10 * 60 * 1000 {
        return Ok(cached);
    }

    let res = app
        .http_client
        .get(format!("{GDTF_SHARE_BASE}/getList.php"))
        .header(reqwest::header::COOKIE, cookie)
        .send()
        .await
        .map_err(|_| "No se pudo consultar GDTF Share.".to_string())?;

    if res.status().as_u16() == 401 {
        let mut s = app.gdtf_session.write().await;
        s.cookie = None;
        s.username = None;
        return Err("Tu sesión de GDTF Share caducó. Vuelve a iniciar sesión.".to_string());
    }
    if !res.status().is_success() {
        return Err(format!("No se pudo consultar GDTF Share ({}).", res.status().as_u16()));
    }

    #[derive(serde::Deserialize)]
    struct ListResp {
        #[serde(default)]
        list: Vec<GdtfShareItem>,
    }

    let data: ListResp = res
        .json()
        .await
        .map_err(|_| "Respuesta inválida de GDTF Share.".to_string())?;

    let mut s = app.gdtf_session.write().await;
    s.cached_list = data.list.clone();
    s.cached_at = now;
    Ok(data.list)
}

pub async fn download_and_parse_gdtf(app: &AppState, rid: i64) -> Result<GdtfFixtureDefinition, String> {
    let cookie = app
        .gdtf_session
        .read()
        .await
        .cookie
        .clone()
        .ok_or_else(|| "Inicia sesión en GDTF Share primero.".to_string())?;

    let res = app
        .http_client
        .get(format!("{GDTF_SHARE_BASE}/downloadFile.php?rid={rid}"))
        .header(reqwest::header::COOKIE, cookie)
        .send()
        .await
        .map_err(|_| "Error descargando archivo GDTF.".to_string())?;

    if !res.status().is_success() {
        return Err(format!("No se pudo descargar el fixture ({}).", res.status().as_u16()));
    }

    let bytes = res
        .bytes()
        .await
        .map_err(|_| "No se pudo leer el archivo GDTF.".to_string())?;
    if bytes.len() > GDTF_MAX_DOWNLOAD_BYTES {
        return Err("El archivo GDTF supera el límite máximo (12 MB).".to_string());
    }

    parse_gdtf_archive(&bytes, "gdtf-share")
}

fn parse_dmx_value(s: &str) -> u8 {
    let head = s.split('/').next().unwrap_or("0").trim();
    head.parse::<f64>().unwrap_or(0.0).round().clamp(0.0, 255.0) as u8
}

/// Native Rust parser for `.gdtf` archives (ZIP containing `description.xml`).
pub fn parse_gdtf_archive(bytes: &[u8], source: &str) -> Result<GdtfFixtureDefinition, String> {
    let cursor = Cursor::new(bytes);
    let mut archive =
        ZipArchive::new(cursor).map_err(|e| format!("Archivo GDTF ZIP inválido: {e}"))?;

    let mut xml = String::new();
    let mut found = false;
    for i in 0..archive.len() {
        if let Ok(mut file) = archive.by_index(i) {
            if file.name().eq_ignore_ascii_case("description.xml") {
                file.read_to_string(&mut xml)
                    .map_err(|e| format!("Error leyendo description.xml: {e}"))?;
                found = true;
                break;
            }
        }
    }
    if !found {
        return Err("El archivo GDTF no contiene description.xml.".to_string());
    }

    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(true);

    let mut fixture_name = "Fixture GDTF".to_string();
    let mut short_name = "GDTF".to_string();
    let mut manufacturer = "Desconocido".to_string();
    let mut description = String::new();
    let mut fixture_type_id = Uuid::new_v4().to_string();
    let mut gdtf_version = "1.2".to_string();

    let mut modes: Vec<GdtfDmxMode> = Vec::new();
    let mut current_mode: Option<GdtfDmxMode> = None;
    let mut current_ch: Option<GdtfDmxChannel> = None;
    let mut current_lc: Option<GdtfLogicalChannel> = None;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let get_attr = |k: &str| -> Option<String> {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == k.as_bytes())
                        .and_then(|a| a.unescape_value().ok().map(|v| v.to_string()))
                };

                match tag.as_str() {
                    "GDTF" => {
                        if let Some(v) = get_attr("DataVersion") {
                            gdtf_version = v;
                        }
                    }
                    "FixtureType" => {
                        if let Some(v) = get_attr("Name") {
                            fixture_name = v;
                        }
                        if let Some(v) = get_attr("ShortName") {
                            short_name = v;
                        }
                        if let Some(v) = get_attr("Manufacturer") {
                            manufacturer = v;
                        }
                        if let Some(v) = get_attr("Description") {
                            description = v;
                        }
                        if let Some(v) = get_attr("FixtureTypeID") {
                            fixture_type_id = v;
                        }
                    }
                    "DMXMode" => {
                        let name = get_attr("Name").unwrap_or_else(|| "Modo DMX".to_string());
                        current_mode = Some(GdtfDmxMode {
                            id: format!("mode-{}", &Uuid::new_v4().to_string()[..8]),
                            name,
                            description: get_attr("Description"),
                            channels: Vec::new(),
                        });
                    }
                    "DMXChannel" => {
                        let offsets: Vec<u16> = get_attr("Offset")
                            .unwrap_or_default()
                            .split(',')
                            .filter_map(|p| p.trim().parse::<u16>().ok())
                            .collect();
                        if let Some(&first_offset) = offsets.first() {
                            current_ch = Some(GdtfDmxChannel {
                                id: format!("ch-{first_offset}"),
                                offset: first_offset,
                                fine_offset: offsets.get(1).copied(),
                                ultra_offset: offsets.get(2).copied(),
                                name: format!("CH {first_offset}"),
                                geometry: get_attr("Geometry").unwrap_or_else(|| "Beam".to_string()),
                                default_value: get_attr("Default")
                                    .as_deref()
                                    .map(parse_dmx_value)
                                    .unwrap_or(0),
                                highlight_value: get_attr("Highlight")
                                    .as_deref()
                                    .map(parse_dmx_value)
                                    .unwrap_or(0),
                                logical_channels: Vec::new(),
                            });
                        }
                    }
                    "LogicalChannel" => {
                        let attr = get_attr("Attribute").unwrap_or_else(|| "NoFeature".to_string());
                        if let Some(ref mut ch) = current_ch {
                            if ch.name.starts_with("CH ") {
                                ch.name = attr.clone();
                            }
                        }
                        current_lc = Some(GdtfLogicalChannel {
                            id: format!("lc-{}", &Uuid::new_v4().to_string()[..6]),
                            attribute: attr,
                            snap: get_attr("Snap"),
                            master: get_attr("Master"),
                            mib_fade: None,
                            channel_functions: Vec::new(),
                        });
                    }
                    "ChannelFunction" => {
                        let attr = get_attr("Attribute").unwrap_or_else(|| "NoFeature".to_string());
                        let name = get_attr("Name").unwrap_or_else(|| attr.clone());
                        let dmx_from = get_attr("DMXFrom")
                            .as_deref()
                            .map(parse_dmx_value)
                            .unwrap_or(0);
                        let p_from = get_attr("PhysicalFrom")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0.0);
                        let p_to = get_attr("PhysicalTo")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1.0);
                        if let Some(ref mut lc) = current_lc {
                            lc.channel_functions.push(GdtfChannelFunction {
                                id: format!("cf-{}", &Uuid::new_v4().to_string()[..6]),
                                name,
                                attribute: attr,
                                dmx_from,
                                dmx_to: 255,
                                physical_from: p_from,
                                physical_to: p_to,
                                wheel_name: get_attr("Wheel"),
                                channel_sets: Vec::new(),
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "LogicalChannel" => {
                        if let (Some(lc), Some(ref mut ch)) = (current_lc.take(), current_ch.as_mut()) {
                            ch.logical_channels.push(lc);
                        }
                    }
                    "DMXChannel" => {
                        if let (Some(ch), Some(ref mut m)) = (current_ch.take(), current_mode.as_mut()) {
                            m.channels.push(ch);
                        }
                    }
                    "DMXMode" => {
                        if let Some(mut m) = current_mode.take() {
                            m.channels.sort_by_key(|c| c.offset);
                            modes.push(m);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Error parseando XML GDTF: {e}")),
            _ => {}
        }
        buf.clear();
    }

    let now = now_ms();
    Ok(GdtfFixtureDefinition {
        id: format!("gdtf-{}", &Uuid::new_v4().to_string()[..8]),
        fixture_type_id,
        name: fixture_name,
        short_name,
        manufacturer,
        description,
        category: "other".to_string(),
        source: source.to_string(),
        revision: Some("1.0".to_string()),
        gdtf_version,
        physical: GdtfPhysical::default(),
        wheels: Vec::new(),
        modes,
        created_at: now,
        updated_at: now,
    })
}
