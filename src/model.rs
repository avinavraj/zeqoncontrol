use crate::dsp::{self, DSP_SINK_NAME, DspParams};
use crate::pipewire::{self, PipeWireSnapshot};
use crate::spectrum::LiveSpectrum;
use crate::theme::{AppConfig, DeviceEqProfile, DevicePreference, RoutingScene};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Output,
    Input,
}

#[derive(Debug, Clone)]
pub struct AudioProfile {
    pub index: i32,
    #[allow(dead_code)]
    pub name: String,
    pub description: String,
    pub codec_label: String,
}

#[derive(Debug, Clone)]
pub struct AudioDevice {
    pub id: u32,
    pub card_id: Option<u32>,
    pub node_name: String,
    pub code: String,
    pub name: String,
    pub kind: DeviceKind,
    pub volume: f32,
    pub muted: bool,
    pub is_default: bool,
    pub is_bluetooth: bool,
    pub active_profile_idx: Option<i32>,
    pub profile: String,
    pub available_profiles: Vec<AudioProfile>,
}

#[derive(Debug, Clone)]
pub struct AudioStream {
    pub id: u32,
    pub serial: Option<u32>,
    pub app_name: String,
    pub media_role: String,
    pub volume: f32,
    pub muted: bool,
    pub target_device_id: u32,
    pub pinned_to_target: bool,
}

#[derive(Debug, Clone)]
pub struct RecordingStream {
    pub id: u32,
    pub serial: Option<u32>,
    pub app_name: String,
    pub media_role: String,
    pub volume: f32,
    pub muted: bool,
    pub source_device_id: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct EqPreset {
    pub name: &'static str,
    pub short: &'static str,
    pub bands: [f32; 10],
}

pub const EQ_LABELS: [&str; 10] = [
    "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub const EQ_PRESETS: [EqPreset; 8] = [
    EqPreset { name: "Flat", short: "FLT", bands: [0.0; 10] },
    EqPreset { name: "Warm Bass", short: "BAS", bands: [5.5, 4.5, 3.0, 1.0, 0.0, -0.5, 0.5, 1.5, 2.0, 1.5] },
    EqPreset { name: "VC Vocal", short: "VOC", bands: [-3.0, -2.0, 0.0, 2.0, 3.5, 4.0, 3.0, 1.0, -1.0, -2.0] },
    EqPreset { name: "Studio Ref", short: "STU", bands: [1.0, 0.5, 0.0, -0.5, 0.0, 0.5, 1.0, 1.5, 1.0, 0.5] },
    EqPreset { name: "Clarity", short: "CLR", bands: [-1.0, 0.0, 0.0, 0.5, 1.5, 2.5, 3.5, 4.0, 3.5, 2.5] },
    EqPreset { name: "Night Mode", short: "NGT", bands: [-4.5, -3.0, -1.0, 1.5, 2.5, 2.5, 1.0, -1.0, -2.5, -3.5] },
    EqPreset { name: "Gaming", short: "GAM", bands: [3.0, 2.0, 0.5, -1.0, 0.0, 2.0, 3.5, 4.0, 2.5, 1.5] },
    EqPreset { name: "Custom", short: "USR", bands: [2.5, 3.0, 1.5, -0.5, -1.0, 0.5, 2.0, 3.0, 2.0, 1.0] },
];

pub enum AudioCommand {
    SetVolume { node_id: u32, volume: f32 },
    SetBalance {
        sink_node_name: String,
        volume: f32,
        balance: f32,
    },
    SetMute { node_id: u32, muted: bool },
    SetDefault { node_id: u32 },
    SetProfile { card_id: u32, profile_index: i32 },
    MoveStream {
        serial: Option<u32>,
        app_name: String,
        target_sink_name: String,
    },
    MoveRecording {
        serial: Option<u32>,
        app_name: String,
        target_source_name: String,
    },
    SetBtAutoswitchDisabled(bool),
    StartDsp {
        params: DspParams,
        target_sink_name: Option<String>,
    },
    StopDsp {
        restore_sink_name: Option<String>,
    },
    UpdateDspLive {
        dsp_node_id: u32,
        params: DspParams,
        target_sink_name: Option<String>,
    },
    SetGuardEnabled(bool),
    RefreshNow,
}

pub enum AudioEvent {
    Snapshot(Option<PipeWireSnapshot>),
    ServiceState {
        dsp_active: bool,
        dsp_node_id: Option<u32>,
        guard_active: bool,
    },
    Notice(String),
}

pub struct AudioState {
    pub connected: bool,
    pub master_volume: f32,
    pub master_muted: bool,
    pub balance: f32,
    pub bass_db: f32,
    pub air_db: f32,
    pub preamp_db: f32,
    pub auto_preamp: bool,
    pub eq_enabled: bool,
    pub dsp_running: bool,
    pub guard_running: bool,
    pub dsp_node_id: Option<u32>,
    pub active_preset_idx: usize,
    pub eq_bands: [f32; 10],
    pub devices: Vec<AudioDevice>,
    pub streams: Vec<AudioStream>,
    pub recording_streams: Vec<RecordingStream>,
    pub meter_levels: [f32; 14],
    pub peak_holds: [f32; 14],
    pub bt_autoswitch_disabled: Option<bool>,
    pub status_toast: Option<(String, f64)>,

    pub preferred_output_node: Option<String>,
    pub preferred_input_node: Option<String>,
    pub using_fallback_output: bool,
    pub active_eq_device_node: Option<String>,
    pub device_eq_profiles: HashMap<String, DeviceEqProfile>,
    pub device_preferences: HashMap<String, DevicePreference>,
    pub routing_scenes: Vec<RoutingScene>,
    pub active_scene_name: Option<String>,
    pub pinned_streams: HashMap<String, String>,

    seen_bt_nodes: std::collections::HashSet<String>,
    spectrum: LiveSpectrum,
    last_dsp_target_node: Option<String>,
    last_local_change: HashMap<u32, Instant>,
    last_volume_send: HashMap<u32, Instant>,
    last_balance_send: Instant,
    last_dsp_push: Instant,
    dsp_dirty: bool,
    cmd_tx: Sender<AudioCommand>,
    evt_rx: Receiver<AudioEvent>,
}

impl AudioState {
    pub fn new(config: &AppConfig) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<AudioEvent>();

