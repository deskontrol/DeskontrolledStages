use crate::types::{
    clamp_byte_f64, FixtureConfig, FixtureValues, GdtfDmxChannel, GdtfDmxMode,
    GdtfFixtureDefinition, NetworkInterfaceInfo,
};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr};

pub const DMX_UNIVERSE_SIZE: usize = 512;
#[allow(dead_code)]
pub const ARTNET_DEFAULT_PORT: u16 = 6454;

pub fn is_valid_ipv4(value: &str) -> bool {
    value.trim().parse::<Ipv4Addr>().is_ok()
}

pub fn is_valid_port(value: u16) -> bool {
    value >= 1
}

pub fn is_valid_universe(value: u16) -> bool {
    value <= 32767
}

pub fn resolve_fixture_gdtf<'a>(
    fixture: &FixtureConfig,
    library: &'a [GdtfFixtureDefinition],
) -> Option<(&'a GdtfFixtureDefinition, &'a GdtfDmxMode)> {
    let def = fixture
        .fixture_def_id
        .as_deref()
        .and_then(|id| library.iter().find(|d| d.id == id))
        .or_else(|| library.first())?;
    let mode = fixture
        .mode_id
        .as_deref()
        .and_then(|id| def.modes.iter().find(|m| m.id == id))
        .or_else(|| def.modes.first())?;
    Some((def, mode))
}

pub fn read_fixture_channel_value(values: &FixtureValues, ch: &GdtfDmxChannel) -> u8 {
    match ch.primary_attribute() {
        "Dimmer" => values.dim,
        "ColorAdd_R" => values.r,
        "ColorAdd_G" => values.g,
        "ColorAdd_B" => values.b,
        "ColorAdd_UV" => values.uv,
        "Shutter1" | "Shutter1Strobe" => values.shutter,
        "ColorMacro1" => values.macro_color,
        "ColorMacro1Rate" => values.macro_speed,
        _ => values
            .raw
            .as_ref()
            .and_then(|m| m.get(&ch.offset).copied())
            .unwrap_or(ch.default_value),
    }
}

/// Packs all patched fixtures into a 512-byte DMX universe buffer using each fixture's
/// active GDTF DMX mode (falls back cleanly to standard 8-channel PAR mapping).
pub fn build_dmx_universe(
    fixtures: &[FixtureConfig],
    values_by_id: &std::collections::HashMap<String, FixtureValues>,
    master_dimmer: u8,
    blackout: bool,
    library: &[GdtfFixtureDefinition],
) -> [u8; DMX_UNIVERSE_SIZE] {
    let mut buffer = [0u8; DMX_UNIVERSE_SIZE];
    let master_factor = if blackout {
        0.0
    } else {
        (master_dimmer as f64 / 100.0).clamp(0.0, 1.0)
    };
    let off = FixtureValues::off();

    for fixture in fixtures {
        let base = fixture.start_address.saturating_sub(1) as usize;
        let v = values_by_id.get(&fixture.id).unwrap_or(&off);

        if !library.is_empty() && fixture.fixture_def_id.is_some() {
            if let Some((_, mode)) = resolve_fixture_gdtf(fixture, library) {
                if !mode.channels.is_empty() {
                    for ch in &mode.channels {
                        let mut val = read_fixture_channel_value(v, ch);
                        if ch.primary_attribute() == "Dimmer" {
                            val = clamp_byte_f64(val as f64 * master_factor);
                        }
                        let idx = base + ch.offset.saturating_sub(1) as usize;
                        if idx < DMX_UNIVERSE_SIZE {
                            buffer[idx] = val;
                        }
                    }
                    continue;
                }
            }
        }

        // Legacy 8-channel PAR fallback
        let channels = [
            clamp_byte_f64(v.dim as f64 * master_factor),
            v.r,
            v.g,
            v.b,
            v.uv,
            v.shutter,
            v.macro_color,
            v.macro_speed,
        ];
        for (i, ch_val) in channels.iter().enumerate() {
            if base + i < DMX_UNIVERSE_SIZE {
                buffer[base + i] = *ch_val;
            }
        }
    }

    buffer
}

