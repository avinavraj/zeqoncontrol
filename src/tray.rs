use crate::dsp::{self, DSP_SINK_NAME};
use crate::model::DeviceKind;
use crate::pipewire;
use crate::theme::AppConfig;
use ksni::blocking::TrayMethods;
use ksni::{Icon, MenuItem, ToolTip};
use std::process::Command;

struct ZeqonTray;

impl ZeqonTray {
    fn open_gui() {
        let bin = dirs::home_dir()
            .map(|h| h.join(".local/bin/zeqoncontrol"))
            .filter(|p| p.exists())
            .or_else(|| std::env::current_exe().ok())
            .unwrap_or_else(|| std::path::PathBuf::from("zeqoncontrol"));
        let _ = Command::new(bin).spawn();
    }

    fn toggle_mute() {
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

    fn toggle_eq() {
        let mut cfg = AppConfig::load();
        if dsp::is_dsp_active() {
            if let Some(ref pref) = cfg.preferred_output_node {
                if let Some(snap) = pipewire::fetch_snapshot() {
                    if let Some(d) = snap.devices.iter().find(|d| d.node_name == *pref) {
                        let _ = pipewire::set_default(d.id);
                    }
                }
            }
            let _ = dsp::stop_dsp_service();
            cfg.dsp_enabled = false;
            let _ = cfg.save();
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
                    pipewire::fetch_snapshot().and_then(|s| {
                        s.devices
                            .into_iter()
                            .find(|d| {
                                d.kind == DeviceKind::Output
                                    && d.is_default
                                    && d.node_name != DSP_SINK_NAME
                            })
                            .map(|d| d.node_name)
                    })
                });
            if dsp::start_dsp_service(&params, target.as_deref()).is_ok() {
                cfg.dsp_enabled = true;
                let _ = cfg.save();
            }
        }
    }

    fn toggle_bt_lock() {
        let mut cfg = AppConfig::load();
        let next = !cfg.lock_bt_profile;
        cfg.lock_bt_profile = next;
        let _ = cfg.save();
        let _ = pipewire::set_bt_autoswitch_disabled(next);
    }

    fn icon_pixmap() -> Vec<Icon> {
        let rgba = include_bytes!("../assets/icon-64.rgba");
        let mut argb = Vec::with_capacity(rgba.len());
        for px in rgba.chunks_exact(4) {
            // Freedesktop StatusNotifierItem IconPixmap expects network-order ARGB32
            argb.push(px[3]);
            argb.push(px[0]);
            argb.push(px[1]);
            argb.push(px[2]);
        }
        vec![Icon {
            width: 64,
            height: 64,
            data: argb,
        }]
    }
}

impl ksni::Tray for ZeqonTray {
    fn id(&self) -> String {
        "zeqoncontrol".into()
    }

    fn title(&self) -> String {
        "Zeqon Control".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        Self::icon_pixmap()
    }

    fn tool_tip(&self) -> ToolTip {
        let dsp_on = dsp::is_dsp_active();
        let desc = match pipewire::fetch_snapshot() {
            Some(snap) => snap
                .devices
                .iter()
                .find(|d| d.kind == DeviceKind::Output && d.is_default)
                .map(|d| {
                    format!(
                        "{} · {}%{}",
                        d.name,
                        (d.volume * 100.0).round() as i32,
                        if d.muted { " (MUTE)" } else { "" }
                    )
                })
                .unwrap_or_else(|| "No output".into()),
            None => "PipeWire offline".into(),
        };
        ToolTip {
            title: if dsp_on {
                "Zeqon Control (EQ ON)".into()
            } else {
                "Zeqon Control".into()
            },
            description: desc,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        Self::open_gui();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        use ksni::menu::*;
        let cfg = AppConfig::load();
        let dsp_on = dsp::is_dsp_active();
        let snap = pipewire::fetch_snapshot();
        let is_muted = snap
            .as_ref()
            .and_then(|s| s.devices.iter().find(|d| d.kind == DeviceKind::Output && d.is_default))
            .map(|d| d.muted)
            .unwrap_or(false);

        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Open Zeqon Control".into(),
                activate: Box::new(|_| Self::open_gui()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: "Mute Output".into(),
                checked: is_muted,
                activate: Box::new(|_| Self::toggle_mute()),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "10-Band EQ Service".into(),
                checked: dsp_on,
                activate: Box::new(|_| Self::toggle_eq()),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "BT HFP Lock".into(),
                checked: cfg.lock_bt_profile,
                activate: Box::new(|_| Self::toggle_bt_lock()),
                ..Default::default()
            }
            .into(),
        ];

        // Quick output switcher submenu
        if let Some(ref s) = snap {
            let outs: Vec<(u32, String, String, bool)> = s
                .devices
                .iter()
                .filter(|d| d.kind == DeviceKind::Output && d.node_name != DSP_SINK_NAME)
                .map(|d| (d.id, d.node_name.clone(), d.name.clone(), d.is_default))
                .collect();
            if !outs.is_empty() {
                let sub = outs
                    .into_iter()
                    .map(|(id, node_name, name, is_def)| {
                        CheckmarkItem {
                            label: name,
                            checked: is_def
                                || cfg.preferred_output_node.as_deref() == Some(node_name.as_str()),
                            activate: Box::new(move |_| {
                                let mut c = AppConfig::load();
                                c.preferred_output_node = Some(node_name.clone());
                                let _ = c.save();
                                let _ = pipewire::set_default(id);
                            }),
                            ..Default::default()
                        }
                        .into()
                    })
                    .collect();
                items.push(
                    SubMenu {
                        label: "Output Device".into(),
                        submenu: sub,
                        ..Default::default()
                    }
                    .into(),
                );
            }
        }

        // Saved routing scenes submenu
        if !cfg.routing_scenes.is_empty() {
            let sub = cfg
                .routing_scenes
                .iter()
                .cloned()
                .map(|scene| {
                    let s_name = scene.name.clone();
                    CheckmarkItem {
                        label: s_name.clone(),
                        checked: cfg.active_scene_name.as_deref() == Some(s_name.as_str()),
                        activate: Box::new(move |_| {
                            let mut c = AppConfig::load();
                            c.preferred_output_node = scene.default_output_node.clone();
                            c.preferred_input_node = scene.default_input_node.clone();
                            c.lock_bt_profile = scene.bt_lock;
                            c.dsp_enabled = scene.eq_enabled;
                            c.dsp_preset_idx = scene.eq_preset_idx;
                            c.pinned_streams = scene.pinned_streams.clone();
                            c.active_scene_name = Some(scene.name.clone());
                            let _ = c.save();
                            let _ = pipewire::set_bt_autoswitch_disabled(scene.bt_lock);
                        }),
                        ..Default::default()
                    }
                    .into()
                })
                .collect();
            items.push(
                SubMenu {
                    label: "Routing Scenes".into(),
                    submenu: sub,
                    ..Default::default()
                }
                .into(),
            );
        }

        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Quit Tray".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

/// Spawns the optional StatusNotifierItem tray icon in the background.
/// Silently skips if no DBus session / StatusNotifierWatcher is available.
pub fn spawn_tray() {
    std::thread::spawn(|| {
        let _ = ZeqonTray.spawn();
        loop {
            std::thread::park();
        }
    });
}