        thread::spawn(move || {
            let init_snap = pipewire::fetch_snapshot();
            let init_dsp_id = find_dsp_node_id(&init_snap);
            let _ = evt_tx.send(AudioEvent::ServiceState {
                dsp_active: dsp::is_dsp_active(),
                dsp_node_id: init_dsp_id,
                guard_active: dsp::is_guard_active(),
            });
            let _ = evt_tx.send(AudioEvent::Snapshot(init_snap));
            let mut last_poll = Instant::now();

            loop {
                match cmd_rx.recv_timeout(Duration::from_millis(120)) {
                    Ok(cmd) => {
                        let mut refresh = false;
                        match cmd {
                            AudioCommand::SetVolume { node_id, volume } => {
                                if let Err(e) = pipewire::set_volume(node_id, volume) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Volume error: {e}")));
                                }
                            }
                            AudioCommand::SetBalance {
                                sink_node_name,
                                volume,
                                balance,
                            } => {
                                if let Err(e) = pipewire::set_balance(&sink_node_name, volume, balance) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Balance error: {e}")));
                                }
                            }
                            AudioCommand::SetMute { node_id, muted } => {
                                if let Err(e) = pipewire::set_mute(node_id, muted) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Mute error: {e}")));
                                }
                                refresh = true;
                            }
                            AudioCommand::SetDefault { node_id } => {
                                if let Err(e) = pipewire::set_default(node_id) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Default error: {e}")));
                                }
                                refresh = true;
                            }
                            AudioCommand::SetProfile {
                                card_id,
                                profile_index,
                            } => {
                                if let Err(e) = pipewire::set_profile(card_id, profile_index) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Profile error: {e}")));
                                }
                                thread::sleep(Duration::from_millis(150));
                                refresh = true;
                            }
                            AudioCommand::MoveStream {
                                serial,
                                app_name,
                                target_sink_name,
                            } => {
                                if let Err(e) = pipewire::move_stream_to_sink(
                                    serial,
                                    &app_name,
                                    &target_sink_name,
                                ) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Route error: {e}")));
                                }
                                refresh = true;
                            }
                            AudioCommand::MoveRecording {
                                serial,
                                app_name,
                                target_source_name,
                            } => {
                                if let Err(e) = pipewire::move_recording_to_source(
                                    serial,
                                    &app_name,
                                    &target_source_name,
                                ) {
                                    let _ = evt_tx.send(AudioEvent::Notice(format!("Mic route error: {e}")));
                                }
                                refresh = true;
                            }
                            AudioCommand::SetBtAutoswitchDisabled(disabled) => {
                                match pipewire::set_bt_autoswitch_disabled(disabled) {
                                    Ok(()) => {
                                        let msg = if disabled {
                                            "BT Lock saved: HFP autoswitch OFF"
                                        } else {
                                            "BT Lock off: HFP autoswitch allowed"
                                        };
                                        let _ = evt_tx.send(AudioEvent::Notice(msg.into()));
                                    }
                                    Err(e) => {
                                        let _ = evt_tx
                                            .send(AudioEvent::Notice(format!("BT Lock error: {e}")));
                                    }
                                }
                                refresh = true;
                            }
                            AudioCommand::StartDsp {
                                params,
                                target_sink_name,
                            } => {
                                match dsp::start_dsp_service(&params, target_sink_name.as_deref()) {
                                    Ok(()) => {
                                        let mut found_id = None;
                                        for _ in 0..10 {
                                            thread::sleep(Duration::from_millis(130));
                                            if let Some(snap) = pipewire::fetch_snapshot() {
                                                if let Some(dsp_dev) = snap
                                                    .devices
                                                    .iter()
                                                    .find(|d| d.node_name == DSP_SINK_NAME)
                                                {
                                                    found_id = Some(dsp_dev.id);
                                                    let _ = pipewire::set_default(dsp_dev.id);
                                                    let _ = evt_tx.send(AudioEvent::Snapshot(Some(snap)));
                                                    break;
                                                }
                                            }
                                        }
                                        let _ = evt_tx.send(AudioEvent::ServiceState {
                                            dsp_active: dsp::is_dsp_active(),
                                            dsp_node_id: found_id,
                                            guard_active: dsp::is_guard_active(),
                                        });
                                        if found_id.is_some() {
                                            let _ = evt_tx.send(AudioEvent::Notice(
                                                "EQ service ON — persists after closing window".into(),
                                            ));
                                        } else {
                                            let _ = evt_tx.send(AudioEvent::Notice(
                                                "EQ service started — awaiting sink".into(),
                                            ));
                                        }
                                    }
                                    Err(e) => {
                                        let _ = evt_tx.send(AudioEvent::ServiceState {
                                            dsp_active: false,
                                            dsp_node_id: None,
                                            guard_active: dsp::is_guard_active(),
                                        });
                                        let _ = evt_tx.send(AudioEvent::Notice(format!("EQ service error: {e}")));
                                    }
                                }
                                refresh = true;
                            }
                            AudioCommand::StopDsp { restore_sink_name } => {
                                if let Some(ref name) = restore_sink_name {
                                    if let Some(snap) = pipewire::fetch_snapshot() {
                                        if let Some(hw) =
                                            snap.devices.iter().find(|d| d.node_name == *name)
                                        {
                                            let _ = pipewire::set_default(hw.id);
                                        }
                                    }
                                }
                                let _ = dsp::stop_dsp_service();
                                let _ = evt_tx.send(AudioEvent::ServiceState {
                                    dsp_active: false,
                                    dsp_node_id: None,
                                    guard_active: dsp::is_guard_active(),
                                });
                                let _ = evt_tx.send(AudioEvent::Notice("EQ bypassed & service stopped".into()));
                                refresh = true;
                            }
                            AudioCommand::UpdateDspLive {
                                dsp_node_id,
                                params,
                                target_sink_name,
                            } => {
                                // Persist updated EQ values into dsp.conf so background restarts keep exact curve
                                let _ = dsp::write_dsp_conf(&params, target_sink_name.as_deref());
                                if let Err(e) = dsp::apply_live_params(dsp_node_id, &params) {
                                    let _ = evt_tx
                                        .send(AudioEvent::Notice(format!("EQ live update: {e}")));
                                }
                            }
                            AudioCommand::SetGuardEnabled(enable) => {
                                let res = if enable {
                                    dsp::start_guard_service()
                                } else {
                                    dsp::stop_guard_service()
                                };
                                match res {
                                    Ok(()) => {
                                        let _ = evt_tx.send(AudioEvent::Notice(
                                            if enable {
                                                "Guard daemon ON — locks survive closing window".into()
                                            } else {
                                                "Guard daemon stopped".into()
                                            },
                                        ));
                                    }
                                    Err(e) => {
                                        let _ = evt_tx.send(AudioEvent::Notice(format!("Guard error: {e}")));
                                    }
                                }
                                let _ = evt_tx.send(AudioEvent::ServiceState {
                                    dsp_active: dsp::is_dsp_active(),
                                    dsp_node_id: find_dsp_node_id(&pipewire::fetch_snapshot()),
                                    guard_active: dsp::is_guard_active(),
                                });
                            }
                            AudioCommand::RefreshNow => {
                                refresh = true;
                            }
                        }
                        if refresh {
                            let snap = pipewire::fetch_snapshot();
                            let _ = evt_tx.send(AudioEvent::ServiceState {
                                dsp_active: dsp::is_dsp_active(),
                                dsp_node_id: find_dsp_node_id(&snap),
                                guard_active: dsp::is_guard_active(),
                            });
                            let _ = evt_tx.send(AudioEvent::Snapshot(snap));
                            last_poll = Instant::now();
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if last_poll.elapsed() >= Duration::from_millis(1200) {
                            let snap = pipewire::fetch_snapshot();
                            let _ = evt_tx.send(AudioEvent::ServiceState {
                                dsp_active: dsp::is_dsp_active(),
                                dsp_node_id: find_dsp_node_id(&snap),
                                guard_active: dsp::is_guard_active(),
                            });
                            let _ = evt_tx.send(AudioEvent::Snapshot(snap));
                            last_poll = Instant::now();
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        // Do NOT stop EQ or Guard systemd services on GUI close —
                        // they keep running persistently in the background!
                        break;
                    }
                }
            }
        });

        Self {
            connected: false,
            master_volume: 0.78,
            master_muted: false,
            balance: config.balance,
            bass_db: config.dsp_bass_db,
            air_db: config.dsp_air_db,
            preamp_db: config.dsp_preamp_db,
            auto_preamp: config.dsp_auto_preamp,
            eq_enabled: config.dsp_enabled,
            dsp_running: false,
            guard_running: false,
            dsp_node_id: None,
            active_preset_idx: config.dsp_preset_idx.min(EQ_PRESETS.len() - 1),
            eq_bands: config.dsp_eq_bands,
            devices: mock_devices(),
            streams: mock_streams(),
            recording_streams: Vec::new(),
            meter_levels: [
                0.32, 0.54, 0.71, 0.60, 0.45, 0.50, 0.68, 0.74, 0.56, 0.40, 0.62, 0.72, 0.52, 0.34,
            ],
            peak_holds: [
                0.38, 0.60, 0.78, 0.66, 0.52, 0.56, 0.74, 0.80, 0.62, 0.48, 0.68, 0.78, 0.60, 0.42,
            ],
            bt_autoswitch_disabled: None,
            status_toast: None,
            preferred_output_node: config.preferred_output_node.clone(),
            preferred_input_node: config.preferred_input_node.clone(),
            using_fallback_output: false,
            active_eq_device_node: None,
            device_eq_profiles: config.device_eq_profiles.clone(),
            device_preferences: config.device_preferences.clone(),
            routing_scenes: config.routing_scenes.clone(),
            active_scene_name: config.active_scene_name.clone(),
            pinned_streams: config.pinned_streams.clone(),
            seen_bt_nodes: std::collections::HashSet::new(),
            spectrum: LiveSpectrum::start(config.animate_meters),
            last_dsp_target_node: None,
            last_local_change: HashMap::new(),
            last_volume_send: HashMap::new(),
            last_balance_send: Instant::now(),
            last_dsp_push: Instant::now(),
            dsp_dirty: false,
            cmd_tx,
            evt_rx,
        }
    }

    pub fn dsp_params(&self) -> DspParams {
        DspParams {
            bands: self.eq_bands,
            preamp_db: self.preamp_db,
            bass_db: self.bass_db,
            air_db: self.air_db,
            auto_preamp: self.auto_preamp,
        }
    }

    pub fn snapshot_eq_profile(&self) -> DeviceEqProfile {
        DeviceEqProfile {
            preset_idx: self.active_preset_idx,
            bands: self.eq_bands,
            preamp_db: self.preamp_db,
            bass_db: self.bass_db,
            air_db: self.air_db,
            auto_preamp: self.auto_preamp,
        }
    }

    pub fn save_current_device_eq_profile(&mut self) {
        if let Some(node) = self
            .active_eq_device_node
            .clone()
            .or_else(|| self.current_hw_target())
        {
            self.active_eq_device_node = Some(node.clone());
            self.device_eq_profiles
                .insert(node, self.snapshot_eq_profile());
        }
    }

    pub fn set_meters_enabled(&self, enabled: bool) {
        self.spectrum.set_enabled(enabled);
    }

    pub fn current_hw_target_name(&self) -> Option<String> {
        self.current_hw_target()
            .and_then(|node| {
                self.devices
                    .iter()
                    .find(|d| d.node_name == node)
                    .map(|d| d.name.clone())
            })
    }

    fn current_hw_target(&self) -> Option<String> {
        // 1. Prefer locked output device if it is currently connected!
        if let Some(ref pref) = self.preferred_output_node {
            if pref != DSP_SINK_NAME
                && self
                    .devices
                    .iter()
                    .any(|d| d.kind == DeviceKind::Output && &d.node_name == pref)
            {
                return Some(pref.clone());
            }
        }
        // 2. Otherwise gracefully fall back to the active default (or first connected physical sink).
        self.devices
            .iter()
            .find(|d| {
                d.kind == DeviceKind::Output && d.is_default && d.node_name != DSP_SINK_NAME
            })
            .or_else(|| {
                self.devices
                    .iter()
                    .find(|d| d.kind == DeviceKind::Output && d.node_name != DSP_SINK_NAME)
            })
            .map(|d| d.node_name.clone())
    }

    pub fn mark_dsp_dirty(&mut self) {
        self.dsp_dirty = true;
    }

    pub fn flush_dsp_if_needed(&mut self) {
        if !self.dsp_dirty || !self.dsp_running {
            return;
        }
        if self.last_dsp_push.elapsed() < Duration::from_millis(65) {
            return;
        }
        if let Some(node_id) = self.dsp_node_id {
            let _ = self.cmd_tx.send(AudioCommand::UpdateDspLive {
                dsp_node_id: node_id,
                params: self.dsp_params(),
                target_sink_name: self.current_hw_target(),
            });
            self.last_dsp_push = Instant::now();
            self.dsp_dirty = false;
        }
    }

    pub fn set_dsp_enabled(&mut self, enabled: bool, now: f64) {
        self.eq_enabled = enabled;
        if !self.connected {
            self.notify(
                if enabled {
                    "EQ armed (starts when PipeWire connects)"
                } else {
                    "EQ bypassed"
                },
                now,
            );
            return;
        }
        if enabled {
            let target_hw = self.current_hw_target();
            let _ = self.cmd_tx.send(AudioCommand::StartDsp {
                params: self.dsp_params(),
                target_sink_name: target_hw,
            });
            self.notify("Starting persistent EQ service...", now);
        } else {
            let restore = self
                .preferred_output_node
                .clone()
                .filter(|n| n != DSP_SINK_NAME);
            let _ = self
                .cmd_tx
                .send(AudioCommand::StopDsp { restore_sink_name: restore });
        }
    }

    pub fn set_guard_enabled(&mut self, enabled: bool) {
        self.guard_running = enabled;
        let _ = self.cmd_tx.send(AudioCommand::SetGuardEnabled(enabled));
    }

    pub fn restart_dsp_target(&mut self, target_sink_name: String) {
        if self.connected && self.eq_enabled && target_sink_name != DSP_SINK_NAME {
            let _ = self.cmd_tx.send(AudioCommand::StartDsp {
                params: self.dsp_params(),
                target_sink_name: Some(target_sink_name),
            });
        }
    }

    pub fn poll_events(&mut self, now: f64, pin_out: bool, pin_in: bool) {
        let mut just_connected = false;
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                AudioEvent::Notice(msg) => self.notify(msg, now),
                AudioEvent::ServiceState {
                    dsp_active,
                    dsp_node_id,
                    guard_active,
                } => {
                    self.dsp_running = dsp_active;
                    self.dsp_node_id = dsp_node_id;
                    self.guard_running = guard_active;
                }
                AudioEvent::Snapshot(Some(mut snap)) => {
                    if !self.connected {
                        just_connected = true;
                    }
                    self.connected = true;
                    if snap.bt_autoswitch_disabled.is_some() {
                        self.bt_autoswitch_disabled = snap.bt_autoswitch_disabled;
                    }
                    if let Some(dsp_dev) = snap
                        .devices
                        .iter()
                        .find(|d| d.node_name == DSP_SINK_NAME)
                    {
                        self.dsp_node_id = Some(dsp_dev.id);
                    }

                    let now_inst = Instant::now();
                    for dev in &mut snap.devices {
                        if let Some(ts) = self.last_local_change.get(&dev.id) {
                            if now_inst.duration_since(*ts) < Duration::from_millis(650) {
                                if let Some(prev) = self.devices.iter().find(|p| p.id == dev.id) {
                                    dev.volume = prev.volume;
                                    dev.muted = prev.muted;
                                }
                            }
                        }
                    }

                    // Enforce locked preferred output — OR cleanly fall back if BT/device disconnected!
                    let preferred_connected = self.preferred_output_node.as_deref().map(|pref| {
                        snap.devices
                            .iter()
                            .any(|d| d.kind == DeviceKind::Output && d.node_name == pref)
                    });
                    let was_fallback = self.using_fallback_output;
                    self.using_fallback_output = preferred_connected == Some(false);

                    let fallback_hw = snap
                        .devices
                        .iter()
                        .find(|d| {
                            d.kind == DeviceKind::Output
                                && d.is_default
                                && d.node_name != DSP_SINK_NAME
                        })
                        .or_else(|| {
                            snap.devices
                                .iter()
                                .find(|d| d.kind == DeviceKind::Output && d.node_name != DSP_SINK_NAME)
                        })
                        .map(|d| (d.id, d.node_name.clone(), d.name.clone()));

                    if self.using_fallback_output {
                        if let Some((fb_id, ref fb_node, ref fb_name)) = fallback_hw {
                            if !was_fallback {
                                self.notify(
                                    format!("Locked device offline — fallback -> {fb_name}"),
                                    now,
                                );
                            }
                            if self.dsp_running && self.last_dsp_target_node.as_deref() != Some(fb_node.as_str()) {
                                self.last_dsp_target_node = Some(fb_node.clone());
                                let _ = self.cmd_tx.send(AudioCommand::StartDsp {
                                    params: self.dsp_params(),
                                    target_sink_name: Some(fb_node.clone()),
                                });
                            } else if !self.dsp_running {
                                let fb_is_default = snap
                                    .devices
                                    .iter()
                                    .find(|d| d.id == fb_id)
                                    .map(|d| d.is_default)
                                    .unwrap_or(true);
                                if !fb_is_default {
                                    let _ = self.cmd_tx.send(AudioCommand::SetDefault {
                                        node_id: fb_id,
                                    });
                                }
                            }
                        }
                    } else {
                        // Locked device IS connected — restore it if we were on fallback!
                        if was_fallback {
                            if let Some(ref pref_name) = self.preferred_output_node.clone() {
                                self.notify("Locked device reconnected — restoring", now);
                                if self.dsp_running {
                                    self.last_dsp_target_node = Some(pref_name.clone());
                                    let _ = self.cmd_tx.send(AudioCommand::StartDsp {
                                        params: self.dsp_params(),
                                        target_sink_name: Some(pref_name.clone()),
                                    });
                                }
                            }
                        }
                        if pin_out {
                            let desired_out_node = if self.dsp_running {
                                Some(DSP_SINK_NAME)
                            } else {
                                self.preferred_output_node.as_deref()
                            };
                            if let Some(want) = desired_out_node {
                                if let Some(target_dev) = snap
                                    .devices
                                    .iter()
                                    .find(|d| d.kind == DeviceKind::Output && d.node_name == want)
                                {
                                    if !target_dev.is_default {
                                        let _ = self.cmd_tx.send(AudioCommand::SetDefault {
                                            node_id: target_dev.id,
                                        });
                                    }
                                }
                            }
                        }
                    }

                    // Enforce locked mic only when connected (otherwise let system default stand)
                    if pin_in {
                        if let Some(want) = self.preferred_input_node.as_deref() {
                            if let Some(target_dev) = snap
                                .devices
                                .iter()
                                .find(|d| d.kind == DeviceKind::Input && d.node_name == want)
                            {
                                if !target_dev.is_default {
                                    let _ = self.cmd_tx.send(AudioCommand::SetDefault {
                                        node_id: target_dev.id,
                                    });
                                }
                            }
                        }
                    }

                    for st in &mut snap.streams {
                        if let Some(ts) = self.last_local_change.get(&st.id) {
                            if now_inst.duration_since(*ts) < Duration::from_millis(650) {
                                if let Some(prev) = self.streams.iter().find(|p| p.id == st.id) {
                                    st.volume = prev.volume;
                                    st.muted = prev.muted;
                                    st.target_device_id = prev.target_device_id;
                                }
                            }
                        }
                        if let Some(pinned_sink_name) = self.pinned_streams.get(&st.app_name) {
                            st.pinned_to_target = true;
                            if let Some(target_dev) = snap
                                .devices
                                .iter()
                                .find(|d| d.kind == DeviceKind::Output && &d.node_name == pinned_sink_name)
                            {
                                if st.target_device_id != target_dev.id {
                                    let _ = self.cmd_tx.send(AudioCommand::MoveStream {
                                        serial: st.serial,
                                        app_name: st.app_name.clone(),
                                        target_sink_name: pinned_sink_name.clone(),
                                    });
                                    st.target_device_id = target_dev.id;
                                }
                            }
                        }
                    }

                    self.devices = snap.devices;
                    self.streams = snap.streams;
                    self.recording_streams = snap.recording_streams;

                    // Auto-restore saved codec & volume whenever a Bluetooth output device connects!
                    let current_bt: std::collections::HashSet<String> = self
                        .devices
                        .iter()
                        .filter(|d| d.kind == DeviceKind::Output && d.is_bluetooth)
                        .map(|d| d.node_name.clone())
                        .collect();
                    let newly_connected: Vec<String> = current_bt
                        .difference(&self.seen_bt_nodes)
                        .cloned()
                        .collect();
                    self.seen_bt_nodes = current_bt;
                    for node_name in newly_connected {
                        if let Some(pref) = self.device_preferences.get(&node_name).cloned() {
                            if let Some(dev) = self.devices.iter().find(|d| d.node_name == node_name)
                            {
                                if let Some(ref prof_name) = pref.preferred_profile_name {
                                    if let Some(prof) = dev
                                        .available_profiles
                                        .iter()
                                        .find(|p| &p.name == prof_name)
                                    {
                                        if dev.active_profile_idx != Some(prof.index) {
                                            if let Some(cid) = dev.card_id {
                                                let _ = self.cmd_tx.send(AudioCommand::SetProfile {
                                                    card_id: cid,
                                                    profile_index: prof.index,
                                                });
                                            }
                                        }
                                    }
                                }
                                if let Some(vol) = pref.preferred_volume {
                                    let _ = self.cmd_tx.send(AudioCommand::SetVolume {
                                        node_id: dev.id,
                                        volume: vol,
                                    });
                                }
                            }
                        }
                    }

                    if let Some((v, m)) = self.default_output().map(|o| (o.volume, o.muted)) {
                        self.master_volume = v;
                        self.master_muted = m;
                    }
                }
                AudioEvent::Snapshot(None) => {
                    if self.connected {
                        self.connected = false;
                        self.notify("PipeWire disconnected — showing preview", now);
                    }
                }
            }
        }

        // Auto-switch per-device EQ profile whenever the active physical output changes!
        if let Some(hw_node) = self.current_hw_target() {
            if self.active_eq_device_node.as_deref() != Some(hw_node.as_str()) {
                let prev = self.active_eq_device_node.replace(hw_node.clone());
                if let Some(prof) = self.device_eq_profiles.get(&hw_node).cloned() {
                    self.active_preset_idx = prof.preset_idx.min(EQ_PRESETS.len() - 1);
                    self.eq_bands = prof.bands;
                    self.preamp_db = prof.preamp_db;
                    self.bass_db = prof.bass_db;
                    self.air_db = prof.air_db;
                    self.auto_preamp = prof.auto_preamp;
                    self.mark_dsp_dirty();
                    if prev.is_some() {
                        let nice = self
                            .devices
                            .iter()
                            .find(|d| d.node_name == hw_node)
                            .map(|d| d.name.clone())
                            .unwrap_or(hw_node);
                        self.notify(format!("EQ profile loaded -> {nice}"), now);
                    }
                }
            }
        }

        // Sync UI toggle with real background EQ state on first connect
        if just_connected {
            if self.eq_enabled && !self.dsp_running {
                self.set_dsp_enabled(true, now);
            } else if self.dsp_running {
                self.eq_enabled = true;
            }
        }
        self.flush_dsp_if_needed();
    }

    pub fn send_volume(&mut self, node_id: u32, volume: f32, force: bool) {
        self.last_local_change.insert(node_id, Instant::now());
        let mut dev_node_for_pref = None;
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == node_id) {
            d.volume = volume;
            if d.is_bluetooth && d.kind == DeviceKind::Output {
                dev_node_for_pref = Some(d.node_name.clone());
            }
        }
        if let Some(node_name) = dev_node_for_pref {
            self.device_preferences
                .entry(node_name)
                .or_default()
                .preferred_volume = Some(volume);
        }
        if let Some(s) = self.streams.iter_mut().find(|s| s.id == node_id) {
            s.volume = volume;
        }
        if let Some(r) = self.recording_streams.iter_mut().find(|r| r.id == node_id) {
            r.volume = volume;
        }
        if !self.connected {
            return;
        }
        let allow = force
            || self
                .last_volume_send
                .get(&node_id)
                .map(|t| t.elapsed() >= Duration::from_millis(38))
                .unwrap_or(true);
        if allow {
            self.last_volume_send.insert(node_id, Instant::now());
            let default_info = self
                .default_output()
                .map(|d| (d.id, d.node_name.clone()));
            if let Some((def_id, sink_node_name)) = default_info {
                if node_id == def_id && (self.balance - 0.5).abs() > 0.03 {
                    let _ = self.cmd_tx.send(AudioCommand::SetBalance {
                        sink_node_name,
                        volume,
                        balance: self.balance,
                    });
                    return;
                }
            }
            let _ = self.cmd_tx.send(AudioCommand::SetVolume { node_id, volume });
        }
    }

    pub fn send_balance(&mut self, balance: f32, force: bool) {
        self.balance = balance.clamp(0.0, 1.0);
        if !self.connected {
            return;
        }
        let allow = force || self.last_balance_send.elapsed() >= Duration::from_millis(40);
        if allow {
            if let Some((node_name, vol)) = self
                .default_output()
                .map(|d| (d.node_name.clone(), self.master_volume))
            {
                self.last_balance_send = Instant::now();
                let _ = self.cmd_tx.send(AudioCommand::SetBalance {
                    sink_node_name: node_name,
                    volume: vol,
                    balance: self.balance,
                });
            }
        }
    }

    pub fn send_mute(&mut self, node_id: u32, muted: bool) {
        self.last_local_change.insert(node_id, Instant::now());
        if let Some(d) = self.devices.iter_mut().find(|d| d.id == node_id) {
            d.muted = muted;
        }
        if let Some(s) = self.streams.iter_mut().find(|s| s.id == node_id) {
            s.muted = muted;
        }
        if let Some(r) = self.recording_streams.iter_mut().find(|r| r.id == node_id) {
            r.muted = muted;
        }
        if self.connected {
            let _ = self.cmd_tx.send(AudioCommand::SetMute { node_id, muted });
        }
    }

    pub fn set_default_device(&mut self, device_id: u32, kind: DeviceKind) {
        for dev in &mut self.devices {
            if dev.kind == kind {
                dev.is_default = dev.id == device_id;
            }
        }
        if kind == DeviceKind::Output {
            if let Some((v, m)) = self.default_output().map(|o| (o.volume, o.muted)) {
                self.master_volume = v;
                self.master_muted = m;
            }
        }
        if self.connected {
            let _ = self.cmd_tx.send(AudioCommand::SetDefault { node_id: device_id });
        }
    }

    pub fn lock_preferred_device(&mut self, node_name: String, kind: DeviceKind, now: f64) {
        match kind {
            DeviceKind::Output => {
                if node_name == DSP_SINK_NAME {
                    return;
                }
                self.preferred_output_node = Some(node_name.clone());
                if self.dsp_running {
                    self.restart_dsp_target(node_name);
                    self.notify("Preferred output locked & EQ re-targeted", now);
                } else {
                    if let Some(id) = self
                        .devices
                        .iter()
                        .find(|d| d.node_name == node_name)
                        .map(|d| d.id)
                    {
                        self.set_default_device(id, DeviceKind::Output);
                    }
                    self.notify("Preferred output locked", now);
                }
            }
            DeviceKind::Input => {
                self.preferred_input_node = Some(node_name.clone());
                if let Some(id) = self
                    .devices
                    .iter()
                    .find(|d| d.node_name == node_name)
                    .map(|d| d.id)
                {
                    self.set_default_device(id, DeviceKind::Input);
                }
                self.notify("Preferred mic locked", now);
            }
        }
    }

    pub fn set_profile(&mut self, device_id: u32, profile_index: i32, desc: String) {
        let mut card_id = None;
        let mut bt_save = None;
        if let Some(dev) = self.devices.iter_mut().find(|d| d.id == device_id) {
            dev.active_profile_idx = Some(profile_index);
            dev.profile = desc;
            card_id = dev.card_id;
            if dev.is_bluetooth {
                let p_name = dev
                    .available_profiles
                    .iter()
                    .find(|p| p.index == profile_index)
                    .map(|p| p.name.clone());
                bt_save = Some((dev.node_name.clone(), p_name));
            }
        }
        if let Some((node_name, Some(p_name))) = bt_save {
            self.device_preferences
                .entry(node_name)
                .or_default()
                .preferred_profile_name = Some(p_name);
        }
        if self.connected {
            if let Some(cid) = card_id {
                let _ = self.cmd_tx.send(AudioCommand::SetProfile {
                    card_id: cid,
                    profile_index,
                });
            }
        }
    }

    pub fn route_recording(&mut self, rec_id: u32, target_source_id: u32) {
        let Some(src_name) = self
            .devices
            .iter()
            .find(|d| d.id == target_source_id && d.kind == DeviceKind::Input)
            .map(|d| d.node_name.clone())
        else {
            return;
        };
        let mut payload = None;
        if let Some(r) = self.recording_streams.iter_mut().find(|r| r.id == rec_id) {
            r.source_device_id = target_source_id;
            payload = Some((r.serial, r.app_name.clone()));
        }
        if self.connected {
            if let Some((serial, app_name)) = payload {
                let _ = self.cmd_tx.send(AudioCommand::MoveRecording {
                    serial,
                    app_name,
                    target_source_name: src_name,
                });
            }
        }
    }

    /// Toggles a playback stream between EQ (`zeqon_dsp_sink`) and RAW (direct hardware output).
    /// Lets music get 10-band EQ while keeping voice calls clean and untouched.
    pub fn toggle_stream_eq(&mut self, stream_id: u32, now: f64) {
        let dsp_id = self
            .devices
            .iter()
            .find(|d| d.node_name == DSP_SINK_NAME)
            .map(|d| d.id);
        let raw_hw_id = self
            .current_hw_target()
            .and_then(|n| {
                self.devices
                    .iter()
                    .find(|d| d.kind == DeviceKind::Output && d.node_name == n)
                    .map(|d| d.id)
            });

        let cur_target = self
            .streams
            .iter()
            .find(|s| s.id == stream_id)
            .map(|s| s.target_device_id);
        let Some(cur_id) = cur_target else {
            return;
        };

        let on_dsp = dsp_id == Some(cur_id);
        if on_dsp {
            if let Some(hw_id) = raw_hw_id {
                self.route_stream(stream_id, hw_id);
                self.notify("Stream -> RAW (direct hardware, EQ bypassed)", now);
            }
        } else if let Some(d_id) = dsp_id {
            self.route_stream(stream_id, d_id);
            self.notify("Stream -> EQ (routed through Zeqon 10-band EQ)", now);
        } else {
            self.notify("Turn EQ ON first to route apps through EQ", now);
        }
    }

    pub fn save_scene(&mut self, name: String, bt_lock: bool, now: f64) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let scene = RoutingScene {
            name: trimmed.clone(),
            default_output_node: self.current_hw_target(),
            default_input_node: self
                .preferred_input_node
                .clone()
                .or_else(|| self.default_input().map(|d| d.node_name.clone())),
            bt_lock,
            eq_enabled: self.eq_enabled,
            eq_preset_idx: self.active_preset_idx,
            pinned_streams: self.pinned_streams.clone(),
        };
        if let Some(existing) = self.routing_scenes.iter_mut().find(|s| s.name == trimmed) {
            *existing = scene;
        } else {
            self.routing_scenes.push(scene);
        }
        self.active_scene_name = Some(trimmed.clone());
        self.notify(format!("Scene saved: {trimmed}"), now);
    }

    pub fn apply_scene(&mut self, idx: usize, now: f64) {
        let Some(scene) = self.routing_scenes.get(idx).cloned() else {
            return;
        };
        self.pinned_streams = scene.pinned_streams;
        if let Some(ref out_n) = scene.default_output_node {
            self.preferred_output_node = Some(out_n.clone());
        }
        if let Some(ref in_n) = scene.default_input_node {
            self.preferred_input_node = Some(in_n.clone());
        }
        self.set_bt_lock(scene.bt_lock, now);
        self.apply_preset(scene.eq_preset_idx);
        if scene.eq_enabled != self.eq_enabled {
            self.set_dsp_enabled(scene.eq_enabled, now);
        } else if !scene.eq_enabled {
            if let Some(ref out_n) = scene.default_output_node {
                if let Some(id) = self
                    .devices
                    .iter()
                    .find(|d| d.node_name == *out_n)
                    .map(|d| d.id)
                {
                    self.set_default_device(id, DeviceKind::Output);
                }
            }
        }
        self.active_scene_name = Some(scene.name.clone());
        self.notify(format!("Scene active: {}", scene.name), now);
    }

    pub fn delete_scene(&mut self, idx: usize) {
        if idx < self.routing_scenes.len() {
            let removed = self.routing_scenes.remove(idx);
            if self.active_scene_name.as_deref() == Some(removed.name.as_str()) {
                self.active_scene_name = None;
            }
        }
    }

    pub fn route_stream(&mut self, stream_id: u32, target_sink_id: u32) {
        let target_info = self
            .devices
            .iter()
            .find(|d| d.id == target_sink_id)
            .map(|d| d.node_name.clone());
        let Some(sink_name) = target_info else {
            return;
        };

        let mut cmd_payload = None;
        if let Some(st) = self.streams.iter_mut().find(|s| s.id == stream_id) {
            st.target_device_id = target_sink_id;
            if st.pinned_to_target {
                self.pinned_streams
                    .insert(st.app_name.clone(), sink_name.clone());
            }
            cmd_payload = Some((st.serial, st.app_name.clone()));
        }
        if self.connected {
            if let Some((serial, app_name)) = cmd_payload {
                let _ = self.cmd_tx.send(AudioCommand::MoveStream {
                    serial,
                    app_name,
                    target_sink_name: sink_name,
                });
            }
        }
    }

    pub fn toggle_pin_stream(&mut self, stream_id: u32) {
        let mut pin_info = None;
        if let Some(st) = self.streams.iter_mut().find(|s| s.id == stream_id) {
            st.pinned_to_target = !st.pinned_to_target;
            pin_info = Some((st.app_name.clone(), st.pinned_to_target, st.target_device_id));
        }
        if let Some((app, pinned, target_id)) = pin_info {
            if pinned {
                if let Some(dev) = self.devices.iter().find(|d| d.id == target_id) {
                    self.pinned_streams.insert(app, dev.node_name.clone());
                }
            } else {
                self.pinned_streams.remove(&app);
            }
        }
    }

    pub fn set_bt_lock(&mut self, disabled: bool, now: f64) {
        self.bt_autoswitch_disabled = Some(disabled);
        if self.connected {
            let _ = self.cmd_tx.send(AudioCommand::SetBtAutoswitchDisabled(disabled));
        } else {
            self.notify(
                if disabled {
                    "BT Lock enabled (will apply when PipeWire connects)"
                } else {
                    "BT Lock disabled"
                },
                now,
            );
        }
    }

    pub fn refresh_now(&self) {
        let _ = self.cmd_tx.send(AudioCommand::RefreshNow);
    }

    pub fn default_output(&self) -> Option<&AudioDevice> {
        self.devices
            .iter()
            .find(|d| d.kind == DeviceKind::Output && d.is_default)
            .or_else(|| self.devices.iter().find(|d| d.kind == DeviceKind::Output))
    }

    pub fn default_input(&self) -> Option<&AudioDevice> {
        self.devices
            .iter()
            .find(|d| d.kind == DeviceKind::Input && d.is_default)
            .or_else(|| self.devices.iter().find(|d| d.kind == DeviceKind::Input))
    }

    pub fn cycle_output(&mut self, now: f64) {
        let outputs: Vec<(u32, String)> = self
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Output && d.node_name != DSP_SINK_NAME)
            .map(|d| (d.id, d.name.clone()))
            .collect();
        if outputs.is_empty() {
            return;
        }
        let cur_idx = self
            .default_output()
            .and_then(|d| outputs.iter().position(|(id, _)| *id == d.id))
            .unwrap_or(0);
        let (next_id, next_name) = outputs[(cur_idx + 1) % outputs.len()].clone();
        self.set_default_device(next_id, DeviceKind::Output);
        self.notify(format!("Default out -> {next_name}"), now);
    }

    pub fn apply_preset(&mut self, idx: usize) {
        if let Some(preset) = EQ_PRESETS.get(idx) {
            self.active_preset_idx = idx;
            self.eq_bands = preset.bands;
            self.mark_dsp_dirty();
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>, now: f64) {
        self.status_toast = Some((msg.into(), now + 2.8));
    }

    pub fn step_meters(&mut self, _time: f64, animate: bool) {
        self.spectrum.set_enabled(animate);
        let live = self.spectrum.latest();
        let has_live_signal = self.connected && animate;
        for i in 0..14 {
            let target = if !animate || self.master_muted {
                0.0
            } else if has_live_signal {
                live[i]
            } else {
                // Safe offline preview bar shape when PipeWire is unreachable
                let band_idx = ((i as f32 / 13.0) * 9.0).round() as usize;
                let eq_boost = (self.eq_bands[band_idx] / 24.0).clamp(-0.25, 0.35);
                ((0.35 + eq_boost) * self.master_volume.clamp(0.0, 1.0)).clamp(0.0, 0.9)
            };

            let lerp = if target > self.meter_levels[i] { 0.45 } else { 0.16 };
            self.meter_levels[i] += (target - self.meter_levels[i]) * lerp;

            if self.meter_levels[i] >= self.peak_holds[i] {
                self.peak_holds[i] = self.meter_levels[i];
            } else {
                self.peak_holds[i] = (self.peak_holds[i] - 0.012).max(self.meter_levels[i]);
            }
        }
    }
}