/// Builds a spec-compliant Art-Net 4 ArtDmx packet (OpCode 0x5000, ProtVer 14).
pub fn build_artdmx_packet(
    universe: u16,
    sequence: u8,
    dmx: &[u8; DMX_UNIVERSE_SIZE],
) -> Vec<u8> {
    let mut packet = vec![0u8; 18 + DMX_UNIVERSE_SIZE];
    packet[0..7].copy_from_slice(b"Art-Net");
    packet[7] = 0x00;
    // OpCode 0x5000 little-endian
    packet[8..10].copy_from_slice(&0x5000u16.to_le_bytes());
    // Protocol version 14 big-endian
    packet[10..12].copy_from_slice(&14u16.to_be_bytes());
    packet[12] = sequence;
    packet[13] = 0x00; // Physical port
    // SubUni/Net little-endian (15-bit universe)
    packet[14..16].copy_from_slice(&(universe & 0x7fff).to_le_bytes());
    // Length big-endian (512)
    packet[16..18].copy_from_slice(&(DMX_UNIVERSE_SIZE as u16).to_be_bytes());
    packet[18..18 + DMX_UNIVERSE_SIZE].copy_from_slice(dmx);
    packet
}

/// Computes directed IPv4 broadcast address from interface IP and netmask.
pub fn compute_broadcast_address(address: &str, netmask: &str) -> String {
    let (Ok(ip), Ok(mask)) = (address.parse::<Ipv4Addr>(), netmask.parse::<Ipv4Addr>()) else {
        return "255.255.255.255".to_string();
    };
    let ip_octets = ip.octets();
    let mask_octets = mask.octets();
    Ipv4Addr::new(
        ip_octets[0] | !mask_octets[0],
        ip_octets[1] | !mask_octets[1],
        ip_octets[2] | !mask_octets[2],
        ip_octets[3] | !mask_octets[3],
    )
    .to_string()
}

pub fn get_available_interfaces() -> Vec<NetworkInterfaceInfo> {
    let mut list = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(ifaces) = local_ip_address::list_afinet_netifas() {
        for (name, ip) in ifaces {
            if let IpAddr::V4(v4) = ip {
                let addr_str = v4.to_string();
                let key = format!("{name}:{addr_str}");
                if !seen.insert(key) {
                    continue;
                }
                let internal = v4.is_loopback();
                let netmask = "255.255.255.0".to_string();
                let broadcast = if internal {
                    "127.0.0.1".to_string()
                } else {
                    compute_broadcast_address(&addr_str, &netmask)
                };
                list.push(NetworkInterfaceInfo {
                    name,
                    address: addr_str,
                    netmask,
                    broadcast,
                    internal,
                });
            }
        }
    }

    list.sort_by(|a, b| a.internal.cmp(&b.internal).then_with(|| a.name.cmp(&b.name)));
    list
}

pub fn get_lan_urls(port: u16) -> Vec<String> {
    get_available_interfaces()
        .into_iter()
        .filter(|i| !i.internal && i.address != "127.0.0.1")
        .map(|i| format!("http://{}:{port}", i.address))
        .collect()
}

