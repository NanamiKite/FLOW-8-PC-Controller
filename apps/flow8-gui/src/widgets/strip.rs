use crate::i18n::{Language, UNKNOWN_VALUE, display_name};
use crate::metrics::{
    STRIP_BUTTON_PADDING, STRIP_FRAME_INSET, STRIP_METER_MIN_WIDTH, STRIP_STATUS_HEIGHT, UiMetrics,
    strip_footer_height, strip_header_height,
};
use crate::theme::palette;
use crate::widgets::{
    badge, fader_level_text, fader_min_width, fader_sized, meter_widget_sized, name_button,
    pan_control, pan_text, state_button_sized,
};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, Layout, Sense, Stroke, Vec2};
use flow8_model::{InputChannelState, InputId, MixDestination};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum StripAction {
    Select,
    Route(f32),
    Pan(f32),
    Mute(bool),
    Solo(bool),
}

/// Narrowest strip that still holds the fader with its scale labels next to
/// the meter, and MUTE next to SOLO: the wider of the two rows inside the frame.
pub(crate) fn channel_min_width(ui: &egui::Ui, metrics: UiMetrics, language: Language) -> f32 {
    let fader_row = fader_min_width(ui) + metrics.spacing + STRIP_METER_MIN_WIDTH;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let label_width = [language.tr("MUTE", "静音"), language.tr("SOLO", "独奏")]
        .into_iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap(label.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let footer = 2.0 * (label_width + 2.0 * (STRIP_BUTTON_PADDING * metrics.ui_scale).round_ui())
        + metrics.spacing;
    fader_row.max(footer).ceil() + STRIP_FRAME_INSET
}

pub(crate) fn mixer_divider(ui: &mut egui::Ui, width: f32, height: f32) {
    let colors = palette(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0, colors.mixer_divider),
    );
}

/// A fixed-height block. Unlike a minimum height, it cannot move the fader
/// endpoints when the contents differ between strips.
fn strip_block(
    ui: &mut egui::Ui,
    salt: &'static str,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height).round_ui(), Sense::hover());
    // Use the same aligned bounds for child layout and clipping.
    let rect = rect.round_ui();
    let mut block = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(salt)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Center)),
    );
    block.set_clip_rect(ui.clip_rect().intersect(rect));
    add(&mut block);
}

/// Centers a row of controls in an exactly sized slot. Each widget keeps its
/// own width; a justified layout would stretch the first one across the row.
fn strip_row(ui: &mut egui::Ui, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, height).round_ui(),
        Layout::left_to_right(Align::Center).with_main_align(Align::Center),
        add,
    );
}

pub(crate) fn strip_controls(
    ui: &mut egui::Ui,
    width: f32,
    metrics: UiMetrics,
    show_icons: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    strip_block(
        ui,
        "strip-header",
        width,
        strip_header_height(metrics, show_icons),
        add,
    );
}

