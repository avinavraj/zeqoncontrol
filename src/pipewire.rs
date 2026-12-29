use crate::model::{AudioDevice, AudioProfile, AudioStream, DeviceKind, RecordingStream};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct PipeWireSnapshot {
    pub devices: Vec<AudioDevice>,
    pub streams: Vec<AudioStream>,
    pub recording_streams: Vec<RecordingStream>,
    pub bt_autoswitch_disabled: Option<bool>,
}

/// Reads the live PipeWire graph via `pw-dump` (returns None if PipeWire is unreachable).
pub fn fetch_snapshot() -> Option<PipeWireSnapshot> {
    let output = Command::new("pw-dump").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let root: Value = serde_json::from_slice(&output.stdout).ok()?;
    let objects = root.as_array()?;

    let mut default_sink_name: Option<String> = None;
    let mut default_source_name: Option<String> = None;

    // Map card (Audio/Device) id -> (active_profile_idx, active_profile_name, profiles)
    let mut cards: HashMap<u32, (Option<i32>, String, Vec<AudioProfile>)> = HashMap::new();

    // Map stream_node_id -> candidate target_node_ids from active links
    let mut raw_links: Vec<(u32, u32)> = Vec::new();
    let mut bt_autoswitch_disabled: Option<bool> = None;

    // Pass 1: defaults, sm-settings, cards, links
    for obj in objects {
        let obj_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        let id = obj.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
        let info = obj.get("info");
        // Metadata stores `props` at top level (`info` is null in pw-dump).
        let props = obj.get("props").or_else(|| info.and_then(|i| i.get("props")));

        match obj_type {
            "PipeWire:Interface:Metadata" => {
                let meta_name = props
                    .and_then(|p| p.get("metadata.name"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if let Some(entries) = obj.get("metadata").and_then(Value::as_array) {
                    if meta_name == "default" {
                        for entry in entries {
                            let key = entry.get("key").and_then(Value::as_str).unwrap_or("");
                            let val_raw = entry.get("value");
                            let name = val_raw
                                .and_then(|v| v.get("name"))
                                .and_then(Value::as_str)
                                .map(|s| s.to_string())
                                .or_else(|| {
                                    val_raw.and_then(Value::as_str).and_then(|s| {
                                        serde_json::from_str::<Value>(s)
                                            .ok()
                                            .and_then(|j| {
                                                j.get("name").and_then(Value::as_str).map(String::from)
                                            })
                                    })
                                });
                            match key {
                                "default.audio.sink" => default_sink_name = name,
                                "default.audio.source" => default_source_name = name,
                                _ => {}
                            }
                        }
                    } else if meta_name == "sm-settings" {
                        for entry in entries {
                            if entry.get("key").and_then(Value::as_str)
                                == Some("bluetooth.autoswitch-to-headset-profile")
                            {
                                if let Some(b) = entry.get("value").and_then(Value::as_bool) {
                                    bt_autoswitch_disabled = Some(!b);
                                }
                            }
                        }
                    }
                }
            }
            "PipeWire:Interface:Device" => {
                let params = info.and_then(|i| i.get("params"));
                let mut profiles = Vec::new();
                if let Some(enum_profs) = params
                    .and_then(|p| p.get("EnumProfile"))
                    .and_then(Value::as_array)
                {
                    for ep in enum_profs {
                        if let (Some(idx), Some(desc)) = (
                            ep.get("index").and_then(Value::as_i64),
                            ep.get("description")
                                .and_then(Value::as_str)
                                .or_else(|| ep.get("name").and_then(Value::as_str)),
                        ) {
                                    let p_name = ep
                                        .get("name")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    let avail = ep
                                        .get("available")
                                        .and_then(Value::as_str)
                                        .unwrap_or("yes");
                                    if avail != "no" {
                                        profiles.push(AudioProfile {
                                            index: idx as i32,
                                            codec_label: short_codec_label(&p_name, desc),
                                            name: p_name,
                                            description: desc.to_string(),
                                        });
                                    }
                        }
                    }
                }
                let mut active_idx = None;
                let mut active_desc = String::new();
                if let Some(cur_profs) = params
                    .and_then(|p| p.get("Profile"))
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                {
                    active_idx = cur_profs.get("index").and_then(Value::as_i64).map(|i| i as i32);
                    active_desc = cur_profs
                        .get("description")
                        .and_then(Value::as_str)
                        .or_else(|| cur_profs.get("name").and_then(Value::as_str))
                        .unwrap_or("")
                        .to_string();
                }
                // Sort Bluetooth/card profiles best-first: high-res A2DP, then wideband HFP (LC3-SWB/mSBC), then CVSD, then Off.
                profiles.sort_by_key(|p| profile_rank(&p.codec_label));
                cards.insert(id, (active_idx, active_desc, profiles));
            }
            "PipeWire:Interface:Link" => {
                let out_n = info
                    .and_then(|i| i.get("output-node-id"))
                    .and_then(Value::as_u64);
                let in_n = info
                    .and_then(|i| i.get("input-node-id"))
                    .and_then(Value::as_u64);
                if let (Some(o), Some(i)) = (out_n, in_n) {
                    raw_links.push((o as u32, i as u32));
                }
            }
            _ => {}
        }
    }

    // Pass 2: sinks, sources, playback streams, recording streams
    let mut devices = Vec::new();
    let mut streams = Vec::new();
    let mut recording_streams = Vec::new();
    let mut sink_ids = std::collections::HashSet::new();
    let mut source_ids = std::collections::HashSet::new();

    for obj in objects {
        if obj.get("type").and_then(Value::as_str) != Some("PipeWire:Interface:Node") {
            continue;
        }
        let id = obj.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
        let info = match obj.get("info") {
            Some(i) => i,
            None => continue,
        };
        let props = match info.get("props") {
            Some(p) => p,
            None => continue,
        };
        let media_class = props.get("media.class").and_then(Value::as_str).unwrap_or("");
        let node_name = props
            .get("node.name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let description = props
            .get("node.description")
            .or_else(|| props.get("node.nick"))
            .or_else(|| props.get("application.name"))
            .and_then(Value::as_str)
            .unwrap_or(&node_name)
            .to_string();

        let (volume, muted) = extract_volume_mute(info);

        match media_class {
            "Audio/Sink" | "Audio/Source" => {
                let kind = if media_class == "Audio/Sink" {
                    sink_ids.insert(id);
                    DeviceKind::Output
                } else {
                    source_ids.insert(id);
                    DeviceKind::Input
                };
                let is_default = match kind {
                    DeviceKind::Output => default_sink_name.as_deref() == Some(node_name.as_str()),
                    DeviceKind::Input => default_source_name.as_deref() == Some(node_name.as_str()),
                };
                let device_id = props
                    .get("device.id")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .map(|v| v as u32);
                let is_bt = props.get("device.api").and_then(Value::as_str) == Some("bluez5")
                    || node_name.starts_with("bluez_");
                let (active_profile_idx, profile, available_profiles) = device_id
                    .and_then(|cid| cards.get(&cid))
                    .cloned()
                    .unwrap_or((None, "Default".into(), Vec::new()));

                let code = make_device_code(&node_name, &description, is_bt, kind);
                devices.push(AudioDevice {
                    id,
                    card_id: device_id,
                    node_name,
                    code,
                    name: description,
                    kind,
                    volume,
                    muted,
                    is_default,
                    is_bluetooth: is_bt,
                    active_profile_idx,
                    profile: if profile.is_empty() {
                        "Default".into()
                    } else {
                        profile
                    },
                    available_profiles,
                });
            }
            "Stream/Output/Audio" => {
                let app_name = props
                    .get("application.name")
                    .or_else(|| props.get("node.name"))
                    .and_then(Value::as_str)
                    .unwrap_or("App")
                    .to_string();
                let media_role = props
                    .get("media.role")
                    .or_else(|| props.get("media.name"))
                    .and_then(Value::as_str)
                    .unwrap_or("Playback")
                    .to_string();
                let object_serial = props
                    .get("object.serial")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .map(|v| v as u32);
                streams.push(AudioStream {
                    id,
                    serial: object_serial,
                    app_name,
                    media_role,
                    volume,
                    muted,
                    target_device_id: 0,
                    pinned_to_target: false,
                });
            }
            "Stream/Input/Audio" => {
                let app_name = props
                    .get("application.name")
                    .or_else(|| props.get("node.name"))
                    .and_then(Value::as_str)
                    .unwrap_or("App")
                    .to_string();
                let lower_name = format!("{} {}", app_name, node_name).to_lowercase();
                // Skip monitor/meter/internal loopback captures (including our own FFT `parec`).
                if lower_name.contains("pavucontrol")
                    || lower_name.contains("pulseaudio volume control")
                    || lower_name.contains("parec")
                    || lower_name.contains("internal")
                    || node_name.starts_with("bluez_capture_internal")
                {
                    continue;
                }
                let media_role = props
                    .get("media.role")
                    .or_else(|| props.get("media.name"))
                    .and_then(Value::as_str)
                    .unwrap_or("Capture")
                    .to_string();
                let object_serial = props
                    .get("object.serial")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .map(|v| v as u32);
                recording_streams.push(RecordingStream {
                    id,
                    serial: object_serial,
                    app_name,
                    media_role,
                    volume,
                    muted,
                    source_device_id: 0,
                });
            }
            _ => {}
        }
    }

    // Match playback links strictly against real Audio/Sink nodes (ignore meter links)
    let mut link_targets: HashMap<u32, u32> = HashMap::new();
    // Match recording links strictly from real Audio/Source nodes -> recording stream node
    let mut recording_sources: HashMap<u32, u32> = HashMap::new();
    for (src_node, dst_node) in raw_links {
        if sink_ids.contains(&dst_node) {
            link_targets.entry(src_node).or_insert(dst_node);
        }
        if source_ids.contains(&src_node) {
            recording_sources.entry(dst_node).or_insert(src_node);
        }
    }

    // Stable sort: default first, then by name
    devices.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    // Assign real target sink from filtered links; fallback to default sink
    let default_out_id = devices
        .iter()
        .find(|d| d.kind == DeviceKind::Output && d.is_default)
        .map(|d| d.id)
        .unwrap_or(0);
    for st in &mut streams {
        st.target_device_id = link_targets
            .get(&st.id)
            .copied()
            .unwrap_or(default_out_id);
    }

    let default_in_id = devices
        .iter()
        .find(|d| d.kind == DeviceKind::Input && d.is_default)
        .map(|d| d.id)
        .unwrap_or(0);
    for rec in &mut recording_streams {
        rec.source_device_id = recording_sources
            .get(&rec.id)
            .copied()
            .unwrap_or(default_in_id);
    }

    streams.sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()));
    recording_streams.sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()));

    if bt_autoswitch_disabled.is_none() {
        bt_autoswitch_disabled = query_bt_autoswitch_disabled();
    }

    Some(PipeWireSnapshot {
        devices,
        streams,
        recording_streams,
        bt_autoswitch_disabled,
    })
}

