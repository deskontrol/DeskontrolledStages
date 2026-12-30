use crate::types::*;
use std::collections::HashMap;

pub fn wolfmix_default_palette() -> Vec<String> {
    vec![
        "#FF9824".to_string(),
        "#FFF6EA".to_string(),
        "#1C70FF".to_string(),
        "#E11D48".to_string(),
    ]
}

fn make_simple_channel(
    offset: u16,
    name: &str,
    attribute: &str,
    default_value: u8,
    highlight_value: u8,
    geometry: &str,
) -> GdtfDmxChannel {
    GdtfDmxChannel {
        id: format!("ch-{}-{}", offset, attribute.to_lowercase()),
        offset,
        fine_offset: None,
        ultra_offset: None,
        name: name.to_string(),
        geometry: geometry.to_string(),
        default_value,
        highlight_value,
        logical_channels: vec![GdtfLogicalChannel {
            id: format!("lc-{}-{}", offset, attribute.to_lowercase()),
            attribute: attribute.to_string(),
            snap: Some("No".to_string()),
            master: Some(if attribute == "Dimmer" { "Grand" } else { "None" }.to_string()),
            mib_fade: None,
            channel_functions: vec![GdtfChannelFunction {
                id: format!("cf-{}-{}", offset, attribute.to_lowercase()),
                name: name.to_string(),
                attribute: attribute.to_string(),
                dmx_from: 0,
                dmx_to: 255,
                physical_from: 0.0,
                physical_to: 1.0,
                wheel_name: None,
                channel_sets: Vec::new(),
            }],
        }],
    }
}