pub(crate) fn channel_strip(
    ui: &mut egui::Ui,
    channel: &InputChannelState,
    meter_db: f32,
    eq_modified: bool,
    destination: MixDestination,
    selected: bool,
    source_heading: &'static str,
    language: Language,
    show_channel_icons: bool,
    show_mute_buttons: bool,
    metrics: UiMetrics,
    strip_width: f32,
    fader_height: f32,
) -> Option<StripAction> {
    let colors = palette(ui);
    let mut action = None;
    egui::Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(
            1.0,
            if selected {
                colors.accent
            } else {
                colors.border
            },
        ))
        .corner_radius(8)
        .inner_margin(8)
        .show(ui, |ui| {
            // strip_width includes the frame margin and stroke. LayoutMetrics
            // never hands us less than channel_min_width. The row's widened
            // strip gap must not leak between the fader and the meter.
            let content_width = (strip_width - STRIP_FRAME_INSET).max(0.0).round_ui();
            ui.spacing_mut().item_spacing.x = metrics.spacing;
            ui.set_width(content_width);
            ui.vertical_centered(|ui| {
                strip_controls(ui, content_width, metrics, show_channel_icons, |ui| {
                    ui.label(
                        egui::RichText::new(source_heading)
                            .size(metrics.small_font)
                            .strong()
                            .color(colors.secondary),
                    );
                    let icon = if channel.id == InputId::UsbBluetooth {
                        "▣"
                    } else if channel.id.is_stereo() {
                        "◫"
                    } else {
                        "●"
                    };
                    if show_channel_icons {
                        ui.label(
                            egui::RichText::new(icon)
                                .size(20.0 * metrics.ui_scale)
                                .color(if selected { colors.accent } else { colors.text }),
                        );
                    }
                    let name = channel
                        .name
                        .effective()
                        .map(String::as_str)
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| display_name(channel.id, language));
                    if name_button(
                        ui,
                        selected,
                        name,
                        Vec2::new(content_width, metrics.control_height),
                    )
                    .on_hover_text(name)
                    .clicked()
                    {
                        action = Some(StripAction::Select);
                    }
                    // The 48 V / STEREO slot keeps its height when empty so every
                    // PAN below it lines up across channels.
                    let phantom = channel.capabilities.phantom
                        && *channel.phantom_48v.effective().unwrap_or(&false);
                    let status = if phantom {
                        "48 V"
                    } else if channel.id.is_stereo() {
                        language.tr("STEREO", "立体声")
                    } else {
                        ""
                    };
                    ui.add_sized(
                        [
                            content_width,
                            (STRIP_STATUS_HEIGHT * metrics.ui_scale).round_ui(),
                        ],
                        egui::Label::new(
                            egui::RichText::new(status).size(metrics.small_font).color(
                                if phantom {
                                    colors.danger
                                } else {
                                    colors.accent
                                },
                            ),
                        ),
                    );
                    ui.add_space(4.0);
                    let pan_known = channel.pan.effective().copied();
                    let mut pan = pan_known.unwrap_or(0.0);
                    let pan_response = pan_control(
                        ui,
                        &mut pan,
                        (content_width - 14.0 * metrics.ui_scale).max(72.0),
                        metrics,
                    );
                    if pan_response.changed() {
                        action = Some(StripAction::Pan(pan));
                    }
                    ui.label(
                        egui::RichText::new(
                            pan_known
                                .map(|_| pan_text(pan, channel.id.is_stereo()))
                                .unwrap_or_else(|| UNKNOWN_VALUE.to_owned()),
                        )
                        .size(metrics.small_font)
                        .color(colors.secondary),
                    );
                    ui.add_space(4.0);
                });
                let route_state = &channel.route_levels[destination.index()];
                let route_known = route_state.effective().copied();
                let mut route = route_known.unwrap_or(0.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(content_width, fader_height),
                    Layout::left_to_right(Align::Min),
                    |ui| {
                        let fader_width = (content_width * 0.65)
                            .clamp(68.0, 82.0)
                            .min(content_width - metrics.spacing - STRIP_METER_MIN_WIDTH)
                            .max(fader_min_width(ui))
                            .round_ui();
                        let meter_width = (content_width - fader_width - metrics.spacing)
                            .max(STRIP_METER_MIN_WIDTH);
                        let changed = fader_sized(
                            ui,
                            &mut route,
                            fader_width,
                            fader_height,
                            0.75,
                            route_state.confirmed,
                        )
                        .on_hover_text(language.tr(
                            "Drag to adjust · Shift: fine adjustment · Double-click: 0 dB",
                            "拖动调节 · Shift 精调 · 双击回到 0 dB",
                        ))
                        .changed();
                        meter_widget_sized(ui, meter_db, meter_width, fader_height);
                        if changed {
                            action = Some(StripAction::Route(route));
                        }
                    },
                );
                strip_block(
                    ui,
                    "strip-footer",
                    content_width,
                    strip_footer_height(metrics),
                    |ui| {
                        ui.add_sized(
                            [content_width, (metrics.body_font * 1.5).round_ui()],
                            egui::Label::new(
                                egui::RichText::new(
                                    route_known
                                        .map(|value| format!("{} dB", fader_level_text(value)))
                                        .unwrap_or_else(|| UNKNOWN_VALUE.to_owned()),
                                )
                                .strong()
                                .color(if route_known.is_some() {
                                    colors.text
                                } else {
                                    colors.secondary
                                }),
                            ),
                        );
                        ui.add_space(3.0);
                        // Even halves keep both buttons inside the strip at its
                        // minimum width; channel_min_width guarantees the labels fit.
                        strip_row(ui, content_width, metrics.control_height, |ui| {
                            ui.spacing_mut().item_spacing.x = metrics.spacing;
                            ui.spacing_mut().button_padding.x =
                                (STRIP_BUTTON_PADDING * metrics.ui_scale).round_ui();
                            let halves = if show_mute_buttons { 2.0 } else { 1.0 };
                            let button_width = ((content_width - metrics.spacing * (halves - 1.0))
                                / halves)
                                .floor();
                            let size = Vec2::new(button_width, metrics.control_height);
                            if show_mute_buttons {
                                let muted = *channel.muted.effective().unwrap_or(&false);
                                if state_button_sized(
                                    ui,
                                    muted,
                                    language.tr("MUTE", "静音"),
                                    colors.danger_fill,
                                    size,
                                )
                                .clicked()
                                {
                                    action = Some(StripAction::Mute(!muted));
                                }
                            }
                            let soloed = *channel.soloed.effective().unwrap_or(&false);
                            if state_button_sized(
                                ui,
                                soloed,
                                language.tr("SOLO", "独奏"),
                                colors.attention,
                                size,
                            )
                            .clicked()
                            {
                                action = Some(StripAction::Solo(!soloed));
                            }
                        });
                        ui.add_space(3.0);
                        strip_row(
                            ui,
                            content_width,
                            (metrics.button_font * 1.5).round_ui(),
                            |ui| {
                                badge(ui, "EQ", eq_modified);
                                badge(
                                    ui,
                                    "COMP",
                                    channel
                                        .compressor
                                        .amount
                                        .effective()
                                        .copied()
                                        .unwrap_or(0.0)
                                        > 0.01,
                                );
                            },
                        );
                    },
                );
            });
        });
    action
}
