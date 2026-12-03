use crate::i18n::{Language, UNKNOWN_VALUE};
use crate::metrics::{GRID_VALUE_WIDTH, PARAMETER_VALUE_MIN_WIDTH};
use crate::theme::{add_enabled_ui_once, palette};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, Layout, Vec2};
use flow8_model::{ParameterSpec, specs};

pub(crate) struct ParameterRowResponse {
    user_changed: bool,
}

impl ParameterRowResponse {
    pub(crate) fn changed(&self) -> bool {
        self.user_changed
    }
}

/// One text format for every parameter value: the step's resolution plus a
/// negative-zero guard, so a centered Pan never reads "-0.00".
#[derive(Clone, Copy)]
struct ParameterFormat {
    decimals: usize,
}

impl ParameterFormat {
    fn new(spec: ParameterSpec) -> Self {
        let step = spec.step.unwrap_or(0.01);
        Self {
            decimals: if step >= 1.0 {
                0
            } else if step >= 0.1 {
                1
            } else {
                2
            },
        }
    }

    fn text(self, value: f64) -> String {
        let resolution = 10f64.powi(-(self.decimals as i32));
        let value = if value.abs() < resolution / 2.0 {
            0.0
        } else {
            value
        };
        format!("{value:.prec$}", prec = self.decimals)
    }

    fn parse(self, text: &str) -> Option<f64> {
        text.trim().replace('−', "-").parse::<f64>().ok()
    }

    fn slider<'a>(self, slider: egui::Slider<'a>) -> egui::Slider<'a> {
        slider
            .max_decimals(self.decimals)
            .custom_formatter(move |value, _| self.text(value))
            .custom_parser(move |text| self.parse(text))
    }

    fn value(self, value: egui::DragValue) -> egui::DragValue {
        value
            .max_decimals(self.decimals)
            .custom_formatter(move |amount, _| self.text(amount))
            .custom_parser(move |text| self.parse(text))
    }
}

pub(crate) fn parameter_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    spec: ParameterSpec,
) -> ParameterRowResponse {
    parameter_row_impl(ui, label, Some(value), spec, true, None)
}

/// A parameter the device has not reported yet: the same row, slider parked
/// disabled at its default and the value reading "—".
pub(crate) fn parameter_row_waiting(
    ui: &mut egui::Ui,
    label: &str,
    spec: ParameterSpec,
) -> ParameterRowResponse {
    parameter_row_impl(ui, label, None, spec, true, None)
}

pub(crate) fn parameter_value_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    spec: ParameterSpec,
) -> ParameterRowResponse {
    // A wire-format bound is an encoding guard, not a useful physical slider
    // range. Numeric entry avoids advertising an uncalibrated sweep range.
    parameter_row_impl(ui, label, Some(value), spec, false, None)
}

pub(crate) fn eq_gain_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    language: Language,
) -> ParameterRowResponse {
    parameter_row_impl(
        ui,
        label,
        Some(value),
        specs::EQ_GAIN,
        true,
        Some(language.tr("Double-click to reset gain to 0 dB", "双击将增益归零")),
    )
}

/// Slider cell of a three-column parameter grid. Takes the column width it
/// is given; the value editor lives in the next cell.
pub(crate) fn parameter_slider_cell(
    ui: &mut egui::Ui,
    value: &mut f32,
    spec: ParameterSpec,
    enabled: bool,
) -> egui::Response {
    let format = ParameterFormat::new(spec);
    add_enabled_ui_once(ui, enabled, |ui| {
        ui.add(
            format
                .slider(egui::Slider::new(value, spec.min..=spec.max))
                .show_value(false),
        )
    })
    .inner
}

/// Fixed-width value cell of a three-column parameter grid.
pub(crate) fn parameter_value_cell(
    ui: &mut egui::Ui,
    value: &mut f32,
    spec: ParameterSpec,
    enabled: bool,
) -> egui::Response {
    let format = ParameterFormat::new(spec);
    value_cell(
        ui,
        format
            .value(egui::DragValue::new(value).range(spec.min..=spec.max))
            .speed(spec.step.unwrap_or(0.1))
            .suffix(unit_suffix(spec)),
        enabled,
    )
}