pub fn builtin_fixture_library() -> Vec<GdtfFixtureDefinition> {
    vec![
        GdtfFixtureDefinition {
            id: "gdtf-par-led-8ch".to_string(),
            fixture_type_id: "a1000000-0000-4000-8000-000000000001".to_string(),
            name: "PAR LED RGB+UV 8CH".to_string(),
            short_name: "PAR 8CH".to_string(),
            manufacturer: "EscenaDMX Genérico".to_string(),
            description: "Foco PAR LED de teatro con dimmer maestro, mezcla RGB+UV, estrobo y macros.".to_string(),
            category: "par".to_string(),
            source: "builtin".to_string(),
            revision: Some("1.0".to_string()),
            gdtf_version: "1.2".to_string(),
            physical: GdtfPhysical {
                weight_kg: 3.2,
                power_w: 180.0,
                luminous_flux_lm: 5800.0,
                width_mm: 245.0,
                height_mm: 255.0,
                depth_mm: 185.0,
                beam_angle_deg: 28.0,
                pan_range_deg: 0.0,
                tilt_range_deg: 0.0,
            },
            wheels: Vec::new(),
            modes: vec![GdtfDmxMode {
                id: "mode-8ch".to_string(),
                name: "8 Canales (Teatro)".to_string(),
                description: Some("Dimmer, R, G, B, UV, Shutter, Macro Color, Macro Speed".to_string()),
                channels: vec![
                    make_simple_channel(1, "Dimmer", "Dimmer", 0, 255, "Beam"),
                    make_simple_channel(2, "Rojo", "ColorAdd_R", 0, 255, "Beam"),
                    make_simple_channel(3, "Verde", "ColorAdd_G", 0, 255, "Beam"),
                    make_simple_channel(4, "Azul", "ColorAdd_B", 0, 255, "Beam"),
                    make_simple_channel(5, "UV", "ColorAdd_UV", 0, 0, "Beam"),
                    make_simple_channel(6, "Shutter / Estrobo", "Shutter1Strobe", 0, 0, "Beam"),
                    make_simple_channel(7, "Macro Color", "ColorMacro1", 0, 0, "Beam"),
                    make_simple_channel(8, "Macro Speed", "ColorMacro1Rate", 0, 0, "Beam"),
                ],
            }],
            created_at: 1_700_000_000_000,
            updated_at: 1_700_000_000_000,
        },
        GdtfFixtureDefinition {
            id: "gdtf-moving-head-spot".to_string(),
            fixture_type_id: "a1000000-0000-4000-8000-000000000002".to_string(),
            name: "Moving Head Spot 12CH".to_string(),
            short_name: "SPOT 12CH".to_string(),
            manufacturer: "EscenaDMX Genérico".to_string(),
            description: "Cabeza móvil Spot con Pan/Tilt, Dimmer, RGB, Shutter, Zoom, Iris, Frost, Gobo y Prisma.".to_string(),
            category: "spot".to_string(),
            source: "builtin".to_string(),
            revision: Some("1.0".to_string()),
            gdtf_version: "1.2".to_string(),
            physical: GdtfPhysical {
                weight_kg: 11.5,
                power_w: 320.0,
                luminous_flux_lm: 12000.0,
                width_mm: 320.0,
                height_mm: 480.0,
                depth_mm: 240.0,
                beam_angle_deg: 16.0,
                pan_range_deg: 540.0,
                tilt_range_deg: 270.0,
            },
            wheels: Vec::new(),
            modes: vec![GdtfDmxMode {
                id: "mode-12ch".to_string(),
                name: "12 Canales (Standard)".to_string(),
                description: Some("Pan, Tilt, Dimmer, R, G, B, Shutter, Zoom, Iris, Frost, Gobo, Prism".to_string()),
                channels: vec![
                    make_simple_channel(1, "Pan", "Pan", 128, 128, "Yoke"),
                    make_simple_channel(2, "Tilt", "Tilt", 128, 128, "Head"),
                    make_simple_channel(3, "Dimmer", "Dimmer", 0, 255, "Beam"),
                    make_simple_channel(4, "Rojo", "ColorAdd_R", 0, 255, "Beam"),
                    make_simple_channel(5, "Verde", "ColorAdd_G", 0, 255, "Beam"),
                    make_simple_channel(6, "Azul", "ColorAdd_B", 0, 255, "Beam"),
                    make_simple_channel(7, "Shutter", "Shutter1Strobe", 0, 0, "Beam"),
                    make_simple_channel(8, "Zoom", "Zoom", 128, 128, "Beam"),
                    make_simple_channel(9, "Iris", "Iris", 255, 255, "Beam"),
                    make_simple_channel(10, "Frost", "Frost1", 0, 0, "Beam"),
                    make_simple_channel(11, "Gobo 1", "Gobo1Pos", 0, 0, "Beam"),
                    make_simple_channel(12, "Prisma", "Prism1Pos", 0, 0, "Beam"),
                ],
            }],
            created_at: 1_700_000_000_000,
            updated_at: 1_700_000_000_000,
        },
    ]
}

pub fn default_fixtures() -> Vec<FixtureConfig> {
    vec![
        FixtureConfig {
            id: "par-1".to_string(),
            number: 1,
            name: "PAR 1 · Izq. Interior".to_string(),
            short_name: "PAR 1".to_string(),
            zone_label: "Izquierda · Interior".to_string(),
            position: "left-inner".to_string(),
            start_address: 1,
            universe: Some(0),
            fixture_def_id: Some("gdtf-par-led-8ch".to_string()),
            mode_id: Some("mode-8ch".to_string()),
            stage_pos: None,
        },
        FixtureConfig {
            id: "par-2".to_string(),
            number: 2,
            name: "PAR 2 · Izq. Lateral".to_string(),
            short_name: "PAR 2".to_string(),
            zone_label: "Izquierda · Lateral".to_string(),
            position: "left-lateral".to_string(),
            start_address: 9,
            universe: Some(0),
            fixture_def_id: Some("gdtf-par-led-8ch".to_string()),
            mode_id: Some("mode-8ch".to_string()),
            stage_pos: None,
        },
        FixtureConfig {
            id: "par-3".to_string(),
            number: 3,
            name: "PAR 3 · Der. Interior".to_string(),
            short_name: "PAR 3".to_string(),
            zone_label: "Derecha · Interior".to_string(),
            position: "right-inner".to_string(),
            start_address: 17,
            universe: Some(0),
            fixture_def_id: Some("gdtf-par-led-8ch".to_string()),
            mode_id: Some("mode-8ch".to_string()),
            stage_pos: None,
        },
        FixtureConfig {
            id: "par-4".to_string(),
            number: 4,
            name: "PAR 4 · Der. Lateral".to_string(),
            short_name: "PAR 4".to_string(),
            zone_label: "Derecha · Lateral".to_string(),
            position: "right-lateral".to_string(),
            start_address: 25,
            universe: Some(0),
            fixture_def_id: Some("gdtf-par-led-8ch".to_string()),
            mode_id: Some("mode-8ch".to_string()),
            stage_pos: None,
        },
    ]
}