pub fn lerp_values_map(
    from: &std::collections::HashMap<String, FixtureValues>,
    to: &std::collections::HashMap<String, FixtureValues>,
    t01: f64,
    fixtures: &[FixtureConfig],
) -> std::collections::HashMap<String, FixtureValues> {
    let t = t01.clamp(0.0, 1.0);
    let mut out = std::collections::HashMap::with_capacity(fixtures.len());
    let off = FixtureValues::off();

    for f in fixtures {
        let a = from.get(&f.id).unwrap_or(&off);
        let b = to.get(&f.id).unwrap_or(&off);
        let mut item = FixtureValues {
            dim: clamp_byte_f64(a.dim as f64 + (b.dim as f64 - a.dim as f64) * t),
            r: clamp_byte_f64(a.r as f64 + (b.r as f64 - a.r as f64) * t),
            g: clamp_byte_f64(a.g as f64 + (b.g as f64 - a.g as f64) * t),
            b: clamp_byte_f64(a.b as f64 + (b.b as f64 - a.b as f64) * t),
            uv: clamp_byte_f64(a.uv as f64 + (b.uv as f64 - a.uv as f64) * t),
            shutter: if t > 0.5 { b.shutter } else { a.shutter },
            macro_color: if t > 0.5 {
                b.macro_color
            } else {
                a.macro_color
            },
            macro_speed: if t > 0.5 {
                b.macro_speed
            } else {
                a.macro_speed
            },
            raw: None,
        };

        if a.raw.is_some() || b.raw.is_some() {
            let mut next_raw = std::collections::HashMap::new();
            let mut keys = HashSet::new();
            if let Some(ref ra) = a.raw {
                keys.extend(ra.keys().copied());
            }
            if let Some(ref rb) = b.raw {
                keys.extend(rb.keys().copied());
            }
            for k in keys {
                let va = a
                    .raw
                    .as_ref()
                    .and_then(|m| m.get(&k).copied())
                    .or_else(|| b.raw.as_ref().and_then(|m| m.get(&k).copied()))
                    .unwrap_or(0) as f64;
                let vb = b
                    .raw
                    .as_ref()
                    .and_then(|m| m.get(&k).copied())
                    .unwrap_or(va as u8) as f64;
                next_raw.insert(k, clamp_byte_f64(va + (vb - va) * t));
            }
            item.raw = Some(next_raw);
        }

        out.insert(f.id.clone(), item);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::{builtin_fixture_library, default_fixtures};

    #[test]
    fn artdmx_packet_header_matches_spec() {
        let mut dmx = [0u8; DMX_UNIVERSE_SIZE];
        dmx[0] = 255;
        dmx[511] = 128;
        let pkt = build_artdmx_packet(2, 7, &dmx);
        assert_eq!(pkt.len(), 530);
        assert_eq!(&pkt[0..8], b"Art-Net\0");
        assert_eq!(u16::from_le_bytes([pkt[8], pkt[9]]), 0x5000);
        assert_eq!(u16::from_be_bytes([pkt[10], pkt[11]]), 14);
        assert_eq!(pkt[12], 7);
        assert_eq!(u16::from_le_bytes([pkt[14], pkt[15]]), 2);
        assert_eq!(u16::from_be_bytes([pkt[16], pkt[17]]), 512);
        assert_eq!(pkt[18], 255);
        assert_eq!(pkt[529], 128);
    }

    #[test]
    fn build_dmx_scales_dimmer_and_respects_blackout() {
        let fixtures = default_fixtures();
        let lib = builtin_fixture_library();
        let mut values = std::collections::HashMap::new();
        values.insert(
            "par-1".to_string(),
            FixtureValues {
                dim: 200,
                r: 255,
                g: 100,
                b: 50,
                ..FixtureValues::off()
            },
        );

        let buf = build_dmx_universe(&fixtures, &values, 50, false, &lib);
        assert_eq!(buf[0], 100);
        assert_eq!(buf[1], 255);
        assert_eq!(buf[2], 100);
        assert_eq!(buf[3], 50);

        let bo = build_dmx_universe(&fixtures, &values, 100, true, &lib);
        assert_eq!(bo[0], 0);
        assert_eq!(bo[1], 255); // Color preserved, dimmer forced 0 on blackout
    }

    #[test]
    fn broadcast_address_calculation() {
        assert_eq!(
            compute_broadcast_address("192.168.1.42", "255.255.255.0"),
            "192.168.1.255"
        );
        assert_eq!(
            compute_broadcast_address("10.0.5.10", "255.255.0.0"),
            "10.0.255.255"
        );
    }
}
