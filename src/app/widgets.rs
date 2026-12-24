//! Theme, colors and reusable drawing helpers for the GUI.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Label, Margin, Painter, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::config::Bindings;
use crate::gamepad::{GamepadState, Target};

pub const BG: Color32 = Color32::from_rgb(0x0f, 0x11, 0x17);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x15, 0x18, 0x21);
pub const BG_CARD: Color32 = Color32::from_rgb(0x1b, 0x1f, 0x2b);
pub const BG_INSET: Color32 = Color32::from_rgb(0x11, 0x14, 0x1c);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x24, 0x2b, 0x3c);
pub const BORDER: Color32 = Color32::from_rgb(0x2a, 0x31, 0x42);
pub const GRID_LINE: Color32 = Color32::from_rgb(0x22, 0x28, 0x36);
pub const ACCENT: Color32 = Color32::from_rgb(0x7a, 0xa2, 0xf7);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x2b, 0x3a, 0x5c);
pub const TEXT: Color32 = Color32::from_rgb(0xdc, 0xe2, 0xef);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8c, 0x95, 0xa8);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x5e, 0x67, 0x7a);
pub const OK: Color32 = Color32::from_rgb(0x6f, 0xc3, 0x8a);
pub const WARN: Color32 = Color32::from_rgb(0xe2, 0xb3, 0x6a);
pub const ERR: Color32 = Color32::from_rgb(0xe6, 0x74, 0x7c);

/// Dark, premium look: dark panels, quiet cards, one accent color.
pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.visuals = visuals();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
    });
}

fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG_PANEL;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.faint_bg_color = BG_CARD;
    v.extreme_bg_color = BG_INSET;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = ERR;
    v.slider_trailing_fill = true;
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    let (noninteractive, inactive, hovered, active, open) = (
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    );
    noninteractive.bg_fill = BG_PANEL;
    noninteractive.weak_bg_fill = BG_PANEL;
    noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    noninteractive.corner_radius = CornerRadius::same(6);

    inactive.bg_fill = BG_CARD;
    inactive.weak_bg_fill = BG_CARD;
    inactive.bg_stroke = Stroke::new(1.0, BORDER);
    inactive.fg_stroke = Stroke::new(1.0, TEXT);
    inactive.corner_radius = CornerRadius::same(6);

    hovered.bg_fill = BG_HOVER;
    hovered.weak_bg_fill = BG_HOVER;
    hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    hovered.fg_stroke = Stroke::new(1.0, TEXT);
    hovered.corner_radius = CornerRadius::same(6);

    active.bg_fill = ACCENT_SOFT;
    active.weak_bg_fill = ACCENT_SOFT;
    active.bg_stroke = Stroke::new(1.0, ACCENT);
    active.fg_stroke = Stroke::new(1.0, TEXT);
    active.corner_radius = CornerRadius::same(6);

    open.bg_fill = BG_CARD;
    open.weak_bg_fill = BG_CARD;
    open.bg_stroke = Stroke::new(1.0, BORDER);
    open.fg_stroke = Stroke::new(1.0, TEXT);
    open.corner_radius = CornerRadius::same(6);

    v
}

/// A rounded card that fills the available width.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::default()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).strong().color(TEXT));
    ui.add_space(2.0);
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(23.0).strong().color(TEXT));
    ui.label(RichText::new(subtitle).size(12.5).color(TEXT_DIM));
    ui.add_space(8.0);
}

pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::default()
        .fill(BG_INSET)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(20)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(color));
        });
}

pub fn status_row(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        status_dot(ui, color);
        ui.add_sized(
            [200.0, 18.0],
            Label::new(RichText::new(label).color(TEXT_DIM).size(12.5)),
        );
        ui.label(RichText::new(value).color(color).size(12.5));
    });
}

/// Colored notice with a dismiss button. Returns true when dismissed.
pub fn banner(ui: &mut Ui, color: Color32, text: &str) -> bool {
    let mut dismissed = false;
    egui::Frame::default()
        .fill(BG_INSET)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                status_dot(ui, color);
                ui.label(RichText::new(text).color(TEXT).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Dismiss").size(11.5)))
                        .clicked()
                    {
                        dismissed = true;
                    }
                });
            });
        });
    dismissed
}

