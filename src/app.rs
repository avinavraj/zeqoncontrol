use crate::dsp::DSP_SINK_NAME;
use crate::model::{AudioState, DeviceKind, EQ_LABELS, EQ_PRESETS};
use crate::theme::{AppConfig, ThemeId, ThemePalette};
use crate::widgets::{
    HardwareIcon, hardware_tile, icon_button, led_eq_display, led_spectrum_display, linear_fader,
    pill_toggle, preset_matrix, rotary_knob, vent_strip, vertical_eq_fader,
};
use egui::{Align2, Color32, CornerRadius, Pos2, RichText, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Deck,
    Eq,
    Streams,
    Settings,
}

pub struct ZeqonApp {
    pub config: AppConfig,
    pub audio: AudioState,
    pub view: ActiveView,
    pub scene_draft: String,
    pub save_status: Option<String>,
}

impl ZeqonApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.style_of(egui::Theme::Dark)).clone();
        style.visuals.window_fill = ThemePalette::CHASSIS_BG;
        style.visuals.panel_fill = ThemePalette::CHASSIS_BG;
        style.visuals.override_text_color = Some(ThemePalette::TEXT_PRIMARY);
        style.spacing.item_spacing = Vec2::new(7.0, 7.0);
        style.spacing.button_padding = Vec2::new(8.0, 5.0);
        cc.egui_ctx.set_style_of(egui::Theme::Dark, style);
        cc.egui_ctx.set_theme(egui::Theme::Dark);

        let config = AppConfig::load();
        let audio = AudioState::new(&config);

        Self {
            config,
            audio,
            view: ActiveView::Deck,
            scene_draft: String::new(),
            save_status: None,
        }
    }

    fn max_vol(&self) -> f32 {
        if self.config.allow_overdrive { 1.5 } else { 1.0 }
    }

    fn palette(&self) -> ThemePalette {
        self.config.theme.palette()
    }

    fn sync_dsp_to_config(&mut self) {
        self.audio.save_current_device_eq_profile();
        self.config.dsp_enabled = self.audio.eq_enabled;
        self.config.dsp_preset_idx = self.audio.active_preset_idx;
        self.config.dsp_eq_bands = self.audio.eq_bands;
        self.config.dsp_preamp_db = self.audio.preamp_db;
        self.config.dsp_bass_db = self.audio.bass_db;
        self.config.dsp_air_db = self.audio.air_db;
        self.config.dsp_auto_preamp = self.audio.auto_preamp;
        self.config.preferred_output_node = self.audio.preferred_output_node.clone();
        self.config.preferred_input_node = self.audio.preferred_input_node.clone();
        self.config.pinned_streams = self.audio.pinned_streams.clone();
        self.config.device_eq_profiles = self.audio.device_eq_profiles.clone();
        self.config.device_preferences = self.audio.device_preferences.clone();
        self.config.routing_scenes = self.audio.routing_scenes.clone();
        self.config.active_scene_name = self.audio.active_scene_name.clone();
        self.config.balance = self.audio.balance;
    }

    fn persist_config(&mut self) {
        self.sync_dsp_to_config();
        match self.config.save() {
            Ok(()) => self.save_status = Some("Saved config.json".into()),
            Err(err) => self.save_status = Some(format!("Save failed: {err}")),
        }
    }
}

impl eframe::App for ZeqonApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = ui.ctx().input(|i| i.time);
        self.audio
            .poll_events(now, self.config.pin_default_output, self.config.pin_default_input);
        self.audio.step_meters(now, self.config.animate_meters);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(
            if self.config.animate_meters { 33 } else { 250 },
        ));

        let palette = self.palette();
        let glow = self.config.glow_intensity;
        let screws = self.config.show_screws;

        // Keyboard-only hotkeys (ignored while typing inside a text field)
        let typing = ui.ctx().egui_wants_keyboard_input();
        if !typing {
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::Num1)) {
                self.view = ActiveView::Deck;
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::Num2)) {
                self.view = ActiveView::Eq;
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::Num3)) {
                self.view = ActiveView::Streams;
                self.audio.refresh_now();
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::Num4)) {
                self.view = ActiveView::Settings;
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::M)) {
                let next = !self.audio.master_muted;
                self.audio.master_muted = next;
                if let Some(d) = self.audio.default_output().map(|d| d.id) {
                    self.audio.send_mute(d, next);
                }
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::E)) {
                let next = !self.audio.eq_enabled;
                self.audio.set_dsp_enabled(next, now);
                self.persist_config();
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::B)) {
                let next = !self
                    .audio
                    .bt_autoswitch_disabled
                    .unwrap_or(self.config.lock_bt_profile);
                self.config.lock_bt_profile = next;
                self.persist_config();
                self.audio.set_bt_lock(next, now);
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                let next = (self.audio.master_volume + 0.05).clamp(0.0, self.max_vol());
                self.audio.master_volume = next;
                if let Some(d) = self.audio.default_output().map(|d| d.id) {
                    self.audio.send_volume(d, next, true);
                }
            } else if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                let next = (self.audio.master_volume - 0.05).clamp(0.0, self.max_vol());
                self.audio.master_volume = next;
                if let Some(d) = self.audio.default_output().map(|d| d.id) {
                    self.audio.send_volume(d, next, true);
                }
            }
        }

        if let Some((_, until)) = &self.audio.status_toast {
            if now > *until {
                self.audio.status_toast = None;
            }
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(ThemePalette::CHASSIS_BG)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                let full_w = ui.available_width();

                // Header strip: Navbar controls on LEFT top, brand + live status on RIGHT
                hardware_tile(ui, Some(Vec2::new(full_w, 42.0)), false, 8.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if nav_tab(ui, Vec2::new(48.0, 24.0), "DECK", self.view == ActiveView::Deck, palette, glow)
                            .clicked()
                        {
                            self.view = ActiveView::Deck;
                        }
                        if nav_tab(ui, Vec2::new(38.0, 24.0), "EQ", self.view == ActiveView::Eq, palette, glow)
                            .clicked()
                        {
                            self.view = ActiveView::Eq;
                        }
                        if nav_tab(ui, Vec2::new(72.0, 24.0), "PLAYBACK", self.view == ActiveView::Streams, palette, glow)
                            .clicked()
                        {
                            self.view = ActiveView::Streams;
                            self.audio.refresh_now();
                        }
                        if nav_tab(ui, Vec2::new(42.0, 24.0), "SET", self.view == ActiveView::Settings, palette, glow)
                            .clicked()
                        {
                            self.view = ActiveView::Settings;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (dot_r, _) =
                                ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                            let p = ui.painter();
                            let dot_col = if self.audio.connected {
                                palette.led_peak
                            } else {
                                ThemePalette::warn_color()
                            };
                            p.circle_filled(
                                dot_r.center(),
                                5.5,
                                Color32::from_rgba_unmultiplied(
                                    dot_col.r(),
                                    dot_col.g(),
                                    dot_col.b(),
                                    70,
                                ),
                            );
                            p.circle_filled(dot_r.center(), 2.8, dot_col);

                            ui.label(
                                RichText::new("ZEQON")
                                    .font(ThemePalette::mono(12.0))
                                    .color(ThemePalette::TEXT_PRIMARY),
                            );
                        });
                    });
                });

                ui.add_space(7.0);

                match self.view {
                    ActiveView::Deck => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let w = ui.available_width();
                                self.render_deck(ui, w, palette, glow, screws, now);
                            });
                    }
                    ActiveView::Eq => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.render_eq(ui, palette, glow, screws, now);
                            });
                    }
                    ActiveView::Streams => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.render_streams(ui, palette, glow, screws, now);
                            });
                    }
                    ActiveView::Settings => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.render_settings(ui, palette, glow, screws);
                            });
                    }
                }

                if let Some((msg, _)) = &self.audio.status_toast {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(ThemePalette::WELL_BG)
                        .stroke(Stroke::new(1.0, palette.led_core.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(msg)
                                        .font(ThemePalette::mono(9.5))
                                        .color(palette.led_peak),
                                )
                                .truncate(),
                            );
                        });
                }
            });
    }
}

