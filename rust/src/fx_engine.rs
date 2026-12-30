use crate::defaults::wolfmix_default_palette;
use crate::types::{
    clamp_01, clamp_byte_f64, now_ms, FixtureConfig, FixtureValues, FxInstance, FxPreset,
    GdtfFixtureDefinition, WolfmixFunctions,
};
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct FxClockOptions {
    pub global_bpm: f64,
    pub bpm_epoch_ms: i64,
    pub audio_beat_count: u64,
    pub audio_last_beat_at: i64,
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn hash01(seed: f64) -> f64 {
    let x = (seed * 127.1 + 311.7).sin() * 43758.5453123;
    x - x.floor()
}

fn hex_to_rgb(hex: Option<&str>, fallback: [u8; 3]) -> [u8; 3] {
    let Some(s) = hex else {
        return fallback;
    };
    let clean = s.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&clean[0..2], 16) else {
        return fallback;
    };
    let Ok(g) = u8::from_str_radix(&clean[2..4], 16) else {
        return fallback;
    };
    let Ok(b) = u8::from_str_radix(&clean[4..6], 16) else {
        return fallback;
    };
    [r, g, b]
}

fn hsl_to_rgb(h_deg: f64, s: f64, l: f64) -> [u8; 3] {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        clamp_byte_f64((r + m) * 255.0),
        clamp_byte_f64((g + m) * 255.0),
        clamp_byte_f64((b + m) * 255.0),
    ]
}

pub fn infer_wolfmix_rack(fx: &FxInstance) -> &str {
    if let Some(ref rack) = fx.rack {
        return rack.as_str();
    }
    if fx.category == "color" || fx.fx_type.starts_with("color-") {
        "color"
    } else if fx.category == "movimiento" || fx.fx_type.starts_with("move-") {
        "move"
    } else if fx.category == "otros" || fx.fx_type.starts_with("other-") {
        "optics"
    } else {
        "beam"
    }
}

pub fn infer_wolfmix_algorithm(fx: &FxInstance) -> &str {
    if let Some(ref algo) = fx.algorithm {
        return algo.as_str();
    }
    match fx.fx_type.as_str() {
        "dim-wave" | "color-warm-pulse" => "wave",
        "dim-chase" | "color-amber-blue" => "chaser",
        "dim-candle" => "sparkle",
        "dim-strobe" => "strobe-flick",
        "color-rainbow" => "rainbow",
        "move-circle" => "circle",
        "move-figure8" => "figure8",
        "move-pan-sweep" => "pan-sweep",
        "move-tilt-wave" => "tilt-wave",
        "other-zoom-breath" => "zoom-breath",
        "other-gobo-spin" => "gobo-spin",
        _ => "wave",
    }
}

pub fn infer_wolfmix_functions(fx: &FxInstance) -> WolfmixFunctions {
    if let Some(ref fns) = fx.functions {
        return fns.clone();
    }
    let rack = infer_wolfmix_rack(fx);
    WolfmixFunctions {
        intensity: rack == "beam",
        color: rack == "color",
        position: rack == "move",
        optics: rack == "optics",
    }
}

pub fn infer_wolfmix_order(fx: &FxInstance) -> &str {
    if let Some(ref ord) = fx.order_mode {
        return ord.as_str();
    }
    match fx.direction.as_str() {
        "reverse" => "reverse",
        "bounce" => "symmetric",
        _ => "forward",
    }
}

pub fn speed_pct_to_hz(speed_pct: f64) -> f64 {
    let s = speed_pct.clamp(0.0, 100.0) / 100.0;
    0.05 * 120.0_f64.powf(s)
}

fn compute_linking_position(
    fixture: &FixtureConfig,
    idx: usize,
    targets: &[FixtureConfig],
    linking: &str,
) -> (usize, usize, f64) {
    if linking == "none" || targets.len() <= 1 {
        return (idx, targets.len().max(1), 1.0);
    }
    if linking == "fixture" {
        let key = fixture
            .fixture_def_id
            .as_deref()
            .unwrap_or(&fixture.short_name);
        let same: Vec<&FixtureConfig> = targets
            .iter()
            .filter(|t| t.fixture_def_id.as_deref().unwrap_or(&t.short_name) == key)
            .collect();
        let pos = same.iter().position(|t| t.id == fixture.id).unwrap_or(0);
        return (pos, same.len().max(1), (key.len() + 1) as f64);
    }
    let zone_key = if fixture.zone_label.is_empty() {
        "general"
    } else {
        fixture.zone_label.as_str()
    };
    let same_zone: Vec<&FixtureConfig> = targets
        .iter()
        .filter(|t| {
            let z = if t.zone_label.is_empty() {
                "general"
            } else {
                t.zone_label.as_str()
            };
            z == zone_key
        })
        .collect();
    let pos = same_zone
        .iter()
        .position(|t| t.id == fixture.id)
        .unwrap_or(0);
    (pos, same_zone.len().max(1), (zone_key.len() + 3) as f64)
}