/// One `<label> ......... <widget>` row inside an indented grid-ish layout.
pub fn slider_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
    hint: &str,
) -> bool {
    let response = egui::Slider::new(value, range)
        .text(label)
        .fixed_decimals(decimals);
    let response = ui.add_sized([ui.available_width(), 22.0], response);
    response.on_hover_text(hint).changed()
}

/// Axis-style slider row for integer values.
pub fn slider_row_u32(
    ui: &mut Ui,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    hint: &str,
) -> bool {
    let response = egui::Slider::new(value, range).text(label);
    let response = ui.add_sized([ui.available_width(), 22.0], response);
    response.on_hover_text(hint).changed()
}

/// Live stick visualization: outer ring, crosshair and the current deflection.
pub fn stick_visual(ui: &mut Ui, caption: &str, value: [f32; 2], diameter: f32) {
    let size = Vec2::new(diameter + 40.0, diameter + 52.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center() - Vec2::new(0.0, 12.0);
    let r = diameter / 2.0;

    painter.circle_filled(center, r, BG_INSET);
    painter.circle_stroke(center, r, Stroke::new(1.0, BORDER));
    painter.circle_stroke(center, r * 0.55, Stroke::new(1.0, GRID_LINE));
    painter.line_segment(
        [center - Vec2::new(r, 0.0), center + Vec2::new(r, 0.0)],
        Stroke::new(1.0, GRID_LINE),
    );
    painter.line_segment(
        [center - Vec2::new(0.0, r), center + Vec2::new(0.0, r)],
        Stroke::new(1.0, GRID_LINE),
    );

    let x = value[0].clamp(-1.0, 1.0);
    let y = value[1].clamp(-1.0, 1.0);
    let dot = center + Vec2::new(x * r, y * r);
    painter.line_segment([center, dot], Stroke::new(2.0, ACCENT_SOFT));
    painter.circle_filled(dot, 9.0, ACCENT);
    painter.circle_stroke(dot, 9.0, Stroke::new(2.0, TEXT));
    painter.text(
        Pos2::new(rect.center().x, rect.max.y - 10.0),
        Align2::CENTER_BOTTOM,
        caption,
        FontId::proportional(12.0),
        TEXT_DIM,
    );
}

/// Horizontal axis bar used by the controller tester.
pub fn axis_bar(ui: &mut Ui, name: &str, value: i16, centered: bool) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [28.0, 16.0],
            Label::new(RichText::new(name).monospace().size(11.0).color(TEXT_DIM)),
        );
        let (rect, _) = ui.allocate_exact_size(Vec2::new(210.0, 12.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6, BG_INSET);
        if centered {
            let mid = rect.center().x;
            let end = mid + (value as f32 / 32767.0).clamp(-1.0, 1.0) * (rect.width() * 0.5 - 2.0);
            let bar = Rect::from_min_max(
                Pos2::new(mid.min(end), rect.min.y + 2.0),
                Pos2::new(mid.max(end), rect.max.y - 2.0),
            );
            painter.rect_filled(bar, 3, ACCENT);
            painter.line_segment(
                [Pos2::new(mid, rect.min.y), Pos2::new(mid, rect.max.y)],
                Stroke::new(1.0, BORDER),
            );
        } else {
            let width = (value as f32 / 32767.0).clamp(0.0, 1.0) * (rect.width() - 4.0);
            if width > 0.5 {
                let bar = Rect::from_min_size(
                    Pos2::new(rect.min.x + 2.0, rect.min.y + 2.0),
                    Vec2::new(width, rect.height() - 4.0),
                );
                painter.rect_filled(bar, 3, ACCENT);
            }
        }
        ui.label(
            RichText::new(format!("{value:6}"))
                .monospace()
                .size(11.0)
                .color(TEXT_DIM),
        );
    });
}

