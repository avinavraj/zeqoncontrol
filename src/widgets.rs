use crate::model::{EQ_LABELS, EQ_PRESETS};
use crate::theme::ThemePalette;
use egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::f32::consts::PI;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum HardwareIcon {
    Power,
    Wave,
    Speaker,
    Mic,
    Lock,
    Sliders,
    Gear,
    Deck,
}

pub fn draw_screw(painter: &Painter, center: Pos2, radius: f32) {
    painter.circle_filled(center, radius, Color32::from_rgb(0x13, 0x15, 0x17));
    painter.circle_filled(
        center + Vec2::new(-0.4, -0.4),
        radius * 0.72,
        Color32::from_rgb(0x45, 0x4A, 0x51),
    );
    painter.line_segment(
        [
            center + Vec2::new(-radius * 0.45, -radius * 0.25),
            center + Vec2::new(radius * 0.45, radius * 0.25),
        ],
        Stroke::new(0.9, Color32::from_rgb(0x16, 0x18, 0x1A)),
    );
}

/// Renders a matte anodized modular tile with exact outer dimensions (zero overflow!).
pub fn hardware_tile<R>(
    ui: &mut Ui,
    size: Option<Vec2>,
    show_screws: bool,
    padding: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let pad = padding.round() as i8;
    let frame = egui::Frame::NONE
        .fill(ThemePalette::TILE_BOTTOM)
        .stroke(Stroke::new(1.0, ThemePalette::TILE_BORDER))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(egui::Margin::same(pad));

    let resp = if let Some(s) = size {
        let (rect, _) = ui.allocate_exact_size(s, Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(11), ThemePalette::TILE_BOTTOM);
        p.rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(1.0, ThemePalette::TILE_BORDER),
            StrokeKind::Inside,
        );
        let inner_rect = rect.shrink(padding + 1.0);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        child.set_clip_rect(inner_rect.expand(1.0));
        let out = add_contents(&mut child);

        let painter = ui.painter();
        let hl_y = rect.top() + 1.0;
        painter.line_segment(
            [
                Pos2::new(rect.left() + 10.0, hl_y),
                Pos2::new(rect.right() - 10.0, hl_y),
            ],
            Stroke::new(1.0, ThemePalette::TILE_HIGHLIGHT),
        );
        if show_screws {
            let inset = 7.0;
            draw_screw(painter, Pos2::new(rect.left() + inset, rect.top() + inset), 2.4);
            draw_screw(painter, Pos2::new(rect.right() - inset, rect.top() + inset), 2.4);
            draw_screw(painter, Pos2::new(rect.left() + inset, rect.bottom() - inset), 2.4);
            draw_screw(painter, Pos2::new(rect.right() - inset, rect.bottom() - inset), 2.4);
        }
        return out;
    } else {
        frame.show(ui, add_contents)
    };

    let rect = resp.response.rect;
    let painter = ui.painter();

    // Crisp 1px top inner highlight bevel
    let hl_y = rect.top() + 1.0;
    painter.line_segment(
        [
            Pos2::new(rect.left() + 10.0, hl_y),
            Pos2::new(rect.right() - 10.0, hl_y),
        ],
        Stroke::new(1.0, ThemePalette::TILE_HIGHLIGHT),
    );

    if show_screws {
        let inset = 7.0;
        draw_screw(painter, Pos2::new(rect.left() + inset, rect.top() + inset), 2.4);
        draw_screw(painter, Pos2::new(rect.right() - inset, rect.top() + inset), 2.4);
        draw_screw(painter, Pos2::new(rect.left() + inset, rect.bottom() - inset), 2.4);
        draw_screw(painter, Pos2::new(rect.right() - inset, rect.bottom() - inset), 2.4);
    }

    resp.inner
}