fn fv(dim: u8, r: u8, g: u8, b: u8, uv: u8) -> FixtureValues {
    FixtureValues {
        dim,
        r,
        g,
        b,
        uv,
        shutter: 0,
        macro_color: 0,
        macro_speed: 0,
        raw: None,
    }
}

fn neutral_white(dim: u8) -> FixtureValues {
    fv(dim, 255, 246, 234, 0)
}
fn warm_white(dim: u8) -> FixtureValues {
    fv(dim, 255, 196, 120, 0)
}
fn amber(dim: u8) -> FixtureValues {
    fv(dim, 255, 152, 36, 0)
}
fn deep_amber(dim: u8) -> FixtureValues {
    fv(dim, 255, 118, 18, 0)
}
fn ice_blue(dim: u8) -> FixtureValues {
    fv(dim, 105, 185, 255, 25)
}
fn stage_blue(dim: u8) -> FixtureValues {
    fv(dim, 28, 112, 255, 55)
}
fn night_blue(dim: u8) -> FixtureValues {
    fv(dim, 14, 56, 210, 130)
}

fn map4(
    p1: FixtureValues,
    p2: FixtureValues,
    p3: FixtureValues,
    p4: FixtureValues,
) -> HashMap<String, FixtureValues> {
    let mut m = HashMap::new();
    m.insert("par-1".to_string(), p1);
    m.insert("par-2".to_string(), p2);
    m.insert("par-3".to_string(), p3);
    m.insert("par-4".to_string(), p4);
    m
}

pub fn default_scenes() -> Vec<ScenePreset> {
    vec![
        ScenePreset {
            id: "scene-blanco-general".to_string(),
            name: "Blanco General".to_string(),
            subtitle: "4 focos · Blanco neutro completo".to_string(),
            tone: "white".to_string(),
            shortcut: Some("1".to_string()),
            fade_ms: Some(1500),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                neutral_white(255),
                neutral_white(230),
                neutral_white(255),
                neutral_white(230),
            ),
        },
        ScenePreset {
            id: "scene-calido-ambar".to_string(),
            name: "Cálido Ámbar".to_string(),
            subtitle: "4 focos · Blanco cálido teatral".to_string(),
            tone: "amber".to_string(),
            shortcut: Some("2".to_string()),
            fade_ms: Some(2000),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(warm_white(250), amber(215), warm_white(250), amber(215)),
        },
        ScenePreset {
            id: "scene-noche-azulada".to_string(),
            name: "Noche Azulada".to_string(),
            subtitle: "4 focos · Baño frío con toque UV".to_string(),
            tone: "blue".to_string(),
            shortcut: Some("3".to_string()),
            fade_ms: Some(2500),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                stage_blue(200),
                night_blue(235),
                stage_blue(200),
                night_blue(235),
            ),
        },
        ScenePreset {
            id: "scene-ambar-azul".to_string(),
            name: "Ámbar Int. / Azul Lat.".to_string(),
            subtitle: "Centro cálido · Laterales fríos".to_string(),
            tone: "mixed".to_string(),
            shortcut: Some("4".to_string()),
            fade_ms: Some(1500),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(amber(245), stage_blue(220), amber(245), stage_blue(220)),
        },
        ScenePreset {
            id: "scene-blanco-ambar".to_string(),
            name: "Blanco Int. / Ámbar Lat.".to_string(),
            subtitle: "Centro limpio · Contraluz cálido".to_string(),
            tone: "amber".to_string(),
            shortcut: Some("5".to_string()),
            fade_ms: Some(1500),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                neutral_white(245),
                deep_amber(210),
                neutral_white(245),
                deep_amber(210),
            ),
        },
        ScenePreset {
            id: "scene-solo-centro".to_string(),
            name: "Solo Centro Cálido".to_string(),
            subtitle: "PAR 1 y 3 activos · Monólogo".to_string(),
            tone: "amber".to_string(),
            shortcut: Some("6".to_string()),
            fade_ms: Some(1000),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                warm_white(255),
                FixtureValues::off(),
                warm_white(255),
                FixtureValues::off(),
            ),
        },
        ScenePreset {
            id: "scene-laterales-frios".to_string(),
            name: "Laterales Fríos".to_string(),
            subtitle: "PAR 2 y 4 activos · Silueta lateral".to_string(),
            tone: "blue".to_string(),
            shortcut: Some("7".to_string()),
            fade_ms: Some(1000),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                FixtureValues::off(),
                ice_blue(245),
                FixtureValues::off(),
                ice_blue(245),
            ),
        },
        ScenePreset {
            id: "scene-penumbra".to_string(),
            name: "Penumbra Transición".to_string(),
            subtitle: "Ambiente bajo · Cambio de acto".to_string(),
            tone: "uv".to_string(),
            shortcut: Some("8".to_string()),
            fade_ms: Some(3000),
            is_custom: None,
            scene_kind: None,
            scope: None,
            fx_snapshot: None,
            values: map4(
                night_blue(75),
                night_blue(110),
                night_blue(75),
                night_blue(110),
            ),
        },
    ]
}

