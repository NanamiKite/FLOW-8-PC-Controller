use crate::metrics::{STATE_BUTTON_MIN_WIDTH, TAB_BUTTON_MIN_WIDTH};
use crate::theme::{accent_text, palette, state_style, tab_style};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

// Trough padding of a segmented control and the gap between neighbouring
// segments, in points at 100% scale.
const SEGMENT_PADDING: f32 = 2.0;
const SEGMENT_GAP: f32 = 2.0;

/// A view or bus tab: text only until selected, then the accent.
pub(crate) fn small_tab(ui: &mut egui::Ui, selected: bool, label: &str) -> Response {
    let colors = palette(ui);
    let accent = colors.accent;
    let (text, fill) = tab_style(colors, ui.visuals().dark_mode, selected);
    selection_button(
        ui,
        selected,
        label,
        accent,
        SelectionButtonStyle {
            text,
            fill,
            stroke: Stroke::new(0.0, Color32::TRANSPARENT),
            radius: 5.0,
            size: None,
            min_width: TAB_BUTTON_MIN_WIDTH,
            feedback: true,
            elide: false,
        },
    )
}

/// Text, fill and stroke of a state button for the current theme.
fn state_button_style(
    ui: &egui::Ui,
    selected: bool,
    accent: Color32,
) -> (Color32, Color32, Stroke) {
    state_style(palette(ui), ui.visuals().dark_mode, selected, accent)
}

pub(crate) fn state_button(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    accent: Color32,
) -> Response {
    let (text, fill, stroke) = state_button_style(ui, selected, accent);
    selection_button(
        ui,
        selected,
        label,
        accent,
        SelectionButtonStyle {
            text,
            fill,
            stroke,
            radius: 5.0,
            size: None,
            min_width: STATE_BUTTON_MIN_WIDTH,
            feedback: true,
            elide: false,
        },
    )
}

pub(crate) fn mute_button(ui: &mut egui::Ui, muted: bool, label: &str) -> Response {
    let colors = palette(ui);
    state_button(ui, muted, label, colors.danger_fill)
}

/// Same look as [`state_button`], exactly `size` wide and tall: the caller
/// has already made sure the label fits, so no minimum width applies.
pub(crate) fn state_button_sized(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    accent: Color32,
    size: Vec2,
) -> Response {
    let (text, fill, stroke) = state_button_style(ui, selected, accent);
    selection_button(
        ui,
        selected,
        label,
        accent,
        SelectionButtonStyle {
            text,
            fill,
            stroke,
            radius: 5.0,
            size: Some(size),
            min_width: 0.0,
            feedback: true,
            elide: false,
        },
    )
}

/// A plain action such as Apply or Refresh: the look of an unselected state
/// button, never selected.
pub(crate) fn action_button(ui: &mut egui::Ui, label: &str) -> Response {
    let colors = palette(ui);
    selection_button(
        ui,
        false,
        label,
        colors.accent,
        SelectionButtonStyle {
            text: colors.text,
            fill: colors.control_surface,
            stroke: Stroke::new(1.0, colors.control_border),
            radius: 5.0,
            size: None,
            min_width: STATE_BUTTON_MIN_WIDTH,
            feedback: true,
            elide: false,
        },
    )
}

/// A toggle that opens a panel, such as Details: "on" means the panel is
/// open, shown as the accent text and frame on the neutral fill, so the
/// solid accent stays with the tab of the panel below it.
pub(crate) fn panel_toggle(ui: &mut egui::Ui, open: bool, label: &str) -> Response {
    let colors = palette(ui);
    selection_button(
        ui,
        open,
        label,
        colors.accent,
        SelectionButtonStyle {
            text: if open {
                accent_text(colors)
            } else {
                colors.text
            },
            fill: colors.control_surface,
            stroke: Stroke::new(
                1.0,
                if open {
                    colors.accent
                } else {
                    colors.control_border
                },
            ),
            radius: 5.0,
            size: None,
            min_width: STATE_BUTTON_MIN_WIDTH,
            feedback: true,
            elide: false,
        },
    )
}