/// Draws subtle chassis speaker/cooling vent slots like the bottom-left tile of the reference.
pub fn vent_strip(ui: &mut Ui, palette: ThemePalette, active: bool, glow: f32) {
    let desired = Vec2::new(ui.available_width().max(40.0), 22.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let p = ui.painter();

    let slot_count = 7;
    let gap = 5.0;
    let total_w = (rect.width() - 26.0).max(20.0);
    let slot_w = ((total_w - gap * (slot_count - 1) as f32) / slot_count as f32).max(2.5);
    let start_x = rect.left() + 18.0;

    // Tiny status LED on left of vents
    let led_pos = Pos2::new(rect.left() + 8.0, rect.center().y);
    if active {
        p.circle_filled(led_pos, 5.0, palette.glow(glow, 65));
        p.circle_filled(led_pos, 2.5, palette.led_peak);
    } else {
        p.circle_filled(led_pos, 2.5, ThemePalette::SEGMENT_OFF);
    }

    for i in 0..slot_count {
        let x = start_x + i as f32 * (slot_w + gap);
        let slot = Rect::from_center_size(
            Pos2::new(x + slot_w * 0.5, rect.center().y),
            Vec2::new(slot_w.min(4.5), 12.0),
        );
        p.rect_filled(slot, CornerRadius::same(2), ThemePalette::WELL_BG);
        p.rect_stroke(
            slot,
            CornerRadius::same(2),
            Stroke::new(0.8, ThemePalette::WELL_BORDER),
            StrokeKind::Inside,
        );
    }
}

/// Brushed metallic rotary knob with tick ring, recessed LED arc track, and glowing value arc.
pub fn rotary_knob(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    label: &str,
    value_text: &str,
    diameter: f32,
    palette: ThemePalette,
    glow: f32,
    segmented: bool,
) -> Response {
    let total_h = diameter + 25.0;
    let avail_w = ui.available_width().max(diameter + 4.0);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(avail_w.min(diameter + 18.0), total_h), Sense::click_and_drag());

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(0.0001);

    if response.dragged() {
        let delta = -response.drag_delta().y * 0.0065 * span;
        *value = (*value + delta).clamp(min, max);
        response.mark_changed();
    }
    if response.double_clicked() {
        *value = default_val.clamp(min, max);
        response.mark_changed();
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            *value = (*value + scroll * 0.0018 * span).clamp(min, max);
            response.mark_changed();
        }
    }

    let norm = ((*value - min) / span).clamp(0.0, 1.0);
    let center = Pos2::new(rect.center().x, rect.top() + diameter * 0.5 + 4.0);
    let arc_r = diameter * 0.44;
    let knob_r = diameter * 0.30;
    let start_ang = PI * 0.75; // 135 deg
    let sweep = PI * 1.5; // 270 deg
    let val_ang = start_ang + sweep * norm;

    let p = ui.painter();

    // Tick marks around perimeter
    let tick_count = 12;
    for i in 0..=tick_count {
        let t = i as f32 / tick_count as f32;
        let a = start_ang + sweep * t;
        let dir = Vec2::new(a.cos(), a.sin());
        let p0 = center + dir * (arc_r + 5.5);
        let p1 = center + dir * (arc_r + if i % 3 == 0 { 10.5 } else { 8.5 });
        let col = if t <= norm + 0.01 {
            palette.led_core.gamma_multiply(0.85)
        } else {
            ThemePalette::TEXT_DIM
        };
        p.line_segment([p0, p1], Stroke::new(1.3, col));
    }

    // Recessed arc track
    paint_arc(p, center, arc_r, start_ang, start_ang + sweep, 4.5, ThemePalette::WELL_BG, segmented);

    // LED glow + core arc (switches to warning amber when overdriving past 100% / 1.0!)
    let is_overdrive = max > 1.05 && *value > 1.005;
    let arc_core = if is_overdrive { ThemePalette::warn_color() } else { palette.led_core };
    let arc_peak = if is_overdrive { Color32::from_rgb(0xFF, 0xD2, 0x8A) } else { palette.led_peak };
    let arc_glow = if is_overdrive {
        Color32::from_rgba_unmultiplied(0xF0, 0x9C, 0x38, (60.0 * glow).min(255.0) as u8)
    } else {
        palette.glow(glow, 52)
    };
    if norm > 0.005 {
        paint_arc(p, center, arc_r, start_ang, val_ang, 8.5, arc_glow, segmented);
        paint_arc(p, center, arc_r, start_ang, val_ang, 4.2, arc_core, segmented);
        paint_arc(p, center, arc_r, start_ang, val_ang, 1.8, arc_peak, segmented);
    }

    // Outer recessed collar around physical knob
    p.circle_filled(center + Vec2::new(0.0, 2.5), knob_r + 2.5, Color32::from_rgba_premultiplied(0, 0, 0, 145));
    p.circle_filled(center, knob_r + 2.0, Color32::from_rgb(0x14, 0x16, 0x18));

    // Machined metallic dial body with subtle brushed highlight
    p.circle_filled(center, knob_r, Color32::from_rgb(0x3B, 0x3F, 0x45));
    p.circle_stroke(center, knob_r, Stroke::new(1.0, Color32::from_rgb(0x12, 0x13, 0x15)),);
    p.circle_filled(center + Vec2::new(0.0, -knob_r * 0.08), knob_r * 0.84, Color32::from_rgb(0x2D, 0x30, 0x35));
    // Metallic rim arc specular
    paint_arc(p, center, knob_r - 1.5, PI * 1.1, PI * 1.85, 1.2, Color32::from_rgba_premultiplied(255, 255, 255, 45), false);
    // Inner lathe ring
    p.circle_stroke(center, knob_r * 0.62, Stroke::new(0.8, Color32::from_rgba_premultiplied(255, 255, 255, 16)));

    // Pointer notch
    let dir = Vec2::new(val_ang.cos(), val_ang.sin());
    let n0 = center + dir * (knob_r * 0.34);
    let n1 = center + dir * (knob_r * 0.86);
    p.line_segment([n0, n1], Stroke::new(3.6, palette.glow(glow, 95)));
    p.line_segment([n0, n1], Stroke::new(2.0, palette.led_peak));

    // Label + numeric readout
    let label_y = center.y + arc_r + 10.0;
    p.text(
        Pos2::new(rect.center().x, label_y),
        Align2::CENTER_TOP,
        label,
        ThemePalette::mono(9.5),
        ThemePalette::TEXT_MUTED,
    );
    p.text(
        Pos2::new(rect.center().x, label_y + 10.5),
        Align2::CENTER_TOP,
        value_text,
        ThemePalette::mono(10.0),
        if is_overdrive {
            ThemePalette::warn_color()
        } else if norm > 0.01 {
            palette.led_peak
        } else {
            ThemePalette::TEXT_DIM
        },
    );

    response
}