fn preset_fx(
    id: &str,
    name: &str,
    subtitle: &str,
    category: &str,
    fx_type: &str,
    waveform: &str,
    speed: f64,
    size: f64,
    phase_spread: f64,
    direction: &str,
    rack: &str,
    algorithm: &str,
    speed_mode: &str,
    bpm_div: f64,
    fade: f64,
    flick: f64,
    palette: Option<Vec<&str>>,
) -> FxPreset {
    FxPreset {
        id: id.to_string(),
        name: name.to_string(),
        subtitle: subtitle.to_string(),
        category: category.to_string(),
        fx_type: fx_type.to_string(),
        waveform: waveform.to_string(),
        speed,
        size,
        phase_spread,
        direction: direction.to_string(),
        color_a: None,
        color_b: None,
        is_custom: None,
        rack: Some(rack.to_string()),
        algorithm: Some(algorithm.to_string()),
        functions: Some(WolfmixFunctions {
            intensity: rack == "beam",
            color: rack == "color",
            position: rack == "move",
            optics: rack == "optics",
        }),
        speed_mode: Some(speed_mode.to_string()),
        speed_pct: Some(35.0),
        bpm_div: Some(bpm_div),
        phase: Some((phase_spread / 360.0) * 100.0),
        order_mode: Some("forward".to_string()),
        fade: Some(fade),
        flick: Some(flick),
        shift: Some(0.0),
        linking: Some("group".to_string()),
        palette: palette.map(|v| v.into_iter().map(String::from).collect()),
        engine_slot: Some(1),
        fan: Some(0.0),
        beam_feature: Some("dimmer".to_string()),
        steps: None,
    }
}