/// The channel-name button of a strip: exactly `size`, with the selection
/// fill of the theme when the channel is selected. A name wider than the
/// button is elided.
pub(crate) fn name_button(ui: &mut egui::Ui, selected: bool, label: &str, size: Vec2) -> Response {
    let colors = palette(ui);
    let visuals = ui.visuals();
    let (text, fill) = if selected {
        if visuals.dark_mode {
            (colors.text, visuals.selection.bg_fill)
        } else {
            (Color32::WHITE, colors.accent)
        }
    } else {
        (colors.text, visuals.widgets.inactive.weak_bg_fill)
    };
    selection_button(
        ui,
        selected,
        label,
        colors.accent,
        SelectionButtonStyle {
            text,
            fill,
            stroke: Stroke::new(1.0, colors.control_border),
            radius: 5.0,
            size: Some(size),
            min_width: 0.0,
            feedback: false,
            elide: true,
        },
    )
}

/// A choice between exclusive options: one dark trough, every option a
/// segment inside it, the selected one carrying the accent. Reads as a
/// single control, unlike a row of separate Off/On buttons. Returns the
/// option the user picked. The trough is `row_height` tall and each segment
/// `choice_width` wide, the same envelope a row of state buttons would take.
pub(crate) fn segmented_choice<T: Copy + PartialEq, const N: usize>(
    ui: &mut egui::Ui,
    value: Option<T>,
    choices: [(T, &str); N],
    accent: Color32,
    choice_width: f32,
    row_height: f32,
    scale: f32,
) -> Option<T> {
    let colors = palette(ui);
    let padding = (SEGMENT_PADDING * scale).round_ui();
    let trough_rim = padding + 1.0;
    let mut selected = None;
    egui::Frame::new()
        .fill(colors.segment_trough)
        .stroke(Stroke::new(1.0, colors.control_border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(
            padding.round() as i8,
            padding.round() as i8,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = (SEGMENT_GAP * scale).round_ui();
            // A state button carries its own one-point stroke on each side;
            // the trough takes that over, so the group keeps its budget.
            let size = Vec2::new(choice_width - 2.0, row_height - 2.0 * trough_rim);
            for (candidate, label) in choices {
                if segment(ui, value == Some(candidate), label, accent, size).clicked() {
                    selected = Some(candidate);
                }
            }
        });
    selected
}

/// One segment of a [`segmented_choice`]: no chrome of its own, so the
/// trough is the frame and only the selected segment is filled.
fn segment(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    accent: Color32,
    size: Vec2,
) -> Response {
    let colors = palette(ui);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (text, fill, stroke) = state_button_style(ui, selected, accent);
    if selected {
        ui.painter().rect_filled(rect, 4.0, fill);
        ui.painter()
            .rect_stroke(rect.shrink(0.5), 4.0, stroke, StrokeKind::Inside);
    } else if response.hovered() && ui.is_enabled() {
        ui.painter()
            .rect_filled(rect, 4.0, colors.control_hover_surface);
    }
    if response.has_focus() && !selected {
        ui.painter().rect_stroke(
            rect.shrink(0.5),
            4.0,
            Stroke::new(1.0, colors.accent),
            StrokeKind::Inside,
        );
    }
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), button_font(ui), text);
    ui.painter().galley(
        (rect.center() - galley.size() / 2.0).round_ui(),
        galley,
        text,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Label font of every painted button: the one egui's own `Button` uses,
/// so replacing a stock button changes no glyph.
fn button_font(ui: &egui::Ui) -> FontId {
    egui::TextStyle::Body.resolve(ui.style())
}

/// Label of a button at most `max_width` wide; a longer name is elided
/// with "…", as `Button::truncate` did.
fn elided_label(ui: &egui::Ui, label: &str, color: Color32, max_width: f32) -> Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(label.to_owned(), button_font(ui), color);
    job.wrap.max_width = max_width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

struct SelectionButtonStyle {
    text: Color32,
    fill: Color32,
    stroke: Stroke,
    radius: f32,
    /// Fixed size; `None` sizes the button to its label, at least `min_width`.
    size: Option<Vec2>,
    min_width: f32,
    /// Hover outline and press wash, as on the state buttons.
    feedback: bool,
    /// Elide a label wider than the button instead of letting it overflow.
    elide: bool,
}

/// A button painted into an exactly allocated rect. A stock `egui::Button`
/// is taller than the control height: its label uses the body text style,
/// and padding and stroke come on top. Wrapped in a fixed-height slot, each
/// such button stretches its row and nudges the next one down, one or two
/// points per button. Painted here, every button of a size shares the same
/// top and bottom edge, whatever its label.
fn selection_button(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    accent: Color32,
    style: SelectionButtonStyle,
) -> Response {
    let padding = ui.spacing().button_padding.x;
    let height = ui.spacing().interact_size.y;
    let size = style.size.unwrap_or_else(|| {
        let text = ui
            .painter()
            .layout_no_wrap(label.to_owned(), button_font(ui), Color32::PLACEHOLDER)
            .size()
            .x;
        Vec2::new((text + 2.0 * padding).ceil().max(style.min_width), height)
    });
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    paint_selection_button(ui, rect, response, selected, label, accent, style)
}

/// Same look as [`state_button_sized`], placed at `rect` instead of at the
/// cursor: for a canvas that positions its controls itself, like the stage
/// cards. Nothing is allocated; the caller has reserved the area.
pub(crate) fn state_button_at(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    accent: Color32,
    rect: Rect,
) -> Response {
    let (text, fill, stroke) = state_button_style(ui, selected, accent);
    let response = ui.interact(
        rect,
        ui.id().with((
            "button-at",
            label,
            rect.left().to_bits(),
            rect.top().to_bits(),
        )),
        Sense::click(),
    );
    paint_selection_button(
        ui,
        rect,
        response,
        selected,
        label,
        accent,
        SelectionButtonStyle {
            text,
            fill,
            stroke,
            radius: 5.0,
            size: Some(rect.size()),
            min_width: 0.0,
            feedback: true,
            elide: false,
        },
    )
}

fn paint_selection_button(
    ui: &mut egui::Ui,
    rect: Rect,
    response: Response,
    selected: bool,
    label: &str,
    accent: Color32,
    mut style: SelectionButtonStyle,
) -> Response {
    let enabled = ui.is_enabled();
    // A disabled button is drawn explicitly: quiet text, a flat surface and
    // the weak frame, so enabled and disabled read apart in both themes
    // without relying on egui's disabled alpha alone (which still applies
    // around it).
    if !enabled {
        let colors = palette(ui);
        style.text = colors.secondary;
        style.fill = colors.surface_alt;
        style.stroke = Stroke::new(1.0, colors.border);
    }
    let painter = ui.painter().clone();
    let padding = ui.spacing().button_padding.x;
    let size = rect.size();
    let galley = if style.elide {
        elided_label(ui, label, style.text, (size.x - 2.0 * padding).max(0.0))
    } else {
        ui.painter()
            .layout_no_wrap(label.to_owned(), button_font(ui), style.text)
    };
    painter.rect_filled(rect, style.radius, style.fill);
    if style.stroke.width > 0.0 {
        painter.rect_stroke(
            rect.shrink(0.5),
            style.radius,
            style.stroke,
            StrokeKind::Inside,
        );
    }
    // Whole-pixel text origin, like a laid-out label, so the glyphs stay crisp.
    let text_origin = (rect.center() - galley.size() / 2.0).round_ui();
    painter.galley(text_origin, galley, style.text);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, label)
    });
    if !enabled {
        return response;
    }
    if style.feedback {
        enhanced_click_feedback(ui, response, selected, accent)
    } else {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

fn enhanced_click_feedback(
    ui: &egui::Ui,
    response: Response,
    selected: bool,
    accent: Color32,
) -> Response {
    if response.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(response.rect.shrink(1.0), 5.0, accent.gamma_multiply(0.28));
    }
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(0.5),
            5.0,
            Stroke::new(if selected { 2.0 } else { 1.5 }, accent),
            StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn badge(ui: &mut egui::Ui, label: &str, active: bool) {
    let colors = palette(ui);
    ui.label(
        egui::RichText::new(label)
            .text_style(egui::TextStyle::Button)
            .strong()
            .color(if active {
                colors.active_badge_text
            } else {
                colors.secondary
            })
            .background_color(if active {
                colors.active_badge_surface
            } else {
                colors.control_surface
            }),
    );
}