fn paint_arc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    start: f32,
    end: f32,
    width: f32,
    color: Color32,
    segmented: bool,
) {
    if end <= start + 0.001 {
        return;
    }
    if segmented {
        let total_segs = 18;
        let full_start = PI * 0.75;
        let full_sweep = PI * 1.5;
        let seg_step = full_sweep / total_segs as f32;
        for i in 0..total_segs {
            let s0 = full_start + i as f32 * seg_step + 0.03;
            let s1 = full_start + (i + 1) as f32 * seg_step - 0.03;
            if s0 >= end {
                break;
            }
            let clamped_end = s1.min(end);
            if clamped_end > s0 {
                let pts: Vec<Pos2> = (0..=4)
                    .map(|k| {
                        let a = s0 + (clamped_end - s0) * (k as f32 / 4.0);
                        center + Vec2::new(a.cos(), a.sin()) * radius
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(width, color)));
            }
        }
    } else {
        let steps = ((end - start) * 18.0).ceil().max(6.0) as usize;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = start + (end - start) * (i as f32 / steps as f32);
                center + Vec2::new(a.cos(), a.sin()) * radius
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(width, color)));
    }
}

/// Recessed hardware horizontal fader with LED bar groove, tick marks, and knurled thumb cap.
pub fn linear_fader(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
    value_text: &str,
    palette: ThemePalette,
    glow: f32,
    muted: bool,
) -> Response {
    let width = ui.available_width().max(80.0);
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click_and_drag());

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(0.0001);

    let track_pad = 12.0;
    let track_left = rect.left() + track_pad;
    let track_right = rect.right() - track_pad;
    let track_w = (track_right - track_left).max(20.0);
    let track_y = rect.bottom() - 13.0;

    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
            *value = min + t * span;
            response.mark_changed();
        }
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            *value = (*value + scroll * 0.0018 * span).clamp(min, max);
            response.mark_changed();
        }
    }

    let norm = ((*value - min) / span).clamp(0.0, 1.0);
    let p = ui.painter();

    // Header row
    p.text(
        Pos2::new(rect.left() + 2.0, rect.top() + 2.0),
        Align2::LEFT_TOP,
        label,
        ThemePalette::mono(10.5),
        ThemePalette::TEXT_MUTED,
    );
    let is_overdrive = max > 1.05 && *value > 1.005 && !muted;
    let warn_col = ThemePalette::warn_color();
    let warn_peak = Color32::from_rgb(0xFF, 0xD2, 0x8A);

    p.text(
        Pos2::new(rect.right() - 2.0, rect.top() + 2.0),
        Align2::RIGHT_TOP,
        value_text,
        ThemePalette::mono(10.5),
        if muted {
            ThemePalette::TEXT_DIM
        } else if is_overdrive {
            warn_col
        } else {
            palette.led_peak
        },
    );

    // Tick marks along top & bottom of track slot
    let ticks = 10;
    for i in 0..=ticks {
        let x = track_left + track_w * (i as f32 / ticks as f32);
        let len = if i % 5 == 0 { 3.5 } else { 2.0 };
        p.line_segment(
            [Pos2::new(x, track_y - 6.0 - len), Pos2::new(x, track_y - 6.0)],
            Stroke::new(1.0, ThemePalette::TEXT_DIM),
        );
        p.line_segment(
            [Pos2::new(x, track_y + 6.0), Pos2::new(x, track_y + 6.0 + len)],
            Stroke::new(1.0, ThemePalette::TEXT_DIM),
        );
    }

    // Recessed slot
    let slot = Rect::from_min_max(
        Pos2::new(track_left, track_y - 4.0),
        Pos2::new(track_right, track_y + 4.0),
    );
    p.rect_filled(slot, CornerRadius::same(4), ThemePalette::WELL_BG);
    p.rect_stroke(
        slot,
        CornerRadius::same(4),
        Stroke::new(1.0, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );

    // Active LED fill + subtle glow (warns amber above 100% overdrive!)
    let thumb_x = track_left + track_w * norm;
    if norm > 0.005 && !muted {
        let fill = Rect::from_min_max(
            Pos2::new(track_left + 1.5, track_y - 2.5),
            Pos2::new(thumb_x.max(track_left + 4.0), track_y + 2.5),
        );
        let glow_rect = fill.expand2(Vec2::new(1.5, 3.0));
        let glow_col = if is_overdrive {
            Color32::from_rgba_unmultiplied(0xF0, 0x9C, 0x38, (64.0 * glow).min(255.0) as u8)
        } else {
            palette.glow(glow, 58)
        };
        p.rect_filled(glow_rect, CornerRadius::same(5), glow_col);

        // Horizontal gradient dim -> core -> peak
        let mut mesh = Mesh::default();
        mesh.colored_vertex(fill.left_top(), if is_overdrive { Color32::from_rgb(0x4A, 0x2D, 0x10) } else { palette.led_dim });
        mesh.colored_vertex(fill.right_top(), if is_overdrive { warn_peak } else { palette.led_peak });
        mesh.colored_vertex(fill.right_bottom(), if is_overdrive { warn_col } else { palette.led_core });
        mesh.colored_vertex(fill.left_bottom(), if is_overdrive { Color32::from_rgb(0x4A, 0x2D, 0x10) } else { palette.led_dim });
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
    }

    // 100% safe-limit notch when slider supports >100% overdrive
    if max > 1.05 {
        let mark_t = ((1.0 - min) / span).clamp(0.0, 1.0);
        let mx = track_left + track_w * mark_t;
        p.line_segment(
            [Pos2::new(mx, track_y - 8.5), Pos2::new(mx, track_y + 8.5)],
            Stroke::new(1.3, warn_col.gamma_multiply(0.85)),
        );
    }

    // Knurled metallic slider cap
    let cap = Rect::from_center_size(Pos2::new(thumb_x, track_y), Vec2::new(22.0, 17.0));
    p.rect_filled(
        cap.translate(Vec2::new(0.0, 2.0)),
        CornerRadius::same(3),
        Color32::from_rgba_premultiplied(0, 0, 0, 150),
    );
    p.rect_filled(cap, CornerRadius::same(3), ThemePalette::METAL_MID);
    let cap_top = Rect::from_min_max(cap.min, Pos2::new(cap.max.x, cap.center().y));
    p.rect_filled(cap_top, CornerRadius::same(3), ThemePalette::METAL_LIGHT);
    p.rect_stroke(
        cap,
        CornerRadius::same(3),
        Stroke::new(1.0, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );
    // Machined knurling grooves
    for dx in [-6.0, -3.0, 0.0, 3.0, 6.0] {
        let gx = cap.center().x + dx;
        p.line_segment(
            [Pos2::new(gx, cap.top() + 3.0), Pos2::new(gx, cap.bottom() - 3.0)],
            Stroke::new(1.0, Color32::from_rgba_premultiplied(15, 16, 18, 170)),
        );
    }
    // Center hairline indicator matching LED accent
    p.line_segment(
        [
            Pos2::new(cap.center().x, cap.top() + 2.0),
            Pos2::new(cap.center().x, cap.bottom() - 2.0),
        ],
        Stroke::new(1.4, if muted { ThemePalette::TEXT_DIM } else { palette.led_peak }),
    );

    response
}

/// Recessed tactile pill toggle with glowing LED thumb + status dot.
pub fn pill_toggle(
    ui: &mut Ui,
    on: &mut bool,
    label: &str,
    palette: ThemePalette,
    glow: f32,
) -> Response {
    let w = ui.available_width().max(70.0);
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let p = ui.painter();
    p.text(
        Pos2::new(rect.left() + 1.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        ThemePalette::mono(10.0),
        if *on {
            ThemePalette::TEXT_PRIMARY
        } else {
            ThemePalette::TEXT_MUTED
        },
    );

    let pill = Rect::from_center_size(Pos2::new(rect.right() - 20.0, rect.center().y), Vec2::new(36.0, 17.0));
    p.rect_filled(pill, CornerRadius::same(9), ThemePalette::WELL_BG);
    p.rect_stroke(
        pill,
        CornerRadius::same(9),
        Stroke::new(1.0, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );

    let knob_x = if *on { pill.right() - 8.5 } else { pill.left() + 8.5 };
    let knob_c = Pos2::new(knob_x, pill.center().y);
    if *on {
        p.circle_filled(knob_c, 9.5, palette.glow(glow, 68));
        p.circle_filled(knob_c, 5.8, palette.led_core);
        p.circle_filled(knob_c, 3.4, palette.led_peak);
    } else {
        p.circle_filled(knob_c, 5.5, Color32::from_rgb(0x46, 0x4A, 0x52));
        p.circle_filled(knob_c + Vec2::new(0.0, -1.0), 2.5, Color32::from_rgb(0x64, 0x6A, 0x73));
    }

    response
}

/// Square backlit tactile hardware button with crisp vector icons.
pub fn icon_button(
    ui: &mut Ui,
    size: Vec2,
    icon: HardwareIcon,
    caption: &str,
    active: bool,
    palette: ThemePalette,
    glow: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();

    let pressed_off = if response.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let draw_rect = rect.translate(Vec2::new(0.0, pressed_off));

    if active {
        p.rect_filled(
            draw_rect.expand(1.5),
            CornerRadius::same(9),
            palette.glow(glow, 38),
        );
    }

    p.rect_filled(draw_rect, CornerRadius::same(8), ThemePalette::BTN_BOTTOM);
    let top_half = Rect::from_min_max(
        draw_rect.min,
        Pos2::new(draw_rect.max.x, draw_rect.top() + draw_rect.height() * 0.55),
    );
    p.rect_filled(top_half, CornerRadius::same(8), if response.hovered() {
        Color32::from_rgb(0x36, 0x3A, 0x40)
    } else {
        ThemePalette::BTN_TOP
    });

    p.rect_stroke(
        draw_rect,
        CornerRadius::same(8),
        Stroke::new(
            1.1,
            if active {
                palette.led_core
            } else {
                ThemePalette::TILE_BORDER
            },
        ),
        StrokeKind::Inside,
    );

    let icon_color = if active {
        palette.led_peak
    } else if response.hovered() {
        ThemePalette::TEXT_PRIMARY
    } else {
        ThemePalette::TEXT_MUTED
    };

    let c = Pos2::new(
        draw_rect.center().x,
        draw_rect.center().y - if caption.is_empty() { 0.0 } else { 6.5 },
    );
    let s = Stroke::new(1.55, icon_color);

    match icon {
        HardwareIcon::Power => {
            paint_arc(p, c, 6.2, -PI * 0.25, PI * 1.25, 1.8, icon_color, false);
            p.line_segment([c + Vec2::new(0.0, -7.8), c + Vec2::new(0.0, -1.0)], s);
        }
        HardwareIcon::Wave => {
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let x = c.x - 8.0 + t * 16.0;
                    let y = c.y - (t * PI * 2.0).sin() * 5.2;
                    Pos2::new(x, y)
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
        }
        HardwareIcon::Speaker => {
            let body = vec![
                c + Vec2::new(-7.0, -2.5),
                c + Vec2::new(-3.5, -2.5),
                c + Vec2::new(0.5, -6.0),
                c + Vec2::new(0.5, 6.0),
                c + Vec2::new(-3.5, 2.5),
                c + Vec2::new(-7.0, 2.5),
            ];
            p.add(egui::Shape::closed_line(body, s));
            paint_arc(p, c + Vec2::new(1.0, 0.0), 4.0, -0.7, 0.7, 1.5, icon_color, false);
            paint_arc(p, c + Vec2::new(1.0, 0.0), 7.0, -0.7, 0.7, 1.5, icon_color, false);
        }
        HardwareIcon::Mic => {
            let capsule = Rect::from_center_size(c + Vec2::new(0.0, -2.0), Vec2::new(5.6, 9.0));
            p.rect_stroke(capsule, CornerRadius::same(3), s, StrokeKind::Inside);
            paint_arc(p, c + Vec2::new(0.0, -1.0), 5.8, 0.0, PI, 1.5, icon_color, false);
            p.line_segment([c + Vec2::new(0.0, 4.8), c + Vec2::new(0.0, 7.6)], s);
            p.line_segment([c + Vec2::new(-3.5, 7.6), c + Vec2::new(3.5, 7.6)], s);
        }
        HardwareIcon::Lock => {
            let box_r = Rect::from_center_size(c + Vec2::new(0.0, 2.2), Vec2::new(11.0, 8.2));
            p.rect_stroke(box_r, CornerRadius::same(2), s, StrokeKind::Inside);
            paint_arc(p, c + Vec2::new(0.0, -1.8), 3.6, PI, PI * 2.0, 1.6, icon_color, false);
        }
        HardwareIcon::Sliders => {
            for (i, pos_t) in [-5.0, 0.0, 5.0].iter().zip([0.25_f32, 0.75, 0.45]) {
                let x = c.x + i;
                p.line_segment([Pos2::new(x, c.y - 6.5), Pos2::new(x, c.y + 6.5)], Stroke::new(1.4, icon_color));
                let ky = c.y - 5.0 + 10.0 * pos_t;
                p.circle_filled(Pos2::new(x, ky), 2.1, icon_color);
            }
        }
        HardwareIcon::Gear => {
            p.circle_stroke(c, 4.2, s);
            p.circle_filled(c, 1.5, icon_color);
            for i in 0..6 {
                let a = i as f32 * PI / 3.0;
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([c + d * 4.8, c + d * 7.2], s);
            }
        }
        HardwareIcon::Deck => {
            for ry in [-4.0, 2.0] {
                for rx in [-4.5, 1.5] {
                    let dot = Rect::from_center_size(c + Vec2::new(rx + 1.5, ry + 1.0), Vec2::new(4.2, 4.2));
                    p.rect_stroke(dot, CornerRadius::same(1), Stroke::new(1.3, icon_color), StrokeKind::Inside);
                }
            }
        }
    }

    if !caption.is_empty() {
        p.text(
            Pos2::new(draw_rect.center().x, draw_rect.bottom() - 4.0),
            Align2::CENTER_BOTTOM,
            caption,
            ThemePalette::mono(8.2),
            if active { palette.led_peak } else { ThemePalette::TEXT_MUTED },
        );
    }

    response
}

/// 4x2 hardware matrix of tactile EQ preset pads (mirrors reference pad grid).
pub fn preset_matrix(
    ui: &mut Ui,
    active_idx: &mut usize,
    palette: ThemePalette,
    glow: f32,
) -> Option<usize> {
    let mut changed = None;
    let avail = ui.available_width();
    let gap = 4.0;
    let pad_w = ((avail - gap * 3.0) / 4.0).max(20.0);
    let pad_h = 22.0;

    let mut idx = 0;
    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for _col in 0..4 {
                let is_on = *active_idx == idx;
                let preset = EQ_PRESETS[idx];
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(pad_w, pad_h), Sense::click());
                let p = ui.painter();

                if is_on {
                    p.rect_filled(rect.expand(1.5), CornerRadius::same(4), palette.glow(glow, 68));
                    p.rect_filled(rect, CornerRadius::same(3), palette.led_core);
                    p.rect_filled(
                        Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.center().y)),
                        CornerRadius::same(3),
                        palette.led_peak,
                    );
                } else {
                    let shade = match (row * 4 + _col) % 5 {
                        0 => Color32::from_rgb(0x36, 0x3A, 0x40),
                        1 => Color32::from_rgb(0x28, 0x2B, 0x30),
                        2 => Color32::from_rgb(0x45, 0x49, 0x50),
                        3 => Color32::from_rgb(0x1E, 0x20, 0x24),
                        _ => Color32::from_rgb(0x2F, 0x33, 0x38),
                    };
                    p.rect_filled(
                        rect,
                        CornerRadius::same(3),
                        if resp.hovered() { shade.gamma_multiply(1.18) } else { shade },
                    );
                }
                p.rect_stroke(
                    rect,
                    CornerRadius::same(3),
                    Stroke::new(0.8, ThemePalette::WELL_BORDER),
                    StrokeKind::Inside,
                );
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    preset.short,
                    ThemePalette::mono(8.5),
                    if is_on {
                        Color32::from_rgb(0x10, 0x12, 0x14)
                    } else {
                        ThemePalette::TEXT_MUTED
                    },
                );

                if resp.on_hover_text(preset.name).clicked() {
                    *active_idx = idx;
                    changed = Some(idx);
                }
                idx += 1;
            }
        });
        if row == 0 {
            ui.add_space(gap);
        }
    }
    changed
}

