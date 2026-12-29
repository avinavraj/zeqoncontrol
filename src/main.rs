mod app;
mod dsp;
mod model;
mod pipewire;
mod spectrum;
mod theme;
mod tray;
mod widgets;

use app::ZeqonApp;
use dsp::DSP_SINK_NAME;
use egui::Vec2;
use model::DeviceKind;
use std::time::Duration;
use theme::AppConfig;

fn main() -> Result<(), eframe::Error> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(flag) = args.get(1).map(String::as_str) {
        match flag {
            "--daemon" => {
                run_guard_daemon();
                return Ok(());
            }
            "--status" => {
                print_status();
                return Ok(());
            }
            "--toggle-eq" => {
                toggle_eq_cli();
                return Ok(());
            }
            "--toggle-mute" => {
                toggle_mute_cli();
                return Ok(());
            }
            "--waybar" => {
                print_waybar_json();
                return Ok(());
            }
            "--help" | "-h" => {
                println!(
                    "zeqoncontrol — tactile PipeWire audio mixer, codec switcher, VC guard & 10-band EQ\n\
                     \n\
                     Usage:\n\
                     \x20 zeqoncontrol                 Launch GUI (Wayland & X11)\n\
                     \x20 zeqoncontrol --daemon        Run headless background audio guard\n\
                     \x20 zeqoncontrol --status        Print PipeWire, EQ, Guard & BT lock status\n\
                     \x20 zeqoncontrol --waybar        Output JSON status for Waybar/status bars\n\
                     \x20 zeqoncontrol --toggle-eq     Toggle persistent 10-band EQ service\n\
                     \x20 zeqoncontrol --toggle-mute   Toggle mute on default output device"
                );
                return Ok(());
            }
            _ => {}
        }
    }

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("zeqoncontrol")
            .with_app_id("zeqoncontrol")
            .with_icon(icon)
            .with_inner_size(Vec2::new(520.0, 790.0))
            .with_min_inner_size(Vec2::new(480.0, 720.0))
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "zeqoncontrol",
        options,
        Box::new(|cc| Ok(Box::new(ZeqonApp::new(cc)))),
    )
}