/// Right-aligned value box shared by every grid row, whatever it displays.
/// Narrow with tight padding so the slider next to it keeps its travel.
pub(crate) fn value_cell(
    ui: &mut egui::Ui,
    drag_value: egui::DragValue,
    enabled: bool,
) -> egui::Response {
    let scale = ui.spacing().interact_size.y / 30.0;
    let width = GRID_VALUE_WIDTH * scale;
    add_enabled_ui_once(ui, enabled, |ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(width, ui.spacing().interact_size.y),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().interact_size.x = width;
                ui.spacing_mut().button_padding.x = (4.0 * scale).round_ui();
                ui.add(drag_value)
            },
        )
        .inner
    })
    .inner
}

/// The value slot of a grid row for a value the device has not reported yet:
/// the same box, a dash in the quiet text color instead of a number.
pub(crate) fn value_placeholder(ui: &mut egui::Ui) -> egui::Response {
    let scale = ui.spacing().interact_size.y / 30.0;
    let width = GRID_VALUE_WIDTH * scale;
    ui.allocate_ui_with_layout(
        Vec2::new(width, ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| ui.label(egui::RichText::new(UNKNOWN_VALUE).color(palette(ui).secondary)),
    )
    .inner
}

/// Turns the slider and value cell responses of one grid row into a change.
pub(crate) fn parameter_response(
    ui: &egui::Ui,
    response: egui::Response,
    value: &mut f32,
    original: f32,
) -> ParameterRowResponse {
    ParameterRowResponse {
        user_changed: user_changed(ui, &response, value, original),
    }
}

fn parameter_row_impl(
    ui: &mut egui::Ui,
    label: &str,
    value: Option<&mut f32>,
    spec: ParameterSpec,
    slider: bool,
    reset_hint: Option<&str>,
) -> ParameterRowResponse {
    let colors = palette(ui);
    // An unknown value parks the disabled control at its default; nothing
    // the user does to it counts as an edit.
    let known = value.is_some();
    let mut scratch = spec.default;
    let value = value.unwrap_or(&mut scratch);
    let original = *value;
    let scale = ui.spacing().interact_size.y / 30.0;
    let stacked = ui.available_width() < 330.0 * scale;
    let response = ui
        .vertical(|ui| {
            if stacked {
                ui.label(egui::RichText::new(label).color(colors.text));
            }
            // horizontal() bounds vertical centering to one control row. A bare
            // with_layout() here would center the slider in the remaining viewport.
            ui.horizontal(|ui| {
                if !stacked {
                    ui.label(egui::RichText::new(label).color(colors.text));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Slider's built-in DragValue uses this minimum in both
                    // button and text-edit mode. Reserve the same value column
                    // regardless of a unit suffix or the current number of digits.
                    let value_width = PARAMETER_VALUE_MIN_WIDTH * scale;
                    let slider_width =
                        (ui.available_width() - value_width - 2.0 * ui.spacing().item_spacing.x)
                            .clamp(36.0, 140.0 * scale);
                    ui.spacing_mut().interact_size.x = value_width;
                    ui.spacing_mut().slider_width = slider_width;
                    let format = ParameterFormat::new(spec);
                    let suffix = unit_suffix(spec);
                    let speed = spec.step.unwrap_or(0.1);
                    if slider {
                        // Right-to-left: the value column goes down first so
                        // the dash sits where the number would.
                        if !known {
                            value_dash(ui, value_width);
                        }
                        let mut response = if known {
                            ui.add(
                                format
                                    .slider(
                                        egui::Slider::new(value, spec.min..=spec.max)
                                            .step_by(spec.step.unwrap_or(0.01) as f64)
                                            .suffix(suffix),
                                    )
                                    .show_value(reset_hint.is_none()),
                            )
                        } else {
                            add_enabled_ui_once(ui, false, |ui| {
                                ui.add(
                                    format
                                        .slider(egui::Slider::new(value, spec.min..=spec.max))
                                        .show_value(false),
                                )
                            })
                            .inner
                        };
                        if let Some(hint) = reset_hint {
                            // Keep the value editor separate: double-clicking
                            // the rail resets gain without stealing text edits.
                            if known && ui.is_enabled() && response.double_clicked() {
                                *value = spec.default;
                                response.mark_changed();
                            }
                            response = response.on_hover_text(hint);
                            let value_response = if known {
                                ui.add(
                                    format
                                        .value(
                                            egui::DragValue::new(value).range(spec.min..=spec.max),
                                        )
                                        .speed(speed)
                                        .suffix(suffix),
                                )
                            } else {
                                value_dash(ui, value_width)
                            };
                            response = if value_response.gained_focus()
                                || value_response.has_focus()
                                || value_response.lost_focus()
                            {
                                value_response.union(response)
                            } else {
                                response.union(value_response)
                            };
                        }
                        response
                    } else if known {
                        ui.add(
                            format
                                .value(egui::DragValue::new(value).range(spec.min..=spec.max))
                                .speed(speed)
                                .suffix(suffix),
                        )
                    } else {
                        value_dash(ui, value_width)
                    }
                })
                .inner
            })
            .inner
        })
        .inner;
    ParameterRowResponse {
        user_changed: known && user_changed(ui, &response, value, original),
    }
}