/// Recessed dark glass display combining 14-column segmented LED meters + interactive 10-band EQ.
pub fn led_eq_display(
    ui: &mut Ui,
    meter_levels: &[f32; 14],
    peak_holds: &[f32; 14],
    eq_bands: &mut [f32; 10],
    eq_enabled: bool,
    palette: ThemePalette,
    glow: f32,
    height: f32,
) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let p = ui.painter();

    // Dark recessed glass backdrop
    p.rect_filled(rect, CornerRadius::same(8), ThemePalette::DISPLAY_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.2, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 10.0));
    let left_scale_w = 24.0;
    let plot_h = inner.height() - 16.0;
    let plot = Rect::from_min_max(
        Pos2::new(inner.min.x + left_scale_w, inner.min.y),
        Pos2::new(inner.max.x - 4.0, inner.min.y + plot_h),
    );

    // Faint hardware grid lines + dB scale labels (+12, +6, 0, -6, -12)
    let db_labels = ["+12", "+6", "0", "-6", "-12"];
    for row in 0..=4 {
        let y = plot.top() + plot.height() * (row as f32 / 4.0);
        let is_zero = row == 2;
        p.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(
                if is_zero { 1.0 } else { 0.7 },
                if is_zero {
                    Color32::from_rgba_premultiplied(255, 255, 255, 28)
                } else {
                    ThemePalette::DISPLAY_GRID
                },
            ),
        );
        p.text(
            Pos2::new(plot.left() - 5.0, y),
            Align2::RIGHT_CENTER,
            db_labels[row],
            ThemePalette::mono(8.0),
            if is_zero {
                ThemePalette::TEXT_MUTED
            } else {
                ThemePalette::TEXT_DIM
            },
        );
    }
    for col in 0..=9 {
        let x = plot.left() + plot.width() * (col as f32 / 9.0);
        p.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            Stroke::new(0.7, ThemePalette::DISPLAY_GRID),
        );
    }

    // Segmented LED spectrum bars (14 columns x 12 segments)
    let cols = 14;
    let rows = 12;
    let gap_x = 5.0;
    let gap_y = 2.0;
    let col_w = ((plot.width() - gap_x * (cols - 1) as f32) / cols as f32).max(4.0);
    let seg_h = ((plot.height() - gap_y * (rows - 1) as f32) / rows as f32).max(2.0);

    for c in 0..cols {
        let x0 = plot.left() + c as f32 * (col_w + gap_x);
        let active_rows = (meter_levels[c].clamp(0.0, 1.0) * rows as f32).round() as usize;
        let hold_row = ((peak_holds[c].clamp(0.0, 1.0) * rows as f32).round() as usize).saturating_sub(1);

        for r in 0..rows {
            let y1 = plot.bottom() - r as f32 * (seg_h + gap_y);
            let seg = Rect::from_min_max(Pos2::new(x0, y1 - seg_h), Pos2::new(x0 + col_w, y1));
            if r < active_rows {
                let is_top = r + 1 == active_rows;
                let col = if is_top {
                    palette.led_peak
                } else {
                    palette.led_core.gamma_multiply(0.52 + 0.48 * (r as f32 / rows as f32))
                };
                if is_top {
                    p.rect_filled(seg.expand(1.2), CornerRadius::same(1), palette.glow(glow, 60));
                }
                p.rect_filled(seg, CornerRadius::same(1), col);
            } else if r == hold_row && peak_holds[c] > 0.08 {
                p.rect_filled(seg, CornerRadius::same(1), palette.led_peak.gamma_multiply(0.65));
            } else {
                p.rect_filled(seg, CornerRadius::same(1), ThemePalette::SEGMENT_OFF);
            }
        }
    }

    // Handle direct click/drag, double-click reset, and scroll-wheel fine tuning
    let mut eq_changed = false;
    if eq_enabled && (response.dragged() || response.clicked()) {
        if let Some(pos) = response.interact_pointer_pos() {
            if plot.expand(6.0).contains(pos) {
                let tx = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                let band = (tx * 9.0).round() as usize;
                let ty = 1.0 - ((pos.y - plot.top()) / plot.height()).clamp(0.0, 1.0);
                let db = ((ty * 24.0) - 12.0).clamp(-12.0, 12.0);
                eq_bands[band] = (db * 2.0).round() / 2.0; // snap to 0.5 dB
                eq_changed = true;
            }
        }
    }
    if eq_enabled && response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if plot.expand(6.0).contains(pos) {
                let tx = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                let band = (tx * 9.0).round() as usize;
                eq_bands[band] = 0.0;
                eq_changed = true;
            }
        }
    }
    if eq_enabled && response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            if let Some(pos) = ui.ctx().pointer_latest_pos() {
                if plot.expand(6.0).contains(pos) {
                    let tx = ((pos.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
                    let band = (tx * 9.0).round() as usize;
                    let delta = (scroll * 0.025).clamp(-1.5, 1.5);
                    eq_bands[band] = (((eq_bands[band] + delta) * 2.0).round() / 2.0).clamp(-12.0, 12.0);
                    eq_changed = true;
                }
            }
        }
    }

    // EQ curve line & draggable band nodes
    let curve_pts: Vec<Pos2> = (0..10)
        .map(|i| {
            let x = plot.left() + plot.width() * (i as f32 / 9.0);
            let y = plot.center().y - (eq_bands[i] / 12.0) * (plot.height() * 0.44);
            Pos2::new(x, y)
        })
        .collect();

    let curve_col = if eq_enabled {
        Color32::from_rgba_unmultiplied(245, 248, 250, 215)
    } else {
        ThemePalette::TEXT_DIM
    };
    p.add(egui::Shape::line(curve_pts.clone(), Stroke::new(1.8, curve_col)));

    for (i, pt) in curve_pts.iter().enumerate() {
        p.circle_filled(*pt, 4.0, ThemePalette::DISPLAY_BG);
        p.circle_stroke(
            *pt,
            3.5,
            Stroke::new(1.4, if eq_enabled { palette.led_peak } else { ThemePalette::TEXT_DIM }),
        );
        p.text(
            Pos2::new(pt.x, rect.bottom() - 5.0),
            Align2::CENTER_BOTTOM,
            EQ_LABELS[i],
            ThemePalette::mono(8.5),
            ThemePalette::TEXT_DIM,
        );
    }

    eq_changed
}