/// Lightweight background daemon enforcing locked preferred output, mic, BT HFP lock,
/// and per-app pinned routing 24/7 even while the GUI window is closed.
/// Automatically falls back to the system default device if a locked Bluetooth/audio device disconnects.
fn run_guard_daemon() {
    let init_cfg = AppConfig::load();
    if init_cfg.show_tray_icon {
        tray::spawn_tray();
    }

    let mut last_dsp_target: Option<String> = None;
    let mut seen_bt_nodes: std::collections::HashSet<String> = std::collections::HashSet::new();
    loop {
        let cfg = AppConfig::load();
        if let Some(snap) = pipewire::fetch_snapshot() {
            if let Some(cur_disabled) = snap.bt_autoswitch_disabled {
                if cur_disabled != cfg.lock_bt_profile {
                    let _ = pipewire::set_bt_autoswitch_disabled(cfg.lock_bt_profile);
                }
            }

            // Auto-restore preferred codec & volume when a saved Bluetooth headset reconnects
            let current_bt: std::collections::HashSet<String> = snap
                .devices
                .iter()
                .filter(|d| d.kind == DeviceKind::Output && d.is_bluetooth)
                .map(|d| d.node_name.clone())
                .collect();
            for node_name in current_bt.difference(&seen_bt_nodes) {
                if let Some(pref) = cfg.device_preferences.get(node_name) {
                    if let Some(dev) = snap.devices.iter().find(|d| d.node_name == *node_name) {
                        if let Some(ref prof_name) = pref.preferred_profile_name {
                            if let Some(prof) = dev
                                .available_profiles
                                .iter()
                                .find(|p| &p.name == prof_name)
                            {
                                if dev.active_profile_idx != Some(prof.index) {
                                    if let Some(cid) = dev.card_id {
                                        let _ = pipewire::set_profile(cid, prof.index);
                                    }
                                }
                            }
                        }
                        if let Some(vol) = pref.preferred_volume {
                            let _ = pipewire::set_volume(dev.id, vol);
                        }
                    }
                }
            }
            seen_bt_nodes = current_bt;

            let dsp_running = dsp::is_dsp_active();

            // Resolve locked physical output if connected; otherwise fall back cleanly to active/first physical sink.
            let pref_connected = cfg.preferred_output_node.as_deref().filter(|pref| {
                snap.devices
                    .iter()
                    .any(|d| d.kind == DeviceKind::Output && d.node_name == *pref)
            });

            let fallback_sink = snap
                .devices
                .iter()
                .find(|d| {
                    d.kind == DeviceKind::Output && d.is_default && d.node_name != DSP_SINK_NAME
                })
                .or_else(|| {
                    snap.devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Output && d.node_name != DSP_SINK_NAME)
                })
                .map(|d| (d.id, d.node_name.clone()));

            let desired_hw_node = pref_connected
                .map(String::from)
                .or_else(|| fallback_sink.as_ref().map(|(_, n)| n.clone()));

            // If EQ service is running and the locked device disconnected/reconnected, re-target EQ
            // and automatically load that device's saved EQ profile if present!
            if dsp_running {
                if let Some(ref target_hw) = desired_hw_node {
                    if last_dsp_target.as_deref() != Some(target_hw.as_str()) {
                        let params = if let Some(prof) = cfg.device_eq_profiles.get(target_hw) {
                            dsp::DspParams {
                                bands: prof.bands,
                                preamp_db: prof.preamp_db,
                                bass_db: prof.bass_db,
                                air_db: prof.air_db,
                                auto_preamp: prof.auto_preamp,
                            }
                        } else {
                            dsp::DspParams {
                                bands: cfg.dsp_eq_bands,
                                preamp_db: cfg.dsp_preamp_db,
                                bass_db: cfg.dsp_bass_db,
                                air_db: cfg.dsp_air_db,
                                auto_preamp: cfg.dsp_auto_preamp,
                            }
                        };
                        let _ = dsp::start_dsp_service(&params, Some(target_hw.as_str()));
                        last_dsp_target = Some(target_hw.clone());
                    }
                }
            } else {
                last_dsp_target = None;
            }

            if cfg.pin_default_output {
                let want = if dsp_running {
                    Some(DSP_SINK_NAME)
                } else {
                    desired_hw_node.as_deref()
                };
                if let Some(target_name) = want {
                    if let Some(dev) = snap
                        .devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Output && d.node_name == target_name)
                    {
                        if !dev.is_default {
                            let _ = pipewire::set_default(dev.id);
                        }
                    }
                }
            }

            // Enforce locked default microphone only when connected (otherwise let system default stand)
            if cfg.pin_default_input {
                if let Some(target_name) = cfg.preferred_input_node.as_deref() {
                    if let Some(dev) = snap
                        .devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Input && d.node_name == target_name)
                    {
                        if !dev.is_default {
                            let _ = pipewire::set_default(dev.id);
                        }
                    }
                }
            }

            // Enforce per-app pinned stream routing only when the pinned sink is connected
            for st in &snap.streams {
                if let Some(pinned_sink) = cfg.pinned_streams.get(&st.app_name) {
                    if let Some(target_dev) = snap
                        .devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Output && &d.node_name == pinned_sink)
                    {
                        if st.target_device_id != target_dev.id {
                            let _ = pipewire::move_stream_to_sink(
                                st.serial,
                                &st.app_name,
                                pinned_sink,
                            );
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1600));
    }
}

fn print_status() {
    let cfg = AppConfig::load();
    let dsp_on = dsp::is_dsp_active();
    let guard_on = dsp::is_guard_active();
    match pipewire::fetch_snapshot() {
        Some(snap) => {
            let out_line = snap
                .devices
                .iter()
                .find(|d| d.kind == DeviceKind::Output && d.is_default)
                .map(|d| format!("{} ({:.0}%{})", d.name, d.volume * 100.0, if d.muted { ", MUTE" } else { "" }))
                .unwrap_or_else(|| "none".into());
            let bt_lock = snap
                .bt_autoswitch_disabled
                .map(|b| if b { "ON" } else { "OFF" })
                .unwrap_or("?");
            println!("PipeWire:  connected");
            println!("Output:    {out_line}");
            println!("EQ svc:    {}", if dsp_on { "active" } else { "inactive" });
            println!("Guard svc: {}", if guard_on { "active" } else { "inactive" });
            println!("BT lock:   {bt_lock}");
            println!(
                "Locked out:{}",
                cfg.preferred_output_node.as_deref().unwrap_or("none")
            );
            println!(
                "Locked in: {}",
                cfg.preferred_input_node.as_deref().unwrap_or("none")
            );
        }
        None => {
            println!("PipeWire:  disconnected");
            println!("EQ svc:    {}", if dsp_on { "active" } else { "inactive" });
            println!("Guard svc: {}", if guard_on { "active" } else { "inactive" });
        }
    }
}