fn nav_tab(
    ui: &mut egui::Ui,
    size: Vec2,
    text: &str,
    active: bool,
    palette: ThemePalette,
    glow: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect.expand(1.0), CornerRadius::same(6), palette.glow(glow, 38));
    }
    p.rect_filled(
        rect,
        CornerRadius::same(6),
        if active {
            ThemePalette::WELL_BG
        } else if resp.hovered() {
            ThemePalette::BTN_TOP
        } else {
            ThemePalette::BTN_BOTTOM
        },
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(
            1.0,
            if active {
                palette.led_core
            } else {
                ThemePalette::TILE_BORDER
            },
        ),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        ThemePalette::mono(9.5),
        if active {
            palette.led_peak
        } else {
            ThemePalette::TEXT_MUTED
        },
    );
    resp
}

impl ZeqonApp {
    fn render_deck(
        &mut self,
        ui: &mut egui::Ui,
        full_w: f32,
        palette: ThemePalette,
        glow: f32,
        screws: bool,
        now: f64,
    ) {
        let gap = 7.0;
        let avail_h = ui.available_height();

        let r1_h = 128.0;
        let r2_h = 124.0;
        let r3_h = 120.0;
        let r4_h = 108.0;
        let fixed_total = r1_h + r2_h + r3_h + r4_h + gap * 4.0;
        let meter_tile_h = (avail_h - fixed_total).clamp(112.0, 220.0);

        let default_out = self.audio.default_output().cloned();
        let default_in = self.audio.default_input().cloned();
        let bt_locked = self
            .audio
            .bt_autoswitch_disabled
            .unwrap_or(self.config.lock_bt_profile);

        // Device whose real codecs/profiles we show (works even when virtual EQ sink is active)
        let codec_device = default_out
            .as_ref()
            .filter(|d| !d.available_profiles.is_empty() && d.node_name != DSP_SINK_NAME)
            .cloned()
            .or_else(|| {
                self.audio
                    .devices
                    .iter()
                    .find(|d| {
                        d.kind == DeviceKind::Output
                            && d.is_bluetooth
                            && !d.available_profiles.is_empty()
                    })
                    .cloned()
            });

        // ROW 1: Master Knob (left) + Output Status Strip & Main Output Fader (right)
        let knob_w = (full_w * 0.25).clamp(116.0, 144.0);
        let r1_right_w = (full_w - knob_w - gap).max(180.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            hardware_tile(ui, Some(Vec2::new(knob_w, r1_h)), screws, 9.0, |ui| {
                ui.vertical_centered(|ui| {
                    let pct = if self.audio.master_muted {
                        "MUTE".to_string()
                    } else {
                        format!("{}%", (self.audio.master_volume * 100.0).round() as i32)
                    };
                    let mut vol = self.audio.master_volume;
                    let max_v = self.max_vol();
                    let resp = rotary_knob(
                        ui,
                        &mut vol,
                        0.0..=max_v,
                        0.75,
                        "MASTER",
                        &pct,
                        72.0,
                        palette,
                        glow,
                        false,
                    );
                    if resp.changed() || resp.drag_stopped() {
                        let prev = self.audio.master_volume;
                        self.audio.master_volume = vol;
                        if prev <= 1.0 && vol > 1.0 {
                            self.audio.notify(
                                "⚠ Overdrive >100% — audio may clip or damage speakers/hearing",
                                now,
                            );
                        }
                        if let Some(ref d) = default_out {
                            self.audio.send_volume(d.id, vol, resp.drag_stopped());
                        }
                    }
                });
            });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = gap;

                hardware_tile(ui, Some(Vec2::new(r1_right_w, 58.0)), false, 9.0, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let (dev_code, dev_name, profile, is_bt) = match &default_out {
                        Some(d) => (d.code.as_str(), d.name.as_str(), d.profile.as_str(), d.is_bluetooth),
                        None => ("NONE", "No Output", "-", false),
                    };
                    ui.horizontal(|ui| {
                        let out_tag = if self.audio.using_fallback_output {
                            format!("OUT · {dev_code} [FALLBACK]")
                        } else if self.config.pin_default_output
                            && self.audio.preferred_output_node.is_some()
                        {
                            format!("OUT · {dev_code} [LOCK]")
                        } else {
                            format!("OUT · {dev_code}")
                        };
                        ui.label(
                            RichText::new(out_tag)
                                .font(ThemePalette::mono(9.5))
                                .color(palette.led_peak),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge = if is_bt && bt_locked {
                                "BT GUARD ON".to_string()
                            } else {
                                profile.to_string()
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(badge)
                                        .font(ThemePalette::mono(8.8))
                                        .color(ThemePalette::TEXT_MUTED),
                                )
                                .truncate(),
                            );
                        });
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(dev_name)
                                .font(ThemePalette::label(12.5))
                                .color(ThemePalette::TEXT_PRIMARY),
                        )
                        .truncate(),
                    );
                });

                hardware_tile(ui, Some(Vec2::new(r1_right_w, r1_h - 58.0 - gap)), false, 10.0, |ui| {
                    let mut vol = self.audio.master_volume;
                    let max_v = self.max_vol();
                    let txt = if self.audio.master_muted {
                        "MUTED".to_string()
                    } else if vol > 1.005 {
                        format!("{}% !", (vol * 100.0).round() as i32)
                    } else {
                        format!("{}%", (vol * 100.0).round() as i32)
                    };
                    let lbl = if vol > 1.005 && !self.audio.master_muted {
                        "MAIN OUTPUT · OVERDRIVE >100% (CLIP RISK)"
                    } else {
                        "MAIN OUTPUT LEVEL"
                    };
                    let resp = linear_fader(
                        ui,
                        &mut vol,
                        0.0..=max_v,
                        lbl,
                        &txt,
                        palette,
                        glow,
                        self.audio.master_muted,
                    );
                    if resp.changed() || resp.drag_stopped() {
                        let prev = self.audio.master_volume;
                        self.audio.master_volume = vol;
                        if prev <= 1.0 && vol > 1.0 {
                            self.audio.notify(
                                "⚠ Overdrive >100% — audio may clip or damage speakers/hearing",
                                now,
                            );
                        }
                        if let Some(ref d) = default_out {
                            self.audio.send_volume(d.id, vol, resp.drag_stopped());
                        }
                    }
                });
            });
        });

        ui.add_space(gap);

        // ROW 2: Stacked Faders (Active App + Default Mic) | Segmented Balance Knob
        let faders_w = (full_w - knob_w - gap).max(180.0);
        let fader_h = (r2_h - gap) * 0.5;
        let top_stream = self.audio.streams.first().cloned();

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = gap;

                hardware_tile(ui, Some(Vec2::new(faders_w, fader_h)), false, 9.0, |ui| {
                    if let Some(st) = top_stream {
                        let mut vol = st.volume;
                        let txt = if st.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let label = format!("APP · {}", st.app_name.to_uppercase());
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=self.max_vol(),
                            &label,
                            &txt,
                            palette,
                            glow,
                            st.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(st.id, vol, resp.drag_stopped());
                        }
                    } else {
                        let mut zero = 0.0_f32;
                        linear_fader(ui, &mut zero, 0.0..=1.0, "APP STREAM", "IDLE", palette, glow, true);
                    }
                });

                hardware_tile(ui, Some(Vec2::new(faders_w, fader_h)), false, 9.0, |ui| {
                    if let Some(mic) = default_in.clone() {
                        let mut vol = mic.volume;
                        let txt = if mic.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let label = format!("IN · {}", mic.code);
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=1.0,
                            &label,
                            &txt,
                            palette,
                            glow,
                            mic.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(mic.id, vol, resp.drag_stopped());
                        }
                    } else {
                        let mut zero = 0.0_f32;
                        linear_fader(ui, &mut zero, 0.0..=1.0, "IN · MIC", "NONE", palette, glow, true);
                    }
                });
            });

            hardware_tile(ui, Some(Vec2::new(knob_w, r2_h)), screws, 9.0, |ui| {
                ui.vertical_centered(|ui| {
                    let b = (self.audio.balance - 0.5) * 200.0;
                    let txt = if b.abs() < 4.0 {
                        "CTR".to_string()
                    } else if b < 0.0 {
                        format!("L{:.0}", -b)
                    } else {
                        format!("R{:.0}", b)
                    };
                    let mut bal = self.audio.balance;
                    let resp = rotary_knob(
                        ui,
                        &mut bal,
                        0.0..=1.0,
                        0.5,
                        "BALANCE",
                        &txt,
                        70.0,
                        palette,
                        glow,
                        true,
                    );
                    if resp.changed() || resp.drag_stopped() {
                        self.audio.send_balance(bal, resp.drag_stopped());
                        if resp.drag_stopped() || resp.double_clicked() {
                            self.persist_config();
                        }
                    }
                });
            });
        });

        ui.add_space(gap);

        // ROW 3: VC Guard (routing/BT locks only — no EQ clutter!) | Dynamic Codec & Profile Dropdown
        let left_r3_w = (full_w * 0.44).clamp(184.0, 236.0);
        let right_r3_w = (full_w - left_r3_w - gap).max(190.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            hardware_tile(ui, Some(Vec2::new(left_r3_w, r3_h)), false, 10.0, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(
                    RichText::new("VC GUARD")
                        .font(ThemePalette::mono(9.2))
                        .color(palette.led_peak),
                );
                let mut bt_state = bt_locked;
                if pill_toggle(ui, &mut bt_state, "BT LOCK", palette, glow).changed() {
                    self.config.lock_bt_profile = bt_state;
                    self.persist_config();
                    self.audio.set_bt_lock(bt_state, now);
                }
                if pill_toggle(ui, &mut self.config.pin_default_output, "PIN OUT", palette, glow)
                    .changed()
                {
                    if self.config.pin_default_output && self.audio.preferred_output_node.is_none()
                    {
                        if let Some(d) = self.audio.devices.iter().find(|d| {
                            d.kind == DeviceKind::Output
                                && d.is_default
                                && d.node_name != DSP_SINK_NAME
                        }) {
                            self.audio.preferred_output_node = Some(d.node_name.clone());
                        }
                    }
                    self.persist_config();
                }
                if pill_toggle(ui, &mut self.config.pin_default_input, "PIN MIC", palette, glow)
                    .changed()
                {
                    if self.config.pin_default_input && self.audio.preferred_input_node.is_none() {
                        if let Some(d) = self
                            .audio
                            .devices
                            .iter()
                            .find(|d| d.kind == DeviceKind::Input && d.is_default)
                        {
                            self.audio.preferred_input_node = Some(d.node_name.clone());
                        }
                    }
                    self.persist_config();
                }
            });

            // Dynamic Audio Codec / Profile picker (scales to ANY number of codecs a device exposes!)
            hardware_tile(ui, Some(Vec2::new(right_r3_w, r3_h)), false, 10.0, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CODEC / PROFILE")
                            .font(ThemePalette::mono(9.2))
                            .color(palette.led_peak),
                    );
                    if let Some(dev) = &codec_device {
                        let active_short = dev
                            .available_profiles
                            .iter()
                            .find(|p| Some(p.index) == dev.active_profile_idx)
                            .map(|p| p.codec_label.as_str())
                            .unwrap_or("?");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(active_short)
                                    .font(ThemePalette::mono(9.2))
                                    .color(palette.led_peak),
                            );
                        });
                    }
                });

                if let Some(dev) = &codec_device {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&dev.name)
                                .font(ThemePalette::label(11.0))
                                .color(ThemePalette::TEXT_MUTED),
                        )
                        .truncate(),
                    );

                    let mut selected_idx = dev.active_profile_idx.unwrap_or(0);
                    let cur_label = dev.profile.clone();
                    egui::ComboBox::from_id_salt(("deck_codec", dev.id))
                        .selected_text(RichText::new(&cur_label).font(ThemePalette::mono(9.5)))
                        .width((ui.available_width() - 4.0).max(120.0))
                        .show_ui(ui, |ui| {
                            for prof in &dev.available_profiles {
                                if ui
                                    .selectable_value(
                                        &mut selected_idx,
                                        prof.index,
                                        format!("{}  ·  {}", prof.codec_label, prof.description),
                                    )
                                    .clicked()
                                {
                                    self.audio.set_profile(
                                        dev.id,
                                        prof.index,
                                        prof.description.clone(),
                                    );
                                    self.audio
                                        .notify(format!("Codec -> {}", prof.codec_label), now);
                                }
                            }
                        });

                    ui.label(
                        RichText::new(format!(
                            "{} codec(s) supported by this device",
                            dev.available_profiles.len()
                        ))
                        .font(ThemePalette::mono(8.5))
                        .color(ThemePalette::TEXT_DIM),
                    )
                    .on_hover_text(
                        "Only codecs negotiated between your headset and PipeWire/BlueZ appear here.",
                    );
                } else {
                    ui.label(
                        RichText::new("No switchable codec profiles on active output.")
                            .font(ThemePalette::label(11.0))
                            .color(ThemePalette::TEXT_DIM),
                    );
                }
            });
        });

        ui.add_space(gap);

        // ROW 4: Square Tactile Quick Buttons + Active Output/Status & Vent Strip
        let pad_bank_w = (full_w * 0.56).clamp(216.0, 320.0);
        let side_w = (full_w - pad_bank_w - gap).max(148.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            hardware_tile(ui, Some(Vec2::new(pad_bank_w, r4_h)), false, 9.0, |ui| {
                let btn_gap = 6.0;
                let bw = ((ui.available_width() - btn_gap * 2.0) / 3.0).max(46.0);
                let bh = 42.0;
                ui.spacing_mut().item_spacing = Vec2::new(btn_gap, btn_gap);

                ui.horizontal(|ui| {
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Power,
                        "MUTE",
                        !self.audio.master_muted,
                        palette,
                        glow,
                    )
                    .clicked()
                    {
                        let next = !self.audio.master_muted;
                        self.audio.master_muted = next;
                        if let Some(ref d) = default_out {
                            self.audio.send_mute(d.id, next);
                        }
                    }
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Wave,
                        if self.audio.dsp_running { "EQ ON" } else { "EQ" },
                        self.audio.eq_enabled,
                        palette,
                        glow,
                    )
                    .on_hover_text("Toggle equalizer engine (configure in EQ tab)")
                    .clicked()
                    {
                        let next = !self.audio.eq_enabled;
                        self.audio.set_dsp_enabled(next, now);
                        self.persist_config();
                    }
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Speaker,
                        "OUT",
                        false,
                        palette,
                        glow,
                    )
                    .on_hover_text("Cycle default output device")
                    .clicked()
                    {
                        self.audio.cycle_output(now);
                    }
                });

                ui.horizontal(|ui| {
                    let mic_muted = default_in.as_ref().map(|d| d.muted).unwrap_or(false);
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Mic,
                        if mic_muted { "MIC OFF" } else { "MIC ON" },
                        !mic_muted,
                        palette,
                        glow,
                    )
                    .clicked()
                    {
                        if let Some(ref m) = default_in {
                            self.audio.send_mute(m.id, !mic_muted);
                        }
                    }
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Lock,
                        "LOCK",
                        bt_locked,
                        palette,
                        glow,
                    )
                    .clicked()
                    {
                        let next = !bt_locked;
                        self.config.lock_bt_profile = next;
                        self.persist_config();
                        self.audio.set_bt_lock(next, now);
                    }
                    if icon_button(
                        ui,
                        Vec2::new(bw, bh),
                        HardwareIcon::Gear,
                        "THEME",
                        false,
                        palette,
                        glow,
                    )
                    .clicked()
                    {
                        self.view = ActiveView::Settings;
                    }
                });
            });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = gap;
                hardware_tile(ui, Some(Vec2::new(side_w, 56.0)), false, 9.0, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(
                        RichText::new("ACTIVE STATUS")
                            .font(ThemePalette::mono(9.0))
                            .color(ThemePalette::TEXT_DIM),
                    );
                    let app_count = self.audio.streams.len();
                    let eq_lbl = if self.audio.dsp_running { "EQ ON" } else { "EQ OFF" };
                    let bg_lbl = if self.audio.guard_running { "BG ON" } else { "BG OFF" };
                    ui.label(
                        RichText::new(format!("{app_count} app · {eq_lbl} · {bg_lbl}"))
                            .font(ThemePalette::mono(9.5))
                            .color(palette.led_peak),
                    );
                });
                hardware_tile(ui, Some(Vec2::new(side_w, r4_h - 56.0 - gap)), false, 6.0, |ui| {
                    vent_strip(ui, palette, !self.audio.master_muted, glow);
                });
            });
        });

        ui.add_space(gap);

        // ROW 5: Clean pure LED Spectrum Meter (no EQ clutter in Deck!)
        hardware_tile(ui, Some(Vec2::new(full_w, meter_tile_h)), screws, 9.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("OUTPUT LEVEL SPECTRUM")
                        .font(ThemePalette::mono(9.2))
                        .color(ThemePalette::TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if nav_tab(ui, Vec2::new(66.0, 20.0), "OPEN EQ →", false, palette, glow)
                        .clicked()
                    {
                        self.view = ActiveView::Eq;
                    }
                    ui.add_space(4.0);
                    if nav_tab(ui, Vec2::new(98.0, 20.0), "OPEN PLAYBACK", false, palette, glow)
                        .clicked()
                    {
                        self.view = ActiveView::Streams;
                        self.audio.refresh_now();
                    }
                });
            });
            ui.add_space(4.0);
            let glass_h = (meter_tile_h - 42.0).max(66.0);
            led_spectrum_display(
                ui,
                &self.audio.meter_levels,
                &self.audio.peak_holds,
                palette,
                glow,
                glass_h,
            );
        });
    }

    /// Dedicated JamesDSP-style Graphic/Parametric Equalizer tab with 10 real vertical sliders!
    fn render_eq(
        &mut self,
        ui: &mut egui::Ui,
        palette: ThemePalette,
        glow: f32,
        screws: bool,
        now: f64,
    ) {
        // 1. Engine Power & Target Bar
        hardware_tile(ui, None, screws, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("EQUALIZER")
                            .font(ThemePalette::mono(11.5))
                            .color(palette.led_peak),
                    );
                    let dev_profile = self
                        .audio
                        .current_hw_target_name()
                        .unwrap_or_else(|| "Default".into());
                    let status = if self.audio.dsp_running {
                        format!("Active · Profile: {dev_profile}")
                    } else if self.audio.connected {
                        format!("Bypassed · Profile: {dev_profile}")
                    } else {
                        "Preview mode · waiting for PipeWire".into()
                    };
                    ui.label(
                        RichText::new(status)
                            .font(ThemePalette::label(10.5))
                            .color(ThemePalette::TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lbl = if self.audio.eq_enabled { "ON" } else { "BYPASS" };
                    if nav_tab(ui, Vec2::new(68.0, 26.0), lbl, self.audio.eq_enabled, palette, glow)
                        .clicked()
                    {
                        let next = !self.audio.eq_enabled;
                        self.audio.set_dsp_enabled(next, now);
                        self.persist_config();
                    }
                    if nav_tab(ui, Vec2::new(50.0, 26.0), "FLAT", false, palette, glow).clicked() {
                        self.audio.apply_preset(0);
                        self.persist_config();
                    }
                });
            });
        });

        ui.add_space(7.0);

        // 2. Real 10-Band Vertical Hardware Fader Bank (looks & feels like an actual equalizer!)
        hardware_tile(ui, None, screws, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("10-BAND GRAPHIC EQ · Q 1.41")
                        .font(ThemePalette::mono(9.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("double-click band to reset")
                            .font(ThemePalette::mono(8.5))
                            .color(ThemePalette::TEXT_DIM),
                    );
                });
            });
            ui.add_space(6.0);

            let mut any_changed = false;
            ui.columns(10, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    if vertical_eq_fader(
                        col,
                        &mut self.audio.eq_bands[i],
                        EQ_LABELS[i],
                        212.0,
                        palette,
                        glow,
                        self.audio.eq_enabled,
                    )
                    .changed()
                    {
                        any_changed = true;
                    }
                }
            });
            if any_changed {
                self.audio.active_preset_idx = 7;
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }
        });

        ui.add_space(7.0);

        // 3. Tall Interactive Live Response Curve Display (drag, scroll, double-click reset)
        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("FREQUENCY RESPONSE CURVE")
                        .font(ThemePalette::mono(9.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("drag / scroll band · double-click reset")
                            .font(ThemePalette::mono(8.5))
                            .color(ThemePalette::TEXT_DIM),
                    );
                });
            });
            ui.add_space(6.0);
            let changed = led_eq_display(
                ui,
                &self.audio.meter_levels,
                &self.audio.peak_holds,
                &mut self.audio.eq_bands,
                self.audio.eq_enabled,
                palette,
                glow,
                220.0,
            );
            if changed {
                self.audio.active_preset_idx = 7;
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }
        });

        ui.add_space(7.0);

        // 4. Tone & Dynamics (JamesDSP Rack)
        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new("TONE & DYNAMICS")
                    .font(ThemePalette::mono(9.5))
                    .color(palette.led_peak),
            );

            let bass_txt = format!("{:+.1} dB", self.audio.bass_db);
            if linear_fader(
                ui,
                &mut self.audio.bass_db,
                0.0..=10.0,
                "DYNAMIC BASS BOOST (85 Hz)",
                &bass_txt,
                palette,
                glow,
                !self.audio.eq_enabled,
            )
            .changed()
            {
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }

            let air_txt = format!("{:+.1} dB", self.audio.air_db);
            if linear_fader(
                ui,
                &mut self.audio.air_db,
                -4.0..=8.0,
                "AIR / CLARITY (10 kHz)",
                &air_txt,
                palette,
                glow,
                !self.audio.eq_enabled,
            )
            .changed()
            {
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }

            let eff = self.audio.dsp_params().effective_preamp_db();
            let pre_txt = format!("{:+.1} dB  (eff {:+.1})", self.audio.preamp_db, eff);
            if linear_fader(
                ui,
                &mut self.audio.preamp_db,
                -12.0..=6.0,
                "PREAMP TRIM",
                &pre_txt,
                palette,
                glow,
                !self.audio.eq_enabled,
            )
            .changed()
            {
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }

            if pill_toggle(
                ui,
                &mut self.audio.auto_preamp,
                "AUTO-HEADROOM (ANTI-CLIPPING)",
                palette,
                glow,
            )
            .changed()
            {
                self.audio.mark_dsp_dirty();
                self.persist_config();
            }
        });

        ui.add_space(7.0);

        // 5. Preset Bank
        hardware_tile(ui, None, false, 10.0, |ui| {
            let p_name = EQ_PRESETS[self.audio.active_preset_idx].name;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PRESETS")
                        .font(ThemePalette::mono(9.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(p_name)
                            .font(ThemePalette::mono(9.5))
                            .color(ThemePalette::TEXT_MUTED),
                    );
                });
            });
            ui.add_space(6.0);
            if let Some(new_idx) =
                preset_matrix(ui, &mut self.audio.active_preset_idx, palette, glow)
            {
                self.audio.apply_preset(new_idx);
                self.persist_config();
                self.audio
                    .notify(format!("EQ preset: {}", EQ_PRESETS[new_idx].name), now);
            }
        });
    }

    fn render_streams(
        &mut self,
        ui: &mut egui::Ui,
        palette: ThemePalette,
        glow: f32,
        screws: bool,
        now: f64,
    ) {
        let outputs_snapshot: Vec<(u32, String, String)> = self
            .audio
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Output)
            .map(|d| (d.id, d.code.clone(), d.name.clone()))
            .collect();

        let outputs: Vec<_> = self
            .audio
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Output)
            .cloned()
            .collect();
        let inputs: Vec<_> = self
            .audio
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Input)
            .cloned()
            .collect();
        let streams = self.audio.streams.clone();
        let rec_streams = self.audio.recording_streams.clone();
        let inputs_snapshot: Vec<(u32, String, String)> = self
            .audio
            .devices
            .iter()
            .filter(|d| d.kind == DeviceKind::Input)
            .map(|d| (d.id, d.code.clone(), d.name.clone()))
            .collect();
        let dsp_sink_id = self
            .audio
            .devices
            .iter()
            .find(|d| d.node_name == DSP_SINK_NAME)
            .map(|d| d.id);

        // 0. Routing Scenes ("Dual Mode" one-click setups: VC Split / Solo / Speakers)
        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ROUTING SCENES")
                        .font(ThemePalette::mono(10.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if nav_tab(ui, Vec2::new(72.0, 22.0), "SAVE NEW", false, palette, glow).clicked()
                    {
                        let name = if self.scene_draft.trim().is_empty() {
                            format!("Scene {}", self.audio.routing_scenes.len() + 1)
                        } else {
                            self.scene_draft.trim().to_string()
                        };
                        let bt_lock = self
                            .audio
                            .bt_autoswitch_disabled
                            .unwrap_or(self.config.lock_bt_profile);
                        self.audio.save_scene(name, bt_lock, now);
                        self.scene_draft.clear();
                        self.persist_config();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.scene_draft)
                            .hint_text("e.g. VC Split")
                            .desired_width(120.0),
                    );
                });
            });
            ui.add_space(6.0);

            if self.audio.routing_scenes.is_empty() {
                ui.label(
                    RichText::new(
                        "Pin your apps/devices below, then save a scene (e.g. VC Split, Solo, Speakers) for 1-click switching.",
                    )
                    .font(ThemePalette::label(10.5))
                    .color(ThemePalette::TEXT_DIM),
                );
            } else {
                let scenes_snap = self.audio.routing_scenes.clone();
                let mut apply_idx = None;
                let mut delete_idx = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    for (idx, sc) in scenes_snap.iter().enumerate() {
                        let is_active = self.audio.active_scene_name.as_deref()
                            == Some(sc.name.as_str());
                        let w = (sc.name.len() as f32 * 7.2 + 20.0).max(58.0);
                        if nav_tab(ui, Vec2::new(w, 24.0), &sc.name, is_active, palette, glow)
                            .clicked()
                        {
                            apply_idx = Some(idx);
                        }
                        if nav_tab(ui, Vec2::new(22.0, 24.0), "×", false, palette, glow)
                            .on_hover_text("Delete scene")
                            .clicked()
                        {
                            delete_idx = Some(idx);
                        }
                    }
                });
                if let Some(i) = apply_idx {
                    self.audio.apply_scene(i, now);
                    self.persist_config();
                }
                if let Some(i) = delete_idx {
                    self.audio.delete_scene(i);
                    self.persist_config();
                }
            }
        });

        ui.add_space(7.0);

        hardware_tile(ui, None, screws, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("OUTPUT DEVICES")
                        .font(ThemePalette::mono(10.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if nav_tab(ui, Vec2::new(62.0, 20.0), "REFRESH", false, palette, glow).clicked()
                    {
                        self.audio.refresh_now();
                    }
                });
            });
            ui.add_space(6.0);

            for dev in outputs {
                let is_locked = self.audio.preferred_output_node.as_deref()
                    == Some(dev.node_name.as_str());
                let is_dsp = dev.node_name == DSP_SINK_NAME;

                egui::Frame::NONE
                    .fill(ThemePalette::WELL_BG)
                    .stroke(Stroke::new(
                        1.0,
                        if dev.is_default || is_locked {
                            palette.led_core.gamma_multiply(0.8)
                        } else {
                            ThemePalette::WELL_BORDER
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = if dev.is_default { "● DEF" } else { "○ USE" };
                            if nav_tab(
                                ui,
                                Vec2::new(50.0, 22.0),
                                label,
                                dev.is_default,
                                palette,
                                glow,
                            )
                            .clicked()
                            {
                                self.audio.set_default_device(dev.id, DeviceKind::Output);
                                self.audio.notify(format!("Default -> {}", dev.name), now);
                            }
                            if !is_dsp {
                                if nav_tab(
                                    ui,
                                    Vec2::new(48.0, 22.0),
                                    if is_locked { "LOCK" } else { "PIN?" },
                                    is_locked,
                                    palette,
                                    glow,
                                )
                                .on_hover_text("Lock as preferred output device")
                                .clicked()
                                {
                                    self.config.pin_default_output = true;
                                    self.audio.lock_preferred_device(
                                        dev.node_name.clone(),
                                        DeviceKind::Output,
                                        now,
                                    );
                                    self.persist_config();
                                }
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&dev.name)
                                        .font(ThemePalette::label(12.0))
                                        .color(ThemePalette::TEXT_PRIMARY),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if nav_tab(
                                    ui,
                                    Vec2::new(46.0, 22.0),
                                    if dev.muted { "MUTE" } else { "ON" },
                                    !dev.muted,
                                    palette,
                                    glow,
                                )
                                .clicked()
                                {
                                    self.audio.send_mute(dev.id, !dev.muted);
                                }
                            });
                        });
                        if !dev.available_profiles.is_empty() {
                            ui.add_space(4.0);
                            let mut selected_idx = dev.active_profile_idx.unwrap_or(0);
                            let cur_label = dev.profile.clone();
                            egui::ComboBox::from_id_salt(("profile", dev.id))
                                .selected_text(
                                    RichText::new(&cur_label).font(ThemePalette::mono(9.5)),
                                )
                                .width((ui.available_width() - 8.0).max(120.0))
                                .show_ui(ui, |ui| {
                                    for prof in &dev.available_profiles {
                                        if ui
                                            .selectable_value(
                                                &mut selected_idx,
                                                prof.index,
                                                &prof.description,
                                            )
                                            .clicked()
                                        {
                                            self.audio.set_profile(
                                                dev.id,
                                                prof.index,
                                                prof.description.clone(),
                                            );
                                        }
                                    }
                                });
                        }
                        ui.add_space(4.0);
                        let mut vol = dev.volume;
                        let txt = if dev.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=self.max_vol(),
                            &dev.code,
                            &txt,
                            palette,
                            glow,
                            dev.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(dev.id, vol, resp.drag_stopped());
                        }
                    });
                ui.add_space(5.0);
            }
        });

        ui.add_space(7.0);

        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.label(
                RichText::new("INPUT DEVICES")
                    .font(ThemePalette::mono(10.5))
                    .color(palette.led_peak),
            );
            ui.add_space(6.0);
            for dev in inputs {
                let is_locked = self.audio.preferred_input_node.as_deref()
                    == Some(dev.node_name.as_str());
                egui::Frame::NONE
                    .fill(ThemePalette::WELL_BG)
                    .stroke(Stroke::new(
                        1.0,
                        if dev.is_default || is_locked {
                            palette.led_core.gamma_multiply(0.8)
                        } else {
                            ThemePalette::WELL_BORDER
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = if dev.is_default { "● DEF" } else { "○ USE" };
                            if nav_tab(
                                ui,
                                Vec2::new(50.0, 22.0),
                                label,
                                dev.is_default,
                                palette,
                                glow,
                            )
                            .clicked()
                            {
                                self.audio.set_default_device(dev.id, DeviceKind::Input);
                            }
                            if nav_tab(
                                ui,
                                Vec2::new(48.0, 22.0),
                                if is_locked { "LOCK" } else { "PIN?" },
                                is_locked,
                                palette,
                                glow,
                            )
                            .on_hover_text("Lock as preferred microphone")
                            .clicked()
                            {
                                self.config.pin_default_input = true;
                                self.audio.lock_preferred_device(
                                    dev.node_name.clone(),
                                    DeviceKind::Input,
                                    now,
                                );
                                self.persist_config();
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&dev.name)
                                        .font(ThemePalette::label(12.0))
                                        .color(ThemePalette::TEXT_PRIMARY),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if nav_tab(
                                    ui,
                                    Vec2::new(46.0, 22.0),
                                    if dev.muted { "MUTE" } else { "ON" },
                                    !dev.muted,
                                    palette,
                                    glow,
                                )
                                .clicked()
                                {
                                    self.audio.send_mute(dev.id, !dev.muted);
                                }
                            });
                        });
                        ui.add_space(4.0);
                        let mut vol = dev.volume;
                        let txt = if dev.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=1.0,
                            &dev.code,
                            &txt,
                            palette,
                            glow,
                            dev.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(dev.id, vol, resp.drag_stopped());
                        }
                    });
                ui.add_space(5.0);
            }
        });

        ui.add_space(7.0);

        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.label(
                RichText::new("APPLICATION STREAMS & ROUTING")
                    .font(ThemePalette::mono(10.5))
                    .color(palette.led_peak),
            );
            ui.add_space(6.0);

            if streams.is_empty() {
                ui.label(
                    RichText::new("No active playback streams right now.")
                        .font(ThemePalette::label(11.5))
                        .color(ThemePalette::TEXT_DIM),
                );
            }

            for st in streams {
                egui::Frame::NONE
                    .fill(ThemePalette::WELL_BG)
                    .stroke(Stroke::new(
                        1.0,
                        if st.pinned_to_target {
                            palette.led_core.gamma_multiply(0.6)
                        } else {
                            ThemePalette::WELL_BORDER
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&st.app_name)
                                        .font(ThemePalette::label(12.0))
                                        .color(ThemePalette::TEXT_PRIMARY),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if nav_tab(
                                    ui,
                                    Vec2::new(46.0, 22.0),
                                    if st.pinned_to_target { "PIN" } else { "AUTO" },
                                    st.pinned_to_target,
                                    palette,
                                    glow,
                                )
                                .clicked()
                                {
                                    self.audio.toggle_pin_stream(st.id);
                                    self.persist_config();
                                }
                                let on_eq = dsp_sink_id == Some(st.target_device_id);
                                if nav_tab(
                                    ui,
                                    Vec2::new(40.0, 22.0),
                                    if on_eq { "EQ" } else { "RAW" },
                                    on_eq,
                                    palette,
                                    glow,
                                )
                                .on_hover_text("EQ routes app through 10-band EQ; RAW bypasses EQ directly to hardware")
                                .clicked()
                                {
                                    self.audio.toggle_stream_eq(st.id, now);
                                    self.persist_config();
                                }
                                if nav_tab(
                                    ui,
                                    Vec2::new(46.0, 22.0),
                                    if st.muted { "MUTE" } else { "ON" },
                                    !st.muted,
                                    palette,
                                    glow,
                                )
                                .clicked()
                                {
                                    self.audio.send_mute(st.id, !st.muted);
                                }
                                let mut target_id = st.target_device_id;
                                let current_code = outputs_snapshot
                                    .iter()
                                    .find(|(id, _, _)| *id == target_id)
                                    .map(|(_, c, _)| c.as_str())
                                    .unwrap_or("OUT");
                                egui::ComboBox::from_id_salt(("route", st.id))
                                    .selected_text(
                                        RichText::new(current_code).font(ThemePalette::mono(9.5)),
                                    )
                                    .width(84.0)
                                    .show_ui(ui, |ui| {
                                        for (id, code, name) in &outputs_snapshot {
                                            if ui
                                                .selectable_value(
                                                    &mut target_id,
                                                    *id,
                                                    format!("{code} · {name}"),
                                                )
                                                .clicked()
                                            {
                                                self.audio.route_stream(st.id, *id);
                                                self.persist_config();
                                            }
                                        }
                                    });
                            });
                        });
                        ui.add_space(4.0);
                        let mut vol = st.volume;
                        let txt = if st.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=self.max_vol(),
                            &st.media_role.to_uppercase(),
                            &txt,
                            palette,
                            glow,
                            st.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(st.id, vol, resp.drag_stopped());
                        }
                    });
                ui.add_space(5.0);
            }
        });

        ui.add_space(7.0);

        // Per-App Recording / Mic Streams (full pavucontrol Recording tab parity)
        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.label(
                RichText::new("RECORDING / MIC APPS")
                    .font(ThemePalette::mono(10.5))
                    .color(palette.led_peak),
            );
            ui.add_space(6.0);

            if rec_streams.is_empty() {
                ui.label(
                    RichText::new("No apps currently recording from a microphone.")
                        .font(ThemePalette::label(11.5))
                        .color(ThemePalette::TEXT_DIM),
                );
            }

            for rec in rec_streams {
                egui::Frame::NONE
                    .fill(ThemePalette::WELL_BG)
                    .stroke(Stroke::new(1.0, ThemePalette::WELL_BORDER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&rec.app_name)
                                        .font(ThemePalette::label(12.0))
                                        .color(ThemePalette::TEXT_PRIMARY),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if nav_tab(
                                    ui,
                                    Vec2::new(46.0, 22.0),
                                    if rec.muted { "MUTE" } else { "ON" },
                                    !rec.muted,
                                    palette,
                                    glow,
                                )
                                .clicked()
                                {
                                    self.audio.send_mute(rec.id, !rec.muted);
                                }
                                let mut src_id = rec.source_device_id;
                                let current_code = inputs_snapshot
                                    .iter()
                                    .find(|(id, _, _)| *id == src_id)
                                    .map(|(_, c, _)| c.as_str())
                                    .unwrap_or("MIC");
                                egui::ComboBox::from_id_salt(("rec_route", rec.id))
                                    .selected_text(
                                        RichText::new(current_code).font(ThemePalette::mono(9.5)),
                                    )
                                    .width(84.0)
                                    .show_ui(ui, |ui| {
                                        for (id, code, name) in &inputs_snapshot {
                                            if ui
                                                .selectable_value(
                                                    &mut src_id,
                                                    *id,
                                                    format!("{code} · {name}"),
                                                )
                                                .clicked()
                                            {
                                                self.audio.route_recording(rec.id, *id);
                                            }
                                        }
                                    });
                            });
                        });
                        ui.add_space(4.0);
                        let mut vol = rec.volume;
                        let txt = if rec.muted {
                            "MUTE".to_string()
                        } else {
                            format!("{}%", (vol * 100.0).round() as i32)
                        };
                        let resp = linear_fader(
                            ui,
                            &mut vol,
                            0.0..=1.0,
                            &rec.media_role.to_uppercase(),
                            &txt,
                            palette,
                            glow,
                            rec.muted,
                        );
                        if resp.changed() || resp.drag_stopped() {
                            self.audio.send_volume(rec.id, vol, resp.drag_stopped());
                        }
                    });
                ui.add_space(5.0);
            }
        });
    }

    fn render_settings(
        &mut self,
        ui: &mut egui::Ui,
        palette: ThemePalette,
        glow: f32,
        screws: bool,
    ) {
        let now = ui.ctx().input(|i| i.time);
        let bt_locked = self
            .audio
            .bt_autoswitch_disabled
            .unwrap_or(self.config.lock_bt_profile);

        hardware_tile(ui, None, screws, 10.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("LED ACCENT THEME")
                        .font(ThemePalette::mono(10.5))
                        .color(palette.led_peak),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(palette.led_hex)
                            .font(ThemePalette::mono(9.5))
                            .color(ThemePalette::TEXT_MUTED),
                    );
                });
            });
            ui.add_space(6.0);

            for theme_id in ThemeId::ALL {
                let tp = theme_id.palette();
                let selected = self.config.theme == theme_id;
                let desired = Vec2::new(ui.available_width(), 44.0);
                let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
                let p = ui.painter();

                if selected {
                    p.rect_filled(rect.expand(1.5), CornerRadius::same(9), tp.glow(glow, 38));
                }
                p.rect_filled(
                    rect,
                    CornerRadius::same(8),
                    if selected {
                        ThemePalette::WELL_BG
                    } else if resp.hovered() {
                        Color32::from_rgb(0x2B, 0x2E, 0x33)
                    } else {
                        Color32::from_rgb(0x1B, 0x1D, 0x20)
                    },
                );
                p.rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(
                        if selected { 1.4 } else { 1.0 },
                        if selected {
                            tp.led_core
                        } else {
                            ThemePalette::WELL_BORDER
                        },
                    ),
                    StrokeKind::Inside,
                );

                let swatch_c = Pos2::new(rect.left() + 18.0, rect.center().y);
                p.circle_filled(swatch_c, 10.0, tp.glow(1.0, 75));
                p.circle_filled(swatch_c, 6.0, tp.led_core);
                p.circle_filled(swatch_c, 2.8, tp.led_peak);

                p.text(
                    Pos2::new(rect.left() + 36.0, rect.top() + 8.0),
                    Align2::LEFT_TOP,
                    tp.name,
                    ThemePalette::label(12.0),
                    ThemePalette::TEXT_PRIMARY,
                );
                p.text(
                    Pos2::new(rect.left() + 36.0, rect.top() + 24.0),
                    Align2::LEFT_TOP,
                    tp.tagline,
                    ThemePalette::label(10.0),
                    ThemePalette::TEXT_MUTED,
                );

                let right_text = if selected { "ACTIVE" } else { tp.led_hex };
                p.text(
                    Pos2::new(rect.right() - 10.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    right_text,
                    ThemePalette::mono(9.0),
                    if selected {
                        tp.led_peak
                    } else {
                        ThemePalette::TEXT_DIM
                    },
                );

                if resp.clicked() {
                    self.config.theme = theme_id;
                    self.persist_config();
                }
                ui.add_space(5.0);
            }
        });

        ui.add_space(7.0);

        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new("CHASSIS & DISPLAY")
                    .font(ThemePalette::mono(10.5))
                    .color(palette.led_peak),
            );

            let glow_txt = format!("{}%", (self.config.glow_intensity * 100.0).round() as i32);
            if linear_fader(
                ui,
                &mut self.config.glow_intensity,
                0.0..=1.4,
                "LED GLOW INTENSITY",
                &glow_txt,
                palette,
                glow,
                false,
            )
            .changed()
            {
                self.persist_config();
            }

            if pill_toggle(ui, &mut self.config.show_screws, "CORNER SCREWS", palette, glow)
                .changed()
            {
                self.persist_config();
            }
            if pill_toggle(
                ui,
                &mut self.config.animate_meters,
                "LIVE FFT SPECTRUM METER",
                palette,
                glow,
            )
            .changed()
            {
                self.audio.set_meters_enabled(self.config.animate_meters);
                self.persist_config();
            }
        });

        ui.add_space(7.0);

        hardware_tile(ui, None, false, 10.0, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new("PIPEWIRE & PREFERENCE LOCKS")
                    .font(ThemePalette::mono(10.5))
                    .color(palette.led_peak),
            );
            let conn_line = if self.audio.connected {
                "Connected live to PipeWire via wpctl + pw-dump."
            } else {
                "PipeWire not reachable — running safe preview."
            };
            ui.label(
                RichText::new(conn_line)
                    .font(ThemePalette::label(11.0))
                    .color(ThemePalette::TEXT_MUTED),
            );

            let mut bt_state = bt_locked;
            if pill_toggle(
                ui,
                &mut bt_state,
                "BLOCK BT HFP AUTOSWITCH (WIREPLUMBER)",
                palette,
                glow,
            )
            .changed()
            {
                self.config.lock_bt_profile = bt_state;
                self.persist_config();
                self.audio.set_bt_lock(bt_state, now);
            }
            if pill_toggle(
                ui,
                &mut self.config.pin_default_output,
                "ENFORCE LOCKED OUTPUT",
                palette,
                glow,
            )
            .changed()
            {
                self.persist_config();
            }
            if pill_toggle(
                ui,
                &mut self.config.pin_default_input,
                "ENFORCE LOCKED MIC",
                palette,
                glow,
            )
            .changed()
            {
                self.persist_config();
            }
            if pill_toggle(
                ui,
                &mut self.config.allow_overdrive,
                "ALLOW VOLUME BOOST UP TO 150%",
                palette,
                glow,
            )
            .changed()
            {
                self.persist_config();
            }
            if self.config.allow_overdrive {
                ui.label(
                    RichText::new(
                        "⚠ Boosting above 100% can clip audio and damage speakers or hearing.",
                    )
                    .font(ThemePalette::label(10.5))
                    .color(ThemePalette::warn_color()),
                );
            }

            let mut guard_on = self.audio.guard_running;
            if pill_toggle(
                ui,
                &mut guard_on,
                "KEEP GUARD RUNNING IN BACKGROUND",
                palette,
                glow,
            )
            .changed()
            {
                self.config.run_guard_daemon = guard_on;
                self.audio.set_guard_enabled(guard_on);
                self.persist_config();
            }
            if pill_toggle(
                ui,
                &mut self.config.show_tray_icon,
                "SYSTEM TRAY ICON (RESTART GUARD TO APPLY)",
                palette,
                glow,
            )
            .changed()
            {
                self.persist_config();
                if self.audio.guard_running {
                    self.audio.set_guard_enabled(true);
                }
            }
            ui.label(
                RichText::new("Keys: 1-4 tabs · M mute · E EQ · B BT lock · ↑/↓ vol · Esc close")
                    .font(ThemePalette::mono(8.5))
                    .color(ThemePalette::TEXT_DIM),
            );
            ui.label(
                RichText::new(format!(
                    "EQ svc: {}   ·   Guard svc: {}   (survives closing window & reboot)",
                    if self.audio.dsp_running { "ACTIVE" } else { "STOPPED" },
                    if self.audio.guard_running { "ACTIVE" } else { "STOPPED" },
                ))
                .font(ThemePalette::mono(9.0))
                .color(ThemePalette::TEXT_MUTED),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("CLI: --daemon · --status · --toggle-eq · --toggle-mute")
                    .font(ThemePalette::mono(8.5))
                    .color(ThemePalette::TEXT_DIM),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if nav_tab(ui, Vec2::new(110.0, 24.0), "RESET DEFAULTS", false, palette, glow)
                    .clicked()
                {
                    self.config = AppConfig::default();
                    self.persist_config();
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(AppConfig::config_path().display().to_string())
                            .font(ThemePalette::mono(8.5))
                            .color(ThemePalette::TEXT_DIM),
                    )
                    .truncate(),
                );
            });
            if let Some(status) = &self.save_status {
                ui.label(
                    RichText::new(status)
                        .font(ThemePalette::mono(9.5))
                        .color(palette.led_peak),
                );
            }
        });
    }
}