/// Pure recessed segmented LED spectrum / level meter (no EQ curve overlay) for the Deck view.
pub fn led_spectrum_display(
    ui: &mut Ui,
    meter_levels: &[f32; 14],
    peak_holds: &[f32; 14],
    palette: ThemePalette,
    glow: f32,
    height: f32,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(8), ThemePalette::DISPLAY_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.2, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );

    let plot = rect.shrink2(Vec2::new(10.0, 9.0));
    for row in 0..=4 {
        let y = plot.top() + plot.height() * (row as f32 / 4.0);
        p.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(0.7, ThemePalette::DISPLAY_GRID),
        );
    }

    let cols = 14;
    let rows = 10;
    let gap_x = 5.0;
    let gap_y = 2.0;
    let col_w = ((plot.width() - gap_x * (cols - 1) as f32) / cols as f32).max(4.0);
    let seg_h = ((plot.height() - gap_y * (rows - 1) as f32) / rows as f32).max(2.0);

    for c in 0..cols {
        let x0 = plot.left() + c as f32 * (col_w + gap_x);
        let active_rows = (meter_levels[c].clamp(0.0, 1.0) * rows as f32).round() as usize;
        let hold_row =
            ((peak_holds[c].clamp(0.0, 1.0) * rows as f32).round() as usize).saturating_sub(1);

        for r in 0..rows {
            let y1 = plot.bottom() - r as f32 * (seg_h + gap_y);
            let seg = Rect::from_min_max(Pos2::new(x0, y1 - seg_h), Pos2::new(x0 + col_w, y1));
            if r < active_rows {
                let is_top = r + 1 == active_rows;
                let col = if is_top {
                    palette.led_peak
                } else {
                    palette
                        .led_core
                        .gamma_multiply(0.55 + 0.45 * (r as f32 / rows as f32))
                };
                if is_top {
                    p.rect_filled(seg.expand(1.2), CornerRadius::same(1), palette.glow(glow, 60));
                }
                p.rect_filled(seg, CornerRadius::same(1), col);
            } else if r == hold_row && peak_holds[c] > 0.08 {
                p.rect_filled(
                    seg,
                    CornerRadius::same(1),
                    palette.led_peak.gamma_multiply(0.65),
                );
            } else {
                p.rect_filled(seg, CornerRadius::same(1), ThemePalette::SEGMENT_OFF);
            }
        }
    }
}