fn compute_order_index(raw_idx: usize, count: usize, order_mode: &str, seed: f64) -> f64 {
    if count <= 1 {
        return 0.0;
    }
    let center = (count - 1) as f64 / 2.0;
    let r = raw_idx as f64;
    match order_mode {
        "reverse" => (count - 1 - raw_idx) as f64,
        "symmetric" => (center - (r - center).abs()) * 2.0,
        "symmetric-out" => (r - center).abs() * 2.0,
        "odd-even" => {
            if raw_idx % 2 == 0 {
                0.0
            } else {
                count as f64 / 2.0
            }
        }
        "random" => (hash01(r * 3.17 + seed * 7.31) * count as f64).floor(),
        _ => r,
    }
}

pub fn compute_fx_cycle_position(fx: &FxInstance, now_ms_val: i64, opts: FxClockOptions) -> f64 {
    let mode = fx.speed_mode.as_deref().unwrap_or("clock");
    let shift01 = fx.shift.unwrap_or(0.0) / 100.0;

    if mode == "audio" {
        let div = fx.bpm_div.unwrap_or(1.0).max(0.125);
        let since_beat_sec = ((now_ms_val - opts.audio_last_beat_at) as f64 / 1000.0).clamp(0.0, 0.6);
        let micro_fade = fx
            .fade
            .map(|f| (f / 100.0) * since_beat_sec * 1.4)
            .unwrap_or(0.0);
        return (opts.audio_beat_count as f64 + micro_fade.min(0.85)) / div + shift01;
    }

    if mode == "bpm" {
        let bpm = opts.global_bpm.clamp(40.0, 240.0);
        let div = fx.bpm_div.unwrap_or(1.0).max(0.125);
        let elapsed_beats = ((now_ms_val - opts.bpm_epoch_ms).max(0) as f64 / 1000.0) * (bpm / 60.0);
        return elapsed_beats / div + shift01;
    }

    let hz = fx
        .speed_pct
        .map(speed_pct_to_hz)
        .unwrap_or_else(|| fx.speed.max(0.05));
    let elapsed_sec = (now_ms_val - fx.started_at).max(0) as f64 / 1000.0;
    elapsed_sec * hz + shift01
}

fn apply_wolfmix_fade_and_flick(p01: f64, fade_pct: f64, flick_pct: f64, steps: usize) -> f64 {
    let p = ((p01 % 1.0) + 1.0) % 1.0;
    let fade = clamp_01(fade_pct / 100.0);
    let flick = clamp_01(flick_pct / 100.0);
    let st = steps.max(1) as f64;

    let scaled = p * st;
    let step_idx = scaled.floor();
    let frac = scaled - step_idx;

    let mut shaped_frac = frac;
    if fade < 0.99 {
        let edge = fade.max(0.001);
        shaped_frac = if frac < 1.0 - edge {
            0.0
        } else {
            (frac - (1.0 - edge)) / edge
        };
        shaped_frac = shaped_frac * shaped_frac * (3.0 - 2.0 * shaped_frac);
    }

    let mut out = (step_idx + shaped_frac) / st;
    if flick > 0.01 {
        out *= 1.0 - flick * 0.15;
    }
    ((out % 1.0) + 1.0) % 1.0
}