/// PipeWire stores linear amplitude per channel inside `info.params.Props[0].channelVolumes`.
/// `wpctl` and `pavucontrol` display cubic-root perception volume: `cuberoot(linear)`.
fn extract_volume_mute(info: &Value) -> (f32, bool) {
    let props_arr = match info
        .get("params")
        .and_then(|p| p.get("Props"))
        .and_then(Value::as_array)
    {
        Some(a) => a,
        None => return (1.0, false),
    };
    let mut vol: Option<f32> = None;
    let mut muted: Option<bool> = None;
    for entry in props_arr {
        if muted.is_none() {
            muted = entry.get("mute").and_then(Value::as_bool);
        }
        if vol.is_none() {
            if let Some(cv) = entry.get("channelVolumes").and_then(Value::as_array) {
                let vals: Vec<f32> = cv
                    .iter()
                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                    .collect();
                if !vals.is_empty() {
                    // Use max channel so panning L/R balance doesn't falsely lower master readout.
                    let max_linear = vals.iter().copied().fold(0.0_f32, f32::max);
                    vol = Some(max_linear.max(0.0).cbrt().clamp(0.0, 1.5));
                }
            } else if let Some(v) = entry.get("volume").and_then(Value::as_f64) {
                vol = Some((v as f32).max(0.0).cbrt().clamp(0.0, 1.5));
            }
        }
    }
    (vol.unwrap_or(1.0), muted.unwrap_or(false))
}