fn print_waybar_json() {
    let dsp_on = dsp::is_dsp_active();
    let guard_on = dsp::is_guard_active();
    let (text, tooltip, class) = match pipewire::fetch_snapshot() {
        Some(snap) => {
            let out = snap
                .devices
                .iter()
                .find(|d| d.kind == DeviceKind::Output && d.is_default);
            match out {
                Some(d) => {
                    let pct = (d.volume * 100.0).round() as i32;
                    let eq_tag = if dsp_on { " EQ" } else { "" };
                    let text = if d.muted {
                        format!("MUTE{eq_tag}")
                    } else {
                        format!("{pct}%{eq_tag}")
                    };
                    let bt = snap
                        .bt_autoswitch_disabled
                        .map(|b| if b { "ON" } else { "OFF" })
                        .unwrap_or("?");
                    let tip = format!(
                        "{}\nVol: {}% | EQ: {} | Guard: {} | BT Lock: {}",
                        d.name,
                        pct,
                        if dsp_on { "ON" } else { "OFF" },
                        if guard_on { "ON" } else { "OFF" },
                        bt
                    );
                    let cls = if d.muted {
                        "muted"
                    } else if pct > 100 {
                        "overdrive"
                    } else if dsp_on {
                        "eq-active"
                    } else {
                        "active"
                    };
                    (text, tip, cls)
                }
                None => ("NO OUT".into(), "No default output device".into(), "muted"),
            }
        }
        None => ("OFFLINE".into(), "PipeWire not reachable".into(), "muted"),
    };
    let json = serde_json::json!({
        "text": text,
        "tooltip": tooltip,
        "class": class
    });
    println!("{json}");
}

fn toggle_eq_cli() {
    let mut cfg = AppConfig::load();
    if dsp::is_dsp_active() {
        if let Some(ref name) = cfg.preferred_output_node {
            if let Some(snap) = pipewire::fetch_snapshot() {
                if let Some(dev) = snap.devices.iter().find(|d| d.node_name == *name) {
                    let _ = pipewire::set_default(dev.id);
                }
            }
        }
        let _ = dsp::stop_dsp_service();
        cfg.dsp_enabled = false;
        let _ = cfg.save();
        println!("EQ service stopped.");
    } else {
        let params = dsp::DspParams {
            bands: cfg.dsp_eq_bands,
            preamp_db: cfg.dsp_preamp_db,
            bass_db: cfg.dsp_bass_db,
            air_db: cfg.dsp_air_db,
            auto_preamp: cfg.dsp_auto_preamp,
        };
        let target = cfg
            .preferred_output_node
            .clone()
            .filter(|n| n != DSP_SINK_NAME)
            .or_else(|| {
                pipewire::fetch_snapshot().and_then(|snap| {
                    snap.devices
                        .into_iter()
                        .find(|d| {
                            d.kind == DeviceKind::Output
                                && d.is_default
                                && d.node_name != DSP_SINK_NAME
                        })
                        .map(|d| d.node_name)
                })
            });
        match dsp::start_dsp_service(&params, target.as_deref()) {
            Ok(()) => {
                cfg.dsp_enabled = true;
                let _ = cfg.save();
                println!("EQ service started.");
            }
            Err(e) => eprintln!("EQ error: {e}"),
        }
    }
}

fn toggle_mute_cli() {
    if let Some(snap) = pipewire::fetch_snapshot() {
        if let Some(out) = snap
            .devices
            .iter()
            .find(|d| d.kind == DeviceKind::Output && d.is_default)
        {
            let _ = pipewire::set_mute(out.id, !out.muted);
        }
    }
}