pub fn sample_wolfmix_beam_envelope(
    algo: &str,
    raw_cycle: f64,
    fade_pct: f64,
    flick_pct: f64,
    waveform: &str,
    seed: f64,
    steps: Option<&[f64]>,
) -> f64 {
    let p = ((raw_cycle % 1.0) + 1.0) % 1.0;
    let fade = clamp_01(fade_pct / 100.0);
    let flick = clamp_01(flick_pct / 100.0);

    if algo == "step" {
        if let Some(st) = steps {
            if st.len() >= 2 {
                let n = st.len().min(16);
                let scaled = p * n as f64;
                let idx_a = (scaled.floor() as usize) % n;
                let idx_b = (idx_a + 1) % n;
                let frac = scaled - scaled.floor();
                let v_a = clamp_01(st[idx_a] / 100.0);
                let v_b = clamp_01(st[idx_b] / 100.0);
                let blend = if fade >= 0.99 {
                    frac
                } else if fade > 0.01 {
                    if frac < 1.0 - fade {
                        0.0
                    } else {
                        (frac - (1.0 - fade)) / fade
                    }
                } else {
                    0.0
                };
                let mut env = lerp(v_a, v_b, blend);
                if flick > 0.01 {
                    let snap = (1.0 - frac).max(0.0).powf(0.7 + flick * 3.0);
                    env = lerp(env, env * snap, flick * 0.85);
                }
                return clamp_01(env);
            }
        }
    }

    let mut env = match algo {
        "chaser" => {
            let tri = if p < 0.5 { 1.0 - p * 2.0 } else { 0.0 };
            let sine = ((1.0 - p) * PI).sin().max(0.0);
            let hard = if p < 0.35 { 1.0 } else { 0.0 };
            lerp(hard, lerp(tri, sine.powf(1.4), 0.6), fade)
        }
        "wolfrider" => {
            let bounce = if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 };
            let bell = (-((bounce - 0.5) * 3.4).powi(2)).exp();
            let sharp = if bounce > 0.38 && bounce < 0.62 {
                1.0
            } else {
                0.08
            };
            lerp(sharp, bell, fade.max(0.2))
        }
        "pwm" => {
            let duty = 0.2 + fade * 0.55;
            if p < duty {
                1.0
            } else if fade > 0.15 && p < duty + 0.08 * fade {
                1.0 - (p - duty) / (0.08 * fade)
            } else {
                0.0
            }
        }
        "step" => {
            if (p * 2.0).floor() == 0.0 {
                1.0
            } else {
                0.0
            }
        }
        "fade" => {
            let ramp = 1.0 - p;
            lerp(if ramp > 0.5 { 1.0 } else { 0.0 }, ramp, fade.max(0.2))
        }
        "strobe-flick" => {
            if p < 0.22 + (1.0 - flick) * 0.25 {
                1.0
            } else {
                0.0
            }
        }
        "sparkle" => {
            let bucket = (raw_cycle * 4.0).floor();
            let r = hash01(bucket * 1.9 + seed * 5.7);
            let frac = ((raw_cycle * 4.0) % 1.0 + 1.0) % 1.0;
            let spike = if r > 0.55 { 1.0 - frac } else { 0.16 };
            lerp(if r > 0.55 { 1.0 } else { 0.1 }, spike, fade)
        }
        _ => match waveform {
            "square" => {
                if p < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            "saw" => p,
            "triangle" => {
                if p < 0.5 {
                    p * 2.0
                } else {
                    (1.0 - p) * 2.0
                }
            }
            "random" => {
                let s = ((raw_cycle * 7.3 + seed * 1.7) * PI).sin() * 0.5
                    + ((raw_cycle * 13.1 + seed * 2.9) * PI).sin() * 0.35;
                clamp_01(s * 0.55 + 0.5)
            }
            _ => {
                let sine = ((p * PI * 2.0).sin() + 1.0) * 0.5;
                lerp(if sine > 0.5 { 1.0 } else { 0.0 }, sine, fade)
            }
        },
    };

    if flick > 0.01 {
        let snap = (1.0 - p).max(0.0).powf(0.7 + flick * 3.0);
        env = lerp(env, env * snap, flick * 0.85);
    }
    clamp_01(env)
}