/// Tactile vertical graphic EQ channel fader (JamesDSP / hardware rack style).
/// Drag to adjust dB (-12..+12), scroll for fine tuning, double-click to reset to 0.0 dB.
pub fn vertical_eq_fader(
    ui: &mut Ui,
    value_db: &mut f32,
    freq_label: &str,
    height: f32,
    palette: ThemePalette,
    glow: f32,
    enabled: bool,
) -> Response {
    let w = ui.available_width().max(26.0);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(w, height), Sense::click_and_drag());

    let track_top = rect.top() + 20.0;
    let track_bot = rect.bottom() - 20.0;
    let track_h = (track_bot - track_top).max(40.0);
    let cx = rect.center().x;
    let zero_y = track_top + track_h * 0.5;

    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = 1.0 - ((pos.y - track_top) / track_h).clamp(0.0, 1.0);
            let db = (t * 24.0) - 12.0;
            *value_db = ((db * 2.0).round() / 2.0).clamp(-12.0, 12.0);
            response.mark_changed();
        }
    }
    if response.double_clicked() {
        *value_db = 0.0;
        response.mark_changed();
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let delta = (scroll * 0.025).clamp(-1.5, 1.5);
            *value_db = (((*value_db + delta) * 2.0).round() / 2.0).clamp(-12.0, 12.0);
            response.mark_changed();
        }
    }

    let p = ui.painter();

    // Live dB readout at top
    let db_str = if value_db.abs() < 0.05 {
        "0.0".to_string()
    } else {
        format!("{:+.1}", *value_db)
    };
    p.text(
        Pos2::new(cx, rect.top() + 3.0),
        Align2::CENTER_TOP,
        db_str,
        ThemePalette::mono(8.5),
        if !enabled {
            ThemePalette::TEXT_DIM
        } else if value_db.abs() > 0.1 {
            palette.led_peak
        } else {
            ThemePalette::TEXT_MUTED
        },
    );

    // Tick marks along sides (0 dB wider)
    for step in -4..=4 {
        let ty = zero_y - (step as f32 / 4.0) * (track_h * 0.5);
        let len = if step == 0 { 6.0 } else { 3.0 };
        let col = if step == 0 {
            ThemePalette::TEXT_MUTED
        } else {
            ThemePalette::TEXT_DIM
        };
        p.line_segment([Pos2::new(cx - 5.5 - len, ty), Pos2::new(cx - 5.5, ty)], Stroke::new(0.9, col));
        p.line_segment([Pos2::new(cx + 5.5, ty), Pos2::new(cx + 5.5 + len, ty)], Stroke::new(0.9, col));
    }

    // Recessed vertical slot
    let slot = Rect::from_min_max(Pos2::new(cx - 3.5, track_top), Pos2::new(cx + 3.5, track_bot));
    p.rect_filled(slot, CornerRadius::same(3), ThemePalette::WELL_BG);
    p.rect_stroke(
        slot,
        CornerRadius::same(3),
        Stroke::new(0.9, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );

    // Value position
    let norm = ((*value_db + 12.0) / 24.0).clamp(0.0, 1.0);
    let thumb_y = track_bot - norm * track_h;

    // Glowing LED fill from 0 dB center line to thumb
    if enabled && value_db.abs() > 0.1 {
        let y_min = thumb_y.min(zero_y);
        let y_max = thumb_y.max(zero_y);
        let fill = Rect::from_min_max(Pos2::new(cx - 2.0, y_min), Pos2::new(cx + 2.0, y_max));
        p.rect_filled(fill.expand2(Vec2::new(2.0, 0.5)), CornerRadius::same(3), palette.glow(glow, 55));
        p.rect_filled(
            fill,
            CornerRadius::same(2),
            if *value_db > 0.0 {
                palette.led_core
            } else {
                palette.led_core.gamma_multiply(0.65)
            },
        );
    }

    // Knurled horizontal metallic thumb cap
    let cap = Rect::from_center_size(Pos2::new(cx, thumb_y), Vec2::new(20.0, 12.0));
    p.rect_filled(
        cap.translate(Vec2::new(0.0, 1.5)),
        CornerRadius::same(3),
        Color32::from_rgba_premultiplied(0, 0, 0, 150),
    );
    p.rect_filled(cap, CornerRadius::same(3), ThemePalette::METAL_MID);
    p.rect_filled(
        Rect::from_min_max(cap.min, Pos2::new(cap.max.x, cap.center().y)),
        CornerRadius::same(3),
        ThemePalette::METAL_LIGHT,
    );
    p.rect_stroke(
        cap,
        CornerRadius::same(3),
        Stroke::new(0.9, ThemePalette::WELL_BORDER),
        StrokeKind::Inside,
    );
    // Horizontal center hairline matching LED accent
    p.line_segment(
        [Pos2::new(cap.left() + 3.0, cap.center().y), Pos2::new(cap.right() - 3.0, cap.center().y)],
        Stroke::new(1.5, if enabled { palette.led_peak } else { ThemePalette::TEXT_DIM }),
    );

    // Frequency label at bottom
    p.text(
        Pos2::new(cx, rect.bottom() - 3.0),
        Align2::CENTER_BOTTOM,
        freq_label,
        ThemePalette::mono(9.0),
        ThemePalette::TEXT_MUTED,
    );

    response
}