/// Clickable controller diagram. Returns the target whose control was clicked.
pub fn controller_visual(
    ui: &mut Ui,
    bindings: &Bindings,
    state: &GamepadState,
    pending: Option<Target>,
) -> Option<Target> {
    let (outer, _) = ui.allocate_exact_size(Vec2::new(600.0, 320.0), Sense::hover());
    let painter = ui.painter_at(outer);
    let o = outer.min;
    let r =
        |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(o + Vec2::new(x, y), Vec2::new(w, h));

    painter.rect(
        r(36.0, 66.0, 528.0, 246.0),
        CornerRadius::same(70),
        BG_CARD,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );

    let mut hits: Vec<(Rect, Target)> = Vec::new();
    let pill = |painter: &Painter,
                rect: Rect,
                target: Target,
                label: &str,
                round: u8,
                hits: &mut Vec<(Rect, Target)>| {
        let pressed = state.is_pressed(target);
        let is_pending = pending == Some(target);
        let fill = if pressed { ACCENT_SOFT } else { BG_INSET };
        let stroke = if is_pending {
            Stroke::new(2.0, ACCENT)
        } else if pressed {
            Stroke::new(1.5, ACCENT)
        } else {
            Stroke::new(1.0, BORDER)
        };
        painter.rect(
            rect,
            CornerRadius::same(round),
            fill,
            stroke,
            StrokeKind::Inside,
        );
        let bound = bindings.get(target).map(|s| s.label()).unwrap_or_default();
        let c = rect.center();
        painter.text(
            Pos2::new(c.x, c.y - 5.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.0),
            TEXT,
        );
        painter.text(
            Pos2::new(c.x, c.y + 8.0),
            Align2::CENTER_CENTER,
            bound,
            FontId::proportional(9.5),
            if is_pending { ACCENT } else { TEXT_DIM },
        );
        hits.push((rect, target));
    };

    pill(
        &painter,
        r(76.0, 2.0, 84.0, 30.0),
        Target::LeftTrigger,
        "LT",
        7,
        &mut hits,
    );
    pill(
        &painter,
        r(76.0, 38.0, 84.0, 26.0),
        Target::LeftBumper,
        "LB",
        7,
        &mut hits,
    );
    pill(
        &painter,
        r(440.0, 2.0, 84.0, 30.0),
        Target::RightTrigger,
        "RT",
        7,
        &mut hits,
    );
    pill(
        &painter,
        r(440.0, 38.0, 84.0, 26.0),
        Target::RightBumper,
        "RB",
        7,
        &mut hits,
    );
    pill(
        &painter,
        r(232.0, 84.0, 46.0, 26.0),
        Target::Back,
        "Back",
        13,
        &mut hits,
    );
    pill(
        &painter,
        r(332.0, 84.0, 46.0, 26.0),
        Target::Start,
        "Start",
        13,
        &mut hits,
    );

    // Guide is a circle.
    {
        let rect = r(291.0, 83.0, 28.0, 28.0);
        let pressed = state.is_pressed(Target::Guide);
        let is_pending = pending == Some(Target::Guide);
        let fill = if pressed { ACCENT_SOFT } else { BG_INSET };
        let stroke = if is_pending {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::new(1.0, BORDER)
        };
        painter.circle_filled(rect.center(), 14.0, fill);
        painter.circle_stroke(rect.center(), 14.0, stroke);
        let bound = bindings
            .get(Target::Guide)
            .map(|s| s.label())
            .unwrap_or_default();
        painter.text(
            Pos2::new(rect.center().x, rect.center().y - 5.0),
            Align2::CENTER_CENTER,
            "Guide",
            FontId::proportional(7.5),
            TEXT,
        );
        painter.text(
            Pos2::new(rect.center().x, rect.center().y + 6.0),
            Align2::CENTER_CENTER,
            bound,
            FontId::proportional(8.5),
            if is_pending { ACCENT } else { TEXT_DIM },
        );
        hits.push((rect, Target::Guide));
    }

    // ABXY diamond.
    pill(
        &painter,
        r(436.0, 91.0, 38.0, 38.0),
        Target::Y,
        "Y",
        19,
        &mut hits,
    );
    pill(
        &painter,
        r(402.0, 131.0, 38.0, 38.0),
        Target::X,
        "X",
        19,
        &mut hits,
    );
    pill(
        &painter,
        r(470.0, 131.0, 38.0, 38.0),
        Target::B,
        "B",
        19,
        &mut hits,
    );
    pill(
        &painter,
        r(436.0, 169.0, 38.0, 38.0),
        Target::A,
        "A",
        19,
        &mut hits,
    );

    // Sticks.
    let stick = |painter: &Painter,
                 center: Pos2,
                 target: Target,
                 value: [f32; 2],
                 hits: &mut Vec<(Rect, Target)>| {
        let pressed = state.is_pressed(target);
        let is_pending = pending == Some(target);
        let ring = if is_pending { ACCENT } else { BORDER };
        painter.circle_filled(center, 30.0, BG_INSET);
        painter.circle_stroke(center, 30.0, Stroke::new(1.0, ring));
        painter.circle_stroke(center, 15.0, Stroke::new(1.0, GRID_LINE));
        let offset = Vec2::new(
            value[0].clamp(-1.0, 1.0) * 16.0,
            value[1].clamp(-1.0, 1.0) * 16.0,
        );
        let knob = center + offset;
        painter.circle_filled(knob, 10.0, ACCENT_SOFT);
        painter.circle_stroke(
            knob,
            10.0,
            Stroke::new(if pressed { 2.0 } else { 1.0 }, ACCENT),
        );
        let bound = bindings.get(target).map(|s| s.label()).unwrap_or_default();
        painter.text(
            Pos2::new(center.x, center.y + 42.0),
            Align2::CENTER_CENTER,
            format!("{}: {}", target.label(), bound),
            FontId::proportional(10.5),
            if is_pending { ACCENT } else { TEXT_DIM },
        );
        hits.push((Rect::from_center_size(center, Vec2::splat(60.0)), target));
    };
    stick(
        &painter,
        o + Vec2::new(140.0, 185.0),
        Target::LeftStick,
        state.left,
        &mut hits,
    );
    stick(
        &painter,
        o + Vec2::new(395.0, 248.0),
        Target::RightStick,
        state.right,
        &mut hits,
    );

    // D-pad cross.
    {
        let cross_fill = BG_INSET;
        painter.rect(
            r(199.0, 224.0, 72.0, 24.0),
            CornerRadius::same(5),
            cross_fill,
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        painter.rect(
            r(223.0, 200.0, 24.0, 72.0),
            CornerRadius::same(5),
            cross_fill,
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        let cells = [
            (
                r(223.0, 200.0, 24.0, 24.0),
                Target::DPadUp,
                [[0.0, 6.0], [-5.0, 12.0], [5.0, 12.0]],
            ),
            (
                r(223.0, 248.0, 24.0, 24.0),
                Target::DPadDown,
                [[0.0, 18.0], [-5.0, 12.0], [5.0, 12.0]],
            ),
            (
                r(199.0, 224.0, 24.0, 24.0),
                Target::DPadLeft,
                [[6.0, 0.0], [12.0, -5.0], [12.0, 5.0]],
            ),
            (
                r(247.0, 224.0, 24.0, 24.0),
                Target::DPadRight,
                [[18.0, 0.0], [12.0, -5.0], [12.0, 5.0]],
            ),
        ];
        for (rect, target, offset) in cells {
            let pressed = state.is_pressed(target);
            let is_pending = pending == Some(target);
            if is_pending {
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(5),
                    Stroke::new(2.0, ACCENT),
                    StrokeKind::Inside,
                );
            } else if pressed {
                painter.rect_filled(rect, CornerRadius::same(5), ACCENT_SOFT);
            }
            let p = |dx: f32, dy: f32| rect.min + Vec2::new(dx, dy);
            let a = p(offset[0][0], offset[0][1]);
            let b = p(offset[1][0], offset[1][1]);
            let c = p(offset[2][0], offset[2][1]);
            painter.line_segment([b, a], Stroke::new(2.0, TEXT_DIM));
            painter.line_segment([a, c], Stroke::new(2.0, TEXT_DIM));
            hits.push((rect, target));
        }
    }

    let mut clicked = None;
    for (rect, target) in &hits {
        let response = ui.interact(
            *rect,
            ui.scope_id().with(("controller-target", *target)),
            Sense::click(),
        );
        let response = response.on_hover_text(format!("Click to bind {}", target.label()));
        if response.clicked() {
            clicked = Some(*target);
        }
        if response.hovered() {
            painter.rect_stroke(
                *rect,
                CornerRadius::same(6),
                Stroke::new(1.0, ACCENT),
                StrokeKind::Inside,
            );
        }
    }
    clicked
}