pub fn sample_wolfmix_move_point(algo: &str, raw_cycle: f64, fade_pct: f64, seed: f64) -> (f64, f64) {
    let p01 = ((raw_cycle % 1.0) + 1.0) % 1.0;
    let sin = (p01 * PI * 2.0).sin();
    let cos = (p01 * PI * 2.0).cos();

    match algo {
        "figure8" => (sin, (p01 * PI * 4.0).sin() * 0.72),
        "ballyhoo" => (
            sin * 0.75 + (p01 * PI * 6.0).sin() * 0.25,
            (p01 * PI * 4.0).cos() * 0.7 + cos * 0.3,
        ),
        "pan-sweep" => (sin, 0.0),
        "tilt-wave" => (0.0, sin),
        "curve" => (
            sin * 0.96,
            (p01 * PI * 2.0).cos() * 0.45 + (p01 * PI * 4.0).sin() * 0.35,
        ),
        "square" => {
            let q = p01 * 4.0;
            if q < 1.0 {
                (lerp(-0.9, 0.9, q), -0.75)
            } else if q < 2.0 {
                (0.9, lerp(-0.75, 0.75, q - 1.0))
            } else if q < 3.0 {
                (lerp(0.9, -0.9, q - 2.0), 0.75)
            } else {
                (-0.9, lerp(0.75, -0.75, q - 3.0))
            }
        }
        "random-move" => {
            let step_a = raw_cycle.floor();
            let frac = ((raw_cycle % 1.0) + 1.0) % 1.0;
            let s_frac = if fade_pct < 20.0 {
                0.0
            } else {
                frac * frac * (3.0 - 2.0 * frac)
            };
            let px1 = hash01(step_a * 3.1 + seed * 1.7) * 2.0 - 1.0;
            let px2 = hash01((step_a + 1.0) * 3.1 + seed * 1.7) * 2.0 - 1.0;
            let ty1 = hash01(step_a * 5.3 + seed * 2.9 + 9.0) * 2.0 - 1.0;
            let ty2 = hash01((step_a + 1.0) * 5.3 + seed * 2.9 + 9.0) * 2.0 - 1.0;
            (lerp(px1, px2, s_frac), lerp(ty1, ty2, s_frac))
        }
        _ => (sin, cos * 0.8),
    }
}