pub fn default_fx_presets() -> Vec<FxPreset> {
    vec![
        preset_fx(
            "fx-dim-wave",
            "Beam Wave (Sin)",
            "Onda senoidal suave estilo Wolfmix",
            "intensidad",
            "dim-wave",
            "sine",
            0.35,
            80.0,
            60.0,
            "forward",
            "beam",
            "wave",
            "bpm",
            2.0,
            100.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-dim-chase",
            "Beam Chaser",
            "Secuencia progresiva de haces",
            "intensidad",
            "dim-chase",
            "triangle",
            1.0,
            100.0,
            90.0,
            "bounce",
            "beam",
            "chaser",
            "bpm",
            1.0,
            45.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-beam-pwm",
            "Beam PWM Pulse",
            "Puerta rítmica cuadrada al BPM",
            "intensidad",
            "dim-strobe",
            "square",
            1.0,
            100.0,
            90.0,
            "forward",
            "beam",
            "pwm",
            "bpm",
            0.5,
            10.0,
            20.0,
            None,
        ),
        preset_fx(
            "fx-dim-candle",
            "Beam Sparkle / Vela",
            "Destellos orgánicos aleatorios",
            "intensidad",
            "dim-candle",
            "random",
            2.2,
            65.0,
            110.0,
            "forward",
            "beam",
            "sparkle",
            "clock",
            0.5,
            55.0,
            25.0,
            None,
        ),
        preset_fx(
            "fx-dim-strobe",
            "Strobe / Flick",
            "Subida suave y caída brusca staccato",
            "intensidad",
            "dim-strobe",
            "square",
            4.5,
            100.0,
            0.0,
            "forward",
            "beam",
            "strobe-flick",
            "clock",
            0.25,
            15.0,
            90.0,
            None,
        ),
        preset_fx(
            "fx-color-amber-blue",
            "Color Chaser (Ámbar/Azul)",
            "Salto o fundido entre colores de la paleta",
            "color",
            "color-amber-blue",
            "sine",
            0.28,
            95.0,
            90.0,
            "forward",
            "color",
            "chaser",
            "bpm",
            2.0,
            70.0,
            0.0,
            Some(vec!["#FF9824", "#1C70FF"]),
        ),
        preset_fx(
            "fx-color-rainbow",
            "Color Rainbow",
            "Espectro cromático continuo estilo Wolfmix",
            "color",
            "color-rainbow",
            "sine",
            0.25,
            100.0,
            75.0,
            "forward",
            "color",
            "rainbow",
            "bpm",
            4.0,
            100.0,
            0.0,
            Some(vec!["#EF4444", "#F59E0B", "#22C55E", "#38BDF8", "#A855F7"]),
        ),
        preset_fx(
            "fx-color-sparkle",
            "Color Sparkle",
            "Destellos de color aleatorios sobre paleta",
            "color",
            "color-warm-pulse",
            "random",
            0.65,
            90.0,
            120.0,
            "forward",
            "color",
            "sparkle",
            "bpm",
            1.0,
            35.0,
            45.0,
            Some(vec!["#FF1E6E", "#00D2FF", "#FFBE0B", "#FFFFFF"]),
        ),
        preset_fx(
            "fx-move-circle",
            "Move Circle",
            "Órbita circular suave Pan/Tilt",
            "movimiento",
            "move-circle",
            "sine",
            0.25,
            65.0,
            90.0,
            "forward",
            "move",
            "circle",
            "bpm",
            4.0,
            100.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-move-ballyhoo",
            "Move Ballyhoo",
            "Cruce en ocho dinámico de directo",
            "movimiento",
            "move-figure8",
            "sine",
            0.35,
            80.0,
            90.0,
            "bounce",
            "move",
            "ballyhoo",
            "bpm",
            2.0,
            95.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-move-figure8",
            "Move Figure 8",
            "Lazo fluido horizontal y vertical",
            "movimiento",
            "move-figure8",
            "sine",
            0.22,
            70.0,
            60.0,
            "forward",
            "move",
            "figure8",
            "bpm",
            4.0,
            100.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-move-pan-sweep",
            "Move Pan Sweep",
            "Barrido horizontal izquierda ↔ derecha",
            "movimiento",
            "move-pan-sweep",
            "sine",
            0.32,
            75.0,
            45.0,
            "bounce",
            "move",
            "pan-sweep",
            "bpm",
            2.0,
            90.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-move-tilt-wave",
            "Move Tilt Wave",
            "Ola vertical escenario / público",
            "movimiento",
            "move-tilt-wave",
            "sine",
            0.35,
            60.0,
            90.0,
            "forward",
            "move",
            "tilt-wave",
            "bpm",
            2.0,
            95.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-other-zoom",
            "Zoom Breath",
            "Apertura y cierre suave del haz",
            "otros",
            "other-zoom-breath",
            "sine",
            0.35,
            80.0,
            60.0,
            "forward",
            "optics",
            "zoom-breath",
            "bpm",
            4.0,
            100.0,
            0.0,
            None,
        ),
        preset_fx(
            "fx-other-gobo",
            "Gobo / Prisma Spin",
            "Rotación continua de óptica y gobos",
            "otros",
            "other-gobo-spin",
            "saw",
            0.2,
            85.0,
            45.0,
            "forward",
            "optics",
            "gobo-spin",
            "clock",
            4.0,
            100.0,
            0.0,
            None,
        ),
    ]
}