fn find_dsp_node_id(snap: &Option<PipeWireSnapshot>) -> Option<u32> {
    snap.as_ref().and_then(|s| {
        s.devices
            .iter()
            .find(|d| d.node_name == DSP_SINK_NAME)
            .map(|d| d.id)
    })
}

fn mock_devices() -> Vec<AudioDevice> {
    vec![
        AudioDevice {
            id: 1,
            card_id: Some(100),
            node_name: "bluez_output.mock".into(),
            code: "BT-OUT".into(),
            name: "WH-1000XM5 (Preview)".into(),
            kind: DeviceKind::Output,
            volume: 0.78,
            muted: false,
            is_default: true,
            is_bluetooth: true,
            active_profile_idx: Some(1),
            profile: "A2DP · LDAC".into(),
            available_profiles: vec![
                AudioProfile { index: 1, name: "a2dp-sink-ldac".into(), description: "A2DP · LDAC".into(), codec_label: "LDAC".into() },
                AudioProfile { index: 2, name: "a2dp-sink".into(), description: "A2DP · SBC".into(), codec_label: "SBC".into() },
                AudioProfile { index: 3, name: "a2dp-sink-sbc_xq".into(), description: "A2DP · SBC-XQ".into(), codec_label: "SBC-XQ".into() },
                AudioProfile { index: 4, name: "headset-head-unit".into(), description: "HFP/HSP · CVSD".into(), codec_label: "CVSD".into() },
            ],
        },
        AudioDevice {
            id: 2,
            card_id: Some(101),
            node_name: "alsa_output.mock".into(),
            code: "SPKR".into(),
            name: "Desk Monitors (Preview)".into(),
            kind: DeviceKind::Output,
            volume: 0.52,
            muted: false,
            is_default: false,
            is_bluetooth: false,
            active_profile_idx: Some(1),
            profile: "Analog Stereo".into(),
            available_profiles: vec![
                AudioProfile { index: 1, name: "analog-stereo".into(), description: "Analog Stereo".into(), codec_label: "ANALOG".into() },
            ],
        },
        AudioDevice {
            id: 10,
            card_id: Some(102),
            node_name: "alsa_input.mock".into(),
            code: "MIC".into(),
            name: "USB Mic (Preview)".into(),
            kind: DeviceKind::Input,
            volume: 0.84,
            muted: false,
            is_default: true,
            is_bluetooth: false,
            active_profile_idx: Some(1),
            profile: "Mono Input".into(),
            available_profiles: vec![
                AudioProfile { index: 1, name: "mono".into(), description: "Mono Input".into(), codec_label: "MONO".into() },
            ],
        },
    ]
}

fn mock_streams() -> Vec<AudioStream> {
    vec![
        AudioStream {
            id: 101,
            serial: None,
            app_name: "Discord".into(),
            media_role: "Communication".into(),
            volume: 0.64,
            muted: false,
            target_device_id: 1,
            pinned_to_target: true,
        },
        AudioStream {
            id: 102,
            serial: None,
            app_name: "Firefox".into(),
            media_role: "Video".into(),
            volume: 0.72,
            muted: false,
            target_device_id: 1,
            pinned_to_target: false,
        },
    ]
}