fn sample_palette_rgb(palette: &[String], pos01: f64, fade_pct: f64) -> [u8; 3] {
    let default_pal = wolfmix_default_palette();
    let safe = if palette.is_empty() {
        &default_pal[..]
    } else {
        &palette[..palette.len().min(16)]
    };
    let n = safe.len();
    if n == 1 {
        return hex_to_rgb(Some(&safe[0]), [255, 152, 36]);
    }
    let p = ((pos01 % 1.0) + 1.0) % 1.0;
    let scaled = p * n as f64;
    let idx_a = (scaled.floor() as usize) % n;
    let idx_b = (idx_a + 1) % n;
    let frac = scaled - scaled.floor();
    let fade = clamp_01(fade_pct / 100.0);

    let blend = if fade >= 0.99 {
        frac
    } else if fade > 0.01 {
        if frac < 1.0 - fade {
            0.0
        } else {
            (frac - (1.0 - fade)) / fade
        }
    } else {
        0.0
    };

    let a = hex_to_rgb(Some(&safe[idx_a]), [255, 152, 36]);
    let b = hex_to_rgb(Some(&safe[idx_b]), [28, 112, 255]);
    [
        clamp_byte_f64(lerp(a[0] as f64, b[0] as f64, blend)),
        clamp_byte_f64(lerp(a[1] as f64, b[1] as f64, blend)),
        clamp_byte_f64(lerp(a[2] as f64, b[2] as f64, blend)),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn sample_wolfmix_color_rgb(
    algo: &str,
    palette: &[String],
    raw_cycle: f64,
    fade_pct: f64,
    flick_pct: f64,
    link_index: usize,
    link_count: usize,
    phase_spread01: f64,
    base_cycle: f64,
    seed: f64,
    base_rgb: [u8; 3],
) -> [u8; 3] {
    let default_pal = wolfmix_default_palette();
    let safe = if palette.is_empty() {
        &default_pal[..]
    } else {
        palette
    };
    match algo {
        "rainbow" => {
            let shaped = apply_wolfmix_fade_and_flick(raw_cycle, fade_pct, flick_pct, safe.len().max(3));
            hsl_to_rgb(shaped * 360.0, 0.95, 0.52)
        }
        "light-fever" => {
            let burst = (raw_cycle * 3.0).floor();
            let col_idx = (hash01(burst * 3.7 + seed * 1.9) * safe.len() as f64) as usize % safe.len();
            let base_col = hex_to_rgb(Some(&safe[col_idx]), [255, 80, 180]);
            let frac = ((raw_cycle * 3.0) % 1.0 + 1.0) % 1.0;
            let env = (1.0 - frac).max(0.0).powf(0.8 + (flick_pct / 100.0) * 2.2);
            [
                clamp_byte_f64(base_col[0] as f64 * env),
                clamp_byte_f64(base_col[1] as f64 * env),
                clamp_byte_f64(base_col[2] as f64 * env),
            ]
        }
        "pulse" => {
            let col = sample_palette_rgb(safe, raw_cycle.floor() / safe.len().max(1) as f64, 0.0);
            let frac = ((raw_cycle % 1.0) + 1.0) % 1.0;
            let pulse = (frac * PI).sin().max(0.0).powf(1.0 + (1.0 - fade_pct / 100.0) * 2.5);
            [
                clamp_byte_f64(col[0] as f64 * pulse),
                clamp_byte_f64(col[1] as f64 * pulse),
                clamp_byte_f64(col[2] as f64 * pulse),
            ]
        }
        "step" => sample_palette_rgb(safe, raw_cycle, 0.0),
        "sparkle" => {
            let bucket = (raw_cycle * 2.5).floor();
            let pos = hash01(bucket * 2.3 + seed * 4.7);
            let frac = ((raw_cycle * 2.5) % 1.0 + 1.0) % 1.0;
            let idx = (pos * safe.len() as f64) as usize % safe.len();
            let col = hex_to_rgb(Some(&safe[idx]), [255, 255, 255]);
            let flash = if frac < 0.35 + (1.0 - flick_pct / 100.0) * 0.3 {
                1.0
            } else {
                0.25
            };
            [
                clamp_byte_f64(lerp(base_rgb[0] as f64, col[0] as f64, flash)),
                clamp_byte_f64(lerp(base_rgb[1] as f64, col[1] as f64, flash)),
                clamp_byte_f64(lerp(base_rgb[2] as f64, col[2] as f64, flash)),
            ]
        }
        "gradient" => {
            let fan_pos = (link_index as f64 / link_count.max(1) as f64) * phase_spread01 + base_cycle * 0.25;
            sample_palette_rgb(safe, fan_pos, fade_pct.max(70.0))
        }
        "wave" => {
            let wave_pos = ((raw_cycle * PI * 2.0).sin() + 1.0) * 0.5;
            sample_palette_rgb(safe, wave_pos, fade_pct.max(60.0))
        }
        _ => sample_palette_rgb(safe, raw_cycle, fade_pct),
    }
}

pub fn fx_instance_from_preset(
    preset: &FxPreset,
    order: f64,
    owner_id: Option<String>,
) -> FxInstance {
    let palette = if let Some(ref p) = preset.palette {
        if !p.is_empty() {
            Some(p.iter().take(16).cloned().collect())
        } else {
            None
        }
    } else if let (Some(ref a), Some(ref b)) = (&preset.color_a, &preset.color_b) {
        Some(vec![a.clone(), b.clone()])
    } else {
        None
    };

    FxInstance {
        id: format!("fx-{}-{}", now_ms(), &uuid::Uuid::new_v4().to_string()[..6]),
        name: preset.name.clone(),
        preset_id: Some(preset.id.clone()),
        category: preset.category.clone(),
        fx_type: preset.fx_type.clone(),
        waveform: preset.waveform.clone(),
        speed: preset.speed,
        size: preset.size,
        phase_spread: preset.phase_spread,
        direction: preset.direction.clone(),
        target_ids: Vec::new(),
        enabled: true,
        order,
        started_at: now_ms(),
        color_a: preset.color_a.clone(),
        color_b: preset.color_b.clone(),
        rack: preset.rack.clone(),
        algorithm: preset.algorithm.clone(),
        functions: preset.functions.clone(),
        speed_mode: preset.speed_mode.clone().or_else(|| Some("bpm".to_string())),
        speed_pct: preset.speed_pct.or_else(|| {
            Some(((preset.speed.max(0.05) / 0.05).ln() / 120.0_f64.ln() * 100.0).clamp(5.0, 95.0))
        }),
        bpm_div: preset.bpm_div.or(Some(2.0)),
        phase: preset.phase.or(Some((preset.phase_spread / 360.0) * 100.0)),
        order_mode: preset.order_mode.clone(),
        fade: preset.fade.or(Some(100.0)),
        flick: preset.flick.or(Some(0.0)),
        shift: preset.shift.or(Some(0.0)),
        linking: preset.linking.clone().or_else(|| Some("group".to_string())),
        palette,
        engine_slot: preset.engine_slot.or(Some(1)),
        fan: preset.fan.or(Some(0.0)),
        beam_feature: preset
            .beam_feature
            .clone()
            .or_else(|| Some("dimmer".to_string())),
        steps: preset
            .steps
            .as_ref()
            .map(|s| s.iter().take(16).copied().collect()),
        level: Some(100.0),
        owner_id,
    }
}

fn set_raw_by_attr(
    next: &mut FixtureValues,
    fixture: &FixtureConfig,
    library: &[GdtfFixtureDefinition],
    attr_name: &str,
    val: f64,
) {
    let Some(def) = library
        .iter()
        .find(|d| Some(d.id.as_str()) == fixture.fixture_def_id.as_deref())
    else {
        return;
    };
    let Some(mode) = fixture
        .mode_id
        .as_deref()
        .and_then(|mid| def.modes.iter().find(|m| m.id == mid))
        .or_else(|| def.modes.first())
    else {
        return;
    };
    let clamped = clamp_byte_f64(val);
    for ch in &mode.channels {
        if ch.primary_attribute() == attr_name {
            next.raw.get_or_insert_with(HashMap::new).insert(ch.offset, clamped);
        }
    }
}

fn read_raw_by_attr(
    next: &FixtureValues,
    base: &FixtureValues,
    fixture: &FixtureConfig,
    library: &[GdtfFixtureDefinition],
    attr_name: &str,
    fallback: f64,
) -> f64 {
    let Some(def) = library
        .iter()
        .find(|d| Some(d.id.as_str()) == fixture.fixture_def_id.as_deref())
    else {
        return fallback;
    };
    let Some(mode) = fixture
        .mode_id
        .as_deref()
        .and_then(|mid| def.modes.iter().find(|m| m.id == mid))
        .or_else(|| def.modes.first())
    else {
        return fallback;
    };
    for ch in &mode.channels {
        if ch.primary_attribute() == attr_name {
            return next
                .raw
                .as_ref()
                .and_then(|m| m.get(&ch.offset).copied())
                .or_else(|| base.raw.as_ref().and_then(|m| m.get(&ch.offset).copied()))
                .unwrap_or(ch.default_value) as f64;
        }
    }
    fallback
}

/// Evaluates multiple simultaneous Wolfmix W1 FX layers combined by attribute (LTP per attribute).
pub fn evaluate_fx_instances(
    instances: &[FxInstance],
    now_ms_val: i64,
    fixtures: &[FixtureConfig],
    base_values: &HashMap<String, FixtureValues>,
    library: &[GdtfFixtureDefinition],
    clock_opts: FxClockOptions,
) -> HashMap<String, FixtureValues> {
    let mut active: Vec<&FxInstance> = instances
        .iter()
        .filter(|inst| inst.enabled && inst.level.unwrap_or(100.0) > 0.0)
        .collect();

    if active.is_empty() {
        return base_values.clone();
    }

    active.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal));

    let off = FixtureValues::off();
    let mut out: HashMap<String, FixtureValues> = fixtures
        .iter()
        .map(|f| {
            let base = base_values.get(&f.id).cloned().unwrap_or_else(FixtureValues::off);
            (f.id.clone(), base)
        })
        .collect();

    let default_pal = wolfmix_default_palette();

    for fx in active {
        let level01 = clamp_01(fx.level.unwrap_or(100.0) / 100.0);
        let size = clamp_01(fx.size / 100.0) * level01;
        let rack = infer_wolfmix_rack(fx);
        let algo = infer_wolfmix_algorithm(fx);
        let fns = infer_wolfmix_functions(fx);
        let order_mode = infer_wolfmix_order(fx);
        let linking = fx.linking.as_deref().unwrap_or("group");
        let fade_pct = fx.fade.unwrap_or(100.0);
        let flick_pct = fx.flick.unwrap_or(0.0);
        let phase_pct = fx.phase.unwrap_or((fx.phase_spread / 360.0) * 100.0);
        let base_cycle = compute_fx_cycle_position(fx, now_ms_val, clock_opts);

        let targets: Vec<FixtureConfig> = if fx.target_ids.is_empty() {
            fixtures.to_vec()
        } else {
            fixtures
                .iter()
                .filter(|f| fx.target_ids.contains(&f.id))
                .cloned()
                .collect()
        };
        if targets.is_empty() {
            continue;
        }

        let pal_owned: Vec<String>;
        let palette: &[String] = match fx.palette {
            Some(ref p) if !p.is_empty() => p.as_slice(),
            _ => match (&fx.color_a, &fx.color_b) {
                (Some(a), Some(b)) => {
                    pal_owned = vec![a.clone(), b.clone()];
                    &pal_owned
                }
                _ => &default_pal,
            },
        };

        for (idx, fixture) in targets.iter().enumerate() {
            let Some(next) = out.get_mut(&fixture.id) else {
                continue;
            };
            let base = base_values.get(&fixture.id).unwrap_or(&off);

            let (link_idx, link_count, group_seed) =
                compute_linking_position(fixture, idx, &targets, linking);
            let ord_idx = compute_order_index(link_idx, link_count, order_mode, group_seed);
            let phase_spread01 = clamp_01(phase_pct / 100.0);
            let fixture_offset = (ord_idx / link_count.max(1) as f64) * phase_spread01;
            let raw_cycle = base_cycle + fixture_offset;
            let p01 = ((raw_cycle % 1.0) + 1.0) % 1.0;
            let sin = (p01 * PI * 2.0).sin();

            let fan01 = clamp_01(fx.fan.unwrap_or(0.0) / 100.0);
            let centered_norm = if link_count > 1 {
                (link_idx as f64 / (link_count - 1) as f64) * 2.0 - 1.0
            } else {
                0.0
            };

            // 1) Beam / Intensity
            if fns.intensity {
                let beam_algo = if rack == "beam" {
                    algo
                } else if matches!(algo, "sparkle" | "strobe-flick" | "wolfrider") {
                    algo
                } else {
                    "wave"
                };
                let env = sample_wolfmix_beam_envelope(
                    beam_algo,
                    raw_cycle,
                    fade_pct,
                    flick_pct,
                    &fx.waveform,
                    (idx + 1) as f64,
                    fx.steps.as_deref(),
                );
                let feature = fx.beam_feature.as_deref().unwrap_or("dimmer");
                match feature {
                    "shutter" => {
                        next.shutter = clamp_byte_f64(env * 255.0 * size);
                        set_raw_by_attr(next, fixture, library, "Shutter1Strobe", env * 255.0 * size);
                    }
                    "zoom" => {
                        set_raw_by_attr(next, fixture, library, "Zoom", 128.0 + (env * 2.0 - 1.0) * 118.0 * size);
                    }
                    "iris" => {
                        set_raw_by_attr(next, fixture, library, "Iris", 255.0 - env * 200.0 * size);
                    }
                    "frost" => {
                        set_raw_by_attr(next, fixture, library, "Frost1", env * 220.0 * size);
                    }
                    "gobo" => {
                        set_raw_by_attr(next, fixture, library, "Gobo1Pos", env * 255.0 * size);
                    }
                    "prism" => {
                        set_raw_by_attr(next, fixture, library, "Prism1Pos", env * 255.0 * size);
                    }
                    _ => {
                        let peak = base.dim.max(255) as f64;
                        let floor = peak * (1.0 - size);
                        next.dim = clamp_byte_f64(floor + (peak - floor) * env);
                    }
                }
            }

            // 2) Color
            if fns.color {
                let color_algo = if rack == "color" {
                    algo
                } else if !palette.is_empty() {
                    "chaser"
                } else {
                    "rainbow"
                };
                let rgb = sample_wolfmix_color_rgb(
                    color_algo,
                    palette,
                    raw_cycle,
                    fade_pct,
                    flick_pct,
                    link_idx,
                    link_count,
                    phase_spread01,
                    base_cycle,
                    (idx + 1) as f64,
                    [base.r, base.g, base.b],
                );
                let depth = clamp_01(size);
                next.r = clamp_byte_f64(lerp(next.r as f64, rgb[0] as f64, depth));
                next.g = clamp_byte_f64(lerp(next.g as f64, rgb[1] as f64, depth));
                next.b = clamp_byte_f64(lerp(next.b as f64, rgb[2] as f64, depth));
                if next.dim < 25 && !fns.intensity && level01 > 0.05 {
                    next.dim = next.dim.max(clamp_byte_f64(240.0 * level01));
                }
            }

            // 3) Move / Position
            if fns.position {
                let pan_base = read_raw_by_attr(next, base, fixture, library, "Pan", 128.0);
                let tilt_base = read_raw_by_attr(next, base, fixture, library, "Tilt", 128.0);
                let move_algo = if rack == "move" { algo } else { "circle" };
                let (norm_x, norm_y) = sample_wolfmix_move_point(move_algo, raw_cycle, fade_pct, (idx + 1) as f64);
                let fan_pan = centered_norm * fan01 * 55.0 * level01;
                let fan_tilt = centered_norm.abs() * fan01 * 32.0 * level01;
                let d_pan = norm_x * 120.0 * size + fan_pan;
                let d_tilt = norm_y * 95.0 * size + fan_tilt;

                match move_algo {
                    "pan-sweep" => set_raw_by_attr(next, fixture, library, "Pan", pan_base + d_pan),
                    "tilt-wave" => set_raw_by_attr(next, fixture, library, "Tilt", tilt_base + d_tilt),
                    _ => {
                        set_raw_by_attr(next, fixture, library, "Pan", pan_base + d_pan);
                        set_raw_by_attr(next, fixture, library, "Tilt", tilt_base + d_tilt);
                    }
                }
            }

            // 4) Optics
            if fns.optics {
                let env = sample_wolfmix_beam_envelope(
                    if rack == "optics" { "wave" } else { algo },
                    raw_cycle,
                    fade_pct,
                    flick_pct,
                    &fx.waveform,
                    (idx + 1) as f64,
                    fx.steps.as_deref(),
                );
                let opt_algo = if rack == "optics" { algo } else { "zoom-breath" };
                match opt_algo {
                    "gobo-spin" => {
                        let val = clamp_byte_f64(p01 * 255.0 * size);
                        set_raw_by_attr(next, fixture, library, "Gobo1Pos", val as f64);
                        set_raw_by_attr(next, fixture, library, "Gobo1WheelSpin", val as f64);
                        next.macro_speed = clamp_byte_f64(val as f64 * 0.65);
                    }
                    "prism-sweep" => {
                        let val = (0.5 + 0.5 * sin) * 255.0 * size;
                        set_raw_by_attr(next, fixture, library, "Prism1Pos", val);
                        set_raw_by_attr(next, fixture, library, "Zoom", 128.0 + sin * 100.0 * size);
                    }
                    "iris-pulse" => {
                        set_raw_by_attr(next, fixture, library, "Iris", 255.0 - env * 220.0 * size);
                    }
                    _ => {
                        set_raw_by_attr(next, fixture, library, "Zoom", 128.0 + (env * 2.0 - 1.0) * 118.0 * size);
                        set_raw_by_attr(next, fixture, library, "Iris", 255.0 - env * 180.0 * size);
                        set_raw_by_attr(next, fixture, library, "Frost1", env * 200.0 * size);
                    }
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::{builtin_fixture_library, default_fixtures, default_fx_presets};

    #[test]
    fn speed_pct_to_hz_is_monotonic() {
        assert!(speed_pct_to_hz(0.0) < speed_pct_to_hz(50.0));
        assert!(speed_pct_to_hz(50.0) < speed_pct_to_hz(100.0));
        assert!((speed_pct_to_hz(0.0) - 0.05).abs() < 1e-6);
        assert!((speed_pct_to_hz(100.0) - 6.0).abs() < 1e-4);
    }

    #[test]
    fn beam_envelope_stays_bounded() {
        for algo in ["wave", "chaser", "wolfrider", "pwm", "step", "fade", "strobe-flick", "sparkle"] {
            for i in 0..20 {
                let v = sample_wolfmix_beam_envelope(algo, i as f64 * 0.07, 50.0, 20.0, "sine", 1.0, None);
                assert!((0.0..=1.0).contains(&v), "algo={algo} produced {v}");
            }
        }
    }

    #[test]
    fn evaluate_fx_color_rainbow_updates_rgb() {
        let fixtures = default_fixtures();
        let lib = builtin_fixture_library();
        let preset = default_fx_presets()
            .into_iter()
            .find(|p| p.id == "fx-color-rainbow")
            .unwrap();
        let mut inst = fx_instance_from_preset(&preset, 1.0, None);
        inst.started_at = 0;

        let out = evaluate_fx_instances(
            &[inst],
            1250,
            &fixtures,
            &HashMap::new(),
            &lib,
            FxClockOptions {
                global_bpm: 120.0,
                bpm_epoch_ms: 0,
                audio_beat_count: 0,
                audio_last_beat_at: 0,
            },
        );
        let p1 = out.get("par-1").unwrap();
        assert!(p1.dim > 0);
        assert!(p1.r > 0 || p1.g > 0 || p1.b > 0);
    }
}