fn profile_rank(label: &str) -> u8 {
    match label {
        "LDAC" => 0,
        "OPUS" => 1,
        "APTX-HD" => 2,
        "AAC" => 3,
        "SBC-XQ" => 4,
        "APTX-LL" => 5,
        "APTX" => 6,
        "FASTSTREAM" => 7,
        "SBC" => 8,
        "LC3-SWB" => 9,
        "LC3" => 10,
        "MSBC" => 11,
        "G722" => 12,
        "CVSD" => 13,
        "HFP" => 14,
        "A2DP" => 15,
        "OFF" => 255,
        _ => 50,
    }
}

fn short_codec_label(name: &str, desc: &str) -> String {
    let lower = format!("{name} {desc}").to_lowercase();
    if name == "off" || lower.trim() == "off" {
        "OFF".into()
    } else if lower.contains("lc3-swb") || lower.contains("lc3_swb") || lower.contains("swb") {
        "LC3-SWB".into()
    } else if lower.contains("lc3") {
        "LC3".into()
    } else if lower.contains("ldac") {
        "LDAC".into()
    } else if lower.contains("opus") {
        "OPUS".into()
    } else if lower.contains("aptx-hd") || lower.contains("aptx_hd") || lower.contains("aptx hd") {
        "APTX-HD".into()
    } else if lower.contains("aptx-ll") || lower.contains("aptx_ll") || lower.contains("aptx ll") {
        "APTX-LL".into()
    } else if lower.contains("aptx") {
        "APTX".into()
    } else if lower.contains("faststream") {
        "FASTSTREAM".into()
    } else if lower.contains("aac") {
        "AAC".into()
    } else if lower.contains("sbc-xq") || lower.contains("sbc_xq") {
        "SBC-XQ".into()
    } else if lower.contains("msbc") {
        "MSBC".into()
    } else if lower.contains("g722") {
        "G722".into()
    } else if lower.contains("cvsd") {
        "CVSD".into()
    } else if lower.contains("sbc") {
        "SBC".into()
    } else if lower.contains("headset") || lower.contains("hfp") || lower.contains("hsp") {
        "HFP".into()
    } else if lower.contains("a2dp") {
        "A2DP".into()
    } else {
        desc.chars().take(10).collect::<String>().to_uppercase()
    }
}