/// A dash occupying `width`, where a known value would show its number.
fn value_dash(ui: &mut egui::Ui, width: f32) -> egui::Response {
    ui.allocate_ui_with_layout(
        Vec2::new(width, ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| ui.label(egui::RichText::new(UNKNOWN_VALUE).color(palette(ui).secondary)),
    )
    .inner
}

/// egui may mark Slider::changed when merely snapping a received device value
/// to a display step. Only a real gesture counts as user intent.
fn user_changed(ui: &egui::Ui, response: &egui::Response, value: &mut f32, original: f32) -> bool {
    let pointer_edit =
        response.dragged() || response.clicked() || response.is_pointer_button_down_on();
    let keyboard_edit = (response.has_focus() || response.lost_focus())
        && ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Key { pressed: true, .. }
                )
            })
        });
    let wheel_edit = response.hovered() && ui.input(|input| input.smooth_scroll_delta.y != 0.0);
    let accessibility_edit = ui.input(|input| {
        use egui::accesskit::Action;
        [Action::Increment, Action::Decrement, Action::SetValue]
            .into_iter()
            .any(|action| input.num_accesskit_action_requests(response.id, action) != 0)
    });
    let changed = response.changed()
        && ui.is_enabled()
        && (pointer_edit || keyboard_edit || wheel_edit || accessibility_edit)
        && (*value - original).abs() > 1.0e-6;
    if !changed {
        *value = original;
    }
    changed
}

fn unit_suffix(spec: ParameterSpec) -> &'static str {
    match spec.unit {
        flow8_model::Unit::Decibels => " dB",
        flow8_model::Unit::Hertz => " Hz",
        _ => "",
    }
}

pub(crate) fn committed_text(
    ui: &mut egui::Ui,
    key: impl std::hash::Hash + std::fmt::Debug,
    value: Option<&str>,
    maximum: usize,
    language: Language,
) -> Option<String> {
    let colors = palette(ui);
    let id = ui.make_persistent_id(key);
    let draft_id = id.with("draft");
    let mut draft = ui
        .ctx()
        .data(|data| data.get_temp::<String>(draft_id))
        .unwrap_or_else(|| value.unwrap_or_default().to_owned());
    let response = ui.add(
        egui::TextEdit::singleline(&mut draft)
            .id(id)
            .hint_text(UNKNOWN_VALUE)
            .desired_width(ui.available_width())
            .min_size(Vec2::new(0.0, ui.spacing().interact_size.y))
            .vertical_align(Align::Center)
            .char_limit(maximum),
    );
    let escape = response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape));
    if escape {
        ui.ctx().data_mut(|data| data.remove::<String>(draft_id));
        response.surrender_focus();
        return None;
    }
    if draft.len() > maximum {
        ui.label(
            egui::RichText::new(language.tr("Name is too long", "名称过长"))
                .color(colors.danger)
                .small(),
        );
    }
    let commit = response.lost_focus()
        || response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if commit && draft.len() <= maximum {
        ui.ctx().data_mut(|data| data.remove::<String>(draft_id));
        return (Some(draft.as_str()) != value).then_some(draft);
    }
    if response.changed()
        || ui
            .ctx()
            .data(|data| data.get_temp::<String>(draft_id))
            .is_some()
    {
        ui.ctx().data_mut(|data| data.insert_temp(draft_id, draft));
    }
    None
}