pub fn create_default_cue_lists(scenes: &[ScenePreset]) -> Vec<CueList> {
    let mut cues = Vec::new();
    for (idx, scene) in scenes.iter().take(4).enumerate() {
        cues.push(CueItem {
            id: format!("cue-{}", idx + 1),
            number: (idx + 1) as f64,
            name: scene.name.clone(),
            scene_id: Some(scene.id.clone()),
            scope: None,
            fade_ms: scene.fade_ms.unwrap_or(1500),
            delay_ms: 0,
            trigger: "manual".to_string(),
        });
    }
    vec![CueList {
        id: "cuelist-principal".to_string(),
        name: "Escenario Principal".to_string(),
        mix_mode: "inherit".to_string(),
        level: 100,
        active_cue_index: -1,
        status: "stopped".to_string(),
        activated_at: 0,
        cues,
    }]
}

pub fn create_default_ma3_faders(
    scenes: &[ScenePreset],
    cue_lists: &[CueList],
) -> Vec<Ma3FaderSlot> {
    vec![
        Ma3FaderSlot {
            id: "fader-1".to_string(),
            label: cue_lists
                .first()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "CueList 1".to_string()),
            slot_index: 0,
            target_type: if cue_lists.is_empty() {
                "none"
            } else {
                "cuelist"
            }
            .to_string(),
            target_id: cue_lists.first().map(|c| c.id.clone()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
        Ma3FaderSlot {
            id: "fader-2".to_string(),
            label: scenes
                .first()
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "Escena 1".to_string()),
            slot_index: 1,
            target_type: if scenes.is_empty() { "none" } else { "scene" }.to_string(),
            target_id: scenes.first().map(|s| s.id.clone()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
        Ma3FaderSlot {
            id: "fader-3".to_string(),
            label: scenes
                .get(1)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "Escena 2".to_string()),
            slot_index: 2,
            target_type: if scenes.get(1).is_some() {
                "scene"
            } else {
                "none"
            }
            .to_string(),
            target_id: scenes.get(1).map(|s| s.id.clone()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
        Ma3FaderSlot {
            id: "fader-4".to_string(),
            label: "Color FX".to_string(),
            slot_index: 3,
            target_type: "fx".to_string(),
            target_id: Some("fx-color-rainbow".to_string()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
        Ma3FaderSlot {
            id: "fader-5".to_string(),
            label: "Beam FX".to_string(),
            slot_index: 4,
            target_type: "fx".to_string(),
            target_id: Some("fx-dim-wave".to_string()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
        Ma3FaderSlot {
            id: "fader-6".to_string(),
            label: "Move FX".to_string(),
            slot_index: 5,
            target_type: "fx".to_string(),
            target_id: Some("fx-move-ballyhoo".to_string()),
            cue_id: None,
            level: 0,
            flash: false,
            mix_mode: "inherit".to_string(),
            active: false,
            activated_at: 0,
        },
    ]
}

fn widget(id: &str, t: &str, title: &str, col: i32, row: i32, col_span: i32, row_span: i32) -> WorkspaceWidget {
    WorkspaceWidget {
        id: id.to_string(),
        widget_type: t.to_string(),
        title: title.to_string(),
        col,
        row,
        col_span,
        row_span,
    }
}

pub fn default_workspaces() -> Vec<WorkspaceLayout> {
    vec![
        WorkspaceLayout {
            id: "ws-ma3-wolfmix".to_string(),
            name: "MA3 + Wolfmix".to_string(),
            widgets: vec![
                widget("w-mw-master", "master", "Master & Blackout", 1, 1, 3, 3),
                widget("w-mw-wolfmix", "wolfmix-fx", "Wolfmix FX", 4, 1, 4, 3),
                widget("w-mw-cues", "cue-editor", "Cue Table", 8, 1, 5, 3),
                widget("w-mw-scenes", "scenes", "Escenas", 1, 4, 3, 2),
                widget("w-mw-executors", "executors", "Ejecutores", 4, 4, 6, 2),
                widget("w-mw-fxscenes", "fx-scenes", "Escenas FX", 10, 4, 3, 2),
            ],
        },
        WorkspaceLayout {
            id: "ws-directo".to_string(),
            name: "Directo".to_string(),
            widgets: vec![
                widget("w-dir-scenes", "scenes", "Escenas", 1, 1, 7, 3),
                widget("w-dir-stage", "stage", "Escenario", 8, 1, 5, 3),
                widget("w-dir-fx", "wolfmix-fx", "Wolfmix FX", 1, 4, 5, 2),
                widget("w-dir-exec", "executors", "Ejecutores", 6, 4, 4, 2),
                widget("w-dir-master", "master", "Master", 10, 4, 3, 2),
            ],
        },
        WorkspaceLayout {
            id: "ws-programacion".to_string(),
            name: "Programación".to_string(),
            widgets: vec![
                widget("w-prog-stage", "stage", "Escenario", 1, 1, 6, 3),
                widget("w-prog-patch", "patch", "Focos / Patch", 7, 1, 6, 3),
                widget("w-prog-dimmers", "dimmers", "Dimmers", 1, 4, 5, 2),
                widget("w-prog-dmx", "dmx", "Monitor DMX", 6, 4, 5, 2),
                widget("w-prog-swatches", "swatches", "Colores", 11, 4, 2, 2),
            ],
        },
        WorkspaceLayout {
            id: "ws-compacta".to_string(),
            name: "Vista Compacta".to_string(),
            widgets: vec![
                widget("w-cmp-master", "master", "Master", 1, 1, 3, 3),
                widget("w-cmp-cues", "cue-editor", "Cue Table", 4, 1, 5, 3),
                widget("w-cmp-stage", "stage", "Escenario", 9, 1, 4, 3),
                widget("w-cmp-pscenes", "param-scenes", "Escenas por parámetro", 1, 4, 8, 2),
                widget("w-cmp-mix", "mix-control", "Mezcla & Tempo", 9, 4, 4, 2),
            ],
        },
    ]
}

pub fn default_shared_state() -> SharedConsoleState {
    let scenes = default_scenes();
    let cue_lists = create_default_cue_lists(&scenes);
    let ma3_faders = create_default_ma3_faders(&scenes, &cue_lists);
    let workspaces = default_workspaces();
    let first_scene = scenes.first().cloned();
    let live_values = first_scene
        .as_ref()
        .map(|s| s.values.clone())
        .unwrap_or_default();

    SharedConsoleState {
        fixtures: Some(default_fixtures()),
        fixture_library: Some(builtin_fixture_library()),
        active_cue_list_id: cue_lists.first().map(|c| c.id.clone()),
        active_workspace_id: workspaces.first().map(|w| w.id.clone()),
        active_scene_id: first_scene.map(|s| s.id),
        scenes: Some(scenes),
        fx_presets: Some(default_fx_presets()),
        active_fx: Some(ActiveFxState::default()),
        fx_instances: Some(Vec::new()),
        cue_lists: Some(cue_lists),
        ma3_faders: Some(ma3_faders),
        mix_mode: Some("htp-dim-ltp-rest".to_string()),
        global_bpm: Some(120.0),
        bpm_epoch_ms: Some(now_ms()),
        color_fx_palette: Some(wolfmix_default_palette()),
        workspaces: Some(workspaces),
        active_project_id: None,
        active_project_name: Some("Proyecto principal".to_string()),
        active_project_description: Some("Escenas y configuración inicial".to_string()),
        project_dirty: Some(false),
        fade_ms: Some(1500),
        master_dimmer: Some(100),
        blackout: Some(false),
        live_values: Some(live_values),
        stage_placement: Some("bottom".to_string()),
        stage_minimized: Some(false),
        revision: 0,
        updated_by: None,
    }
}