fn make_device_code(node_name: &str, desc: &str, is_bt: bool, kind: DeviceKind) -> String {
    let lower = format!("{node_name} {desc}").to_lowercase();
    if is_bt {
        if kind == DeviceKind::Input {
            "BT-MIC".into()
        } else {
            "BT-OUT".into()
        }
    } else if lower.contains("hdmi") || lower.contains("displayport") {
        "HDMI".into()
    } else if lower.contains("headphone") || lower.contains("headset") {
        "HDPHN".into()
    } else if kind == DeviceKind::Input {
        "MIC".into()
    } else if lower.contains("usb") {
        "USB".into()
    } else if lower.contains("speaker") || lower.contains("analog") {
        "SPKR".into()
    } else {
        "AUDIO".into()
    }
}

pub fn set_volume(node_id: u32, volume: f32) -> Result<(), String> {
    let v = format!("{:.3}", volume.clamp(0.0, 1.5));
    let out = Command::new("wpctl")
        .args(["set-volume", &node_id.to_string(), &v])
        .output()
        .map_err(|e| format!("wpctl set-volume: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Sets real stereo Left/Right balance via `pactl set-sink-volume <sink_name> <L>% <R>%`.
/// Works identically across physical ALSA, Bluetooth, and `zeqon_dsp_sink` on PipeWire.
pub fn set_balance(sink_node_name: &str, master_volume: f32, balance: f32) -> Result<(), String> {
    let base = master_volume.clamp(0.0, 1.5);
    let b = balance.clamp(0.0, 1.0);
    let left_gain = if b <= 0.5 { 1.0 } else { (1.0 - b) * 2.0 };
    let right_gain = if b >= 0.5 { 1.0 } else { b * 2.0 };
    let l_pct = format!("{}%", (base * left_gain * 100.0).round() as i32);
    let r_pct = format!("{}%", (base * right_gain * 100.0).round() as i32);
    let out = Command::new("pactl")
        .args(["set-sink-volume", sink_node_name, &l_pct, &r_pct])
        .output()
        .map_err(|e| format!("pactl set-sink-volume: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set_mute(node_id: u32, muted: bool) -> Result<(), String> {
    let arg = if muted { "1" } else { "0" };
    let out = Command::new("wpctl")
        .args(["set-mute", &node_id.to_string(), arg])
        .output()
        .map_err(|e| format!("wpctl set-mute: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set_default(node_id: u32) -> Result<(), String> {
    let out = Command::new("wpctl")
        .args(["set-default", &node_id.to_string()])
        .output()
        .map_err(|e| format!("wpctl set-default: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set_profile(card_id: u32, profile_index: i32) -> Result<(), String> {
    let out = Command::new("wpctl")
        .args(["set-profile", &card_id.to_string(), &profile_index.to_string()])
        .output()
        .map_err(|e| format!("wpctl set-profile: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Moves a playback stream to a target sink via `pactl` (matches `object.serial`).
pub fn move_stream_to_sink(serial: Option<u32>, app_name: &str, target_sink_name: &str) -> Result<(), String> {
    let out = Command::new("pactl")
        .args(["list", "sink-inputs"])
        .output()
        .map_err(|e| format!("pactl list sink-inputs: {e}"))?;
    if !out.status.success() {
        return Err("pactl list sink-inputs failed".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut cur_idx: Option<String> = None;
    let mut matched_idx: Option<String> = None;
    let serial_needle = serial.map(|s| format!("object.serial = \"{s}\""));
    let app_needle = format!("application.name = \"{app_name}\"");

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
            cur_idx = Some(rest.trim().to_string());
        } else if let Some(ref idx) = cur_idx {
            if let Some(ref needle) = serial_needle {
                if trimmed == needle {
                    matched_idx = Some(idx.clone());
                    break;
                }
            }
            if matched_idx.is_none() && trimmed == app_needle {
                matched_idx = Some(idx.clone());
            }
        }
    }

    let idx = matched_idx.ok_or_else(|| format!("stream '{app_name}' not found in pactl"))?;
    let mv = Command::new("pactl")
        .args(["move-sink-input", &idx, target_sink_name])
        .output()
        .map_err(|e| format!("pactl move-sink-input: {e}"))?;
    if mv.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&mv.stderr).trim().to_string())
    }
}

/// Moves a recording/mic stream (`Stream/Input/Audio`) to a target input source via `pactl`.
pub fn move_recording_to_source(
    serial: Option<u32>,
    app_name: &str,
    target_source_name: &str,
) -> Result<(), String> {
    let out = Command::new("pactl")
        .args(["list", "source-outputs"])
        .output()
        .map_err(|e| format!("pactl list source-outputs: {e}"))?;
    if !out.status.success() {
        return Err("pactl list source-outputs failed".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut cur_idx: Option<String> = None;
    let mut matched_idx: Option<String> = None;
    let serial_needle = serial.map(|s| format!("object.serial = \"{s}\""));
    let app_needle = format!("application.name = \"{app_name}\"");

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Source Output #") {
            cur_idx = Some(rest.trim().to_string());
        } else if let Some(ref idx) = cur_idx {
            if let Some(ref needle) = serial_needle {
                if trimmed == needle {
                    matched_idx = Some(idx.clone());
                    break;
                }
            }
            if matched_idx.is_none() && trimmed == app_needle {
                matched_idx = Some(idx.clone());
            }
        }
    }

    let idx = matched_idx.ok_or_else(|| format!("recording stream '{app_name}' not found"))?;
    let mv = Command::new("pactl")
        .args(["move-source-output", &idx, target_source_name])
        .output()
        .map_err(|e| format!("pactl move-source-output: {e}"))?;
    if mv.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&mv.stderr).trim().to_string())
    }
}

/// WirePlumber 0.5 native persistent toggle for Bluetooth hands-free autoswitching.
/// Zero file hacks or PipeWire restarts required.
pub fn set_bt_autoswitch_disabled(disabled: bool) -> Result<(), String> {
    let val = if disabled { "false" } else { "true" };
    let out = Command::new("wpctl")
        .args(["settings", "--save", "bluetooth.autoswitch-to-headset-profile", val])
        .output()
        .map_err(|e| format!("wpctl settings: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn query_bt_autoswitch_disabled() -> Option<bool> {
    let out = Command::new("wpctl")
        .args(["settings", "bluetooth.autoswitch-to-headset-profile"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    if text.contains("value: false") {
        Some(true)
    } else if text.contains("value: true") {
        Some(false)
    } else {
        None
    }
}
