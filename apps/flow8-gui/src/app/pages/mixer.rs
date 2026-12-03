use crate::app::{Flow8App, input_eq_modified};
use crate::i18n::{UNKNOWN_VALUE, channel_number, destination_name};
use crate::metrics::{
    LayoutMetrics, MASTER_WIDTH, MIXER_DIVIDER_WIDTH, MIXER_SCROLL_BAR_WIDTH,
    STRIP_METER_MIN_WIDTH, STRIP_ROW_INSET,
};
use crate::theme::{SCROLL_HANDLE_DRAG, SCROLL_HANDLE_HOVER, SCROLL_HANDLE_REST, palette};
use crate::widgets::{
    StripAction, action_button, channel_min_width, channel_strip, fader_level_text,
    fader_min_width, fader_sized, meter_widget_sized, mixer_divider, state_button,
    state_button_sized, strip_controls,
};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, Stroke, Vec2};
use flow8_core::{ChannelStateTarget, SemanticCommand};
use flow8_model::{InputId, MixDestination};

/// Width of the horizontal overflow hint, in points at 100%.
const OVERFLOW_FADE_WIDTH: f32 = 24.0;

impl Flow8App {
    pub(in crate::app) fn mixer(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().inner_margin(12).show(ui, |ui| {
            // Solid bars stay visible when needed. egui paints the handle with
            // the widget fg color, which is near-white text: swap it for a
            // quiet mid-gray that only brightens on hover or drag. Buttons in
            // this scope set their own text colors, so nothing else changes.
            let mut scroll = egui::style::ScrollStyle::solid();
            scroll.foreground_color = true;
            scroll.bar_width = MIXER_SCROLL_BAR_WIDTH;
            ui.style_mut().spacing.scroll = scroll;
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.fg_stroke.color = SCROLL_HANDLE_REST;
            widgets.hovered.fg_stroke.color = SCROLL_HANDLE_HOVER;
            widgets.active.fg_stroke.color = SCROLL_HANDLE_DRAG;
            self.mixer_contents(ui);
        });
    }

    fn mixer_contents(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        let metrics = self.metrics;
        let device_ready = self.device_controls_ready();
        ui.add_space(metrics.spacing);
        // At the 1040-point minimum window width the label, the five bus tabs
        // and the Details button fit on one row. The row is exactly one control
        // tall so the strips below know how much height is left for faders.
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), metrics.control_height),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(self.language.tr("INPUTS →", "输入 →"))
                        .strong()
                        .color(colors.yellow),
                );
                self.bus_buttons(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if state_button(
                        ui,
                        self.inspector_open,
                        self.language.tr("Details", "详情"),
                        colors.blue,
                    )
                    .clicked()
                    {
                        self.inspector_open = !self.inspector_open;
                    }
                });
            },
        );
        ui.add_space(metrics.spacing);

        let visible_channels = InputId::ALL
            .iter()
            .filter(|id| self.preferences.channel_visible[id.index()])
            .count();
        let available = Vec2::new(ui.available_width(), ui.available_height().max(80.0));
        let layout = LayoutMetrics::calculate(
            available,
            metrics,
            visible_channels,
            self.inspector_open,
            self.preferences.show_channel_icons,
            channel_min_width(ui, metrics, self.language),
        );
        let master_width = (MASTER_WIDTH * metrics.ui_scale).round_ui();
        let divider_width = (MIXER_DIVIDER_WIDTH * metrics.ui_scale).round_ui();
        let inspector_width = if self.inspector_open {
            layout.inspector_width
        } else {
            0.0
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let strip_height = ui
                .allocate_ui_with_layout(
                    Vec2::new(layout.channel_area, available.y),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = metrics.spacing;
                        self.render_channel_strips(ui, layout)
                    },
                )
                .inner;
            mixer_divider(ui, divider_width, available.y);
            ui.allocate_ui_with_layout(
                Vec2::new(master_width, available.y),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.x = metrics.spacing;
                    egui::ScrollArea::vertical()
                        .id_salt("master-scroll")
                        .max_width(master_width)
                        .max_height(available.y)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::new().inner_margin(4).show(ui, |ui| {
                                ui.add_enabled_ui(device_ready, |ui| {
                                    self.destination_master(ui, layout.fader_height, strip_height);
                                });
                            });
                        });
                },
            );
            if self.inspector_open {
                mixer_divider(ui, divider_width, available.y);
                ui.allocate_ui_with_layout(
                    Vec2::new(inspector_width, available.y),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = metrics.spacing;
                        ui.horizontal(|ui| {
                            let tab_size = Vec2::new(
                                ((ui.available_width() - metrics.spacing) / 2.0).floor(),
                                metrics.control_height,
                            );
                            for (input, label) in [
                                (true, self.language.tr("Input", "输入详情")),
                                (false, self.language.tr("Output / FX", "输出 / FX")),
                            ] {
                                if state_button_sized(
                                    ui,
                                    self.inspector_input == input,
                                    label,
                                    colors.blue,
                                    tab_size,
                                )
                                .clicked()
                                {
                                    self.inspector_input = input;
                                }
                            }
                        });
                        ui.separator();
                        let scroll_height = ui.available_height().max(40.0);
                        egui::ScrollArea::vertical()
                            .id_salt(("inspector-scroll", self.inspector_input))
                            .max_width(inspector_width)
                            .max_height(scroll_height)
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                            )
                            .show(ui, |ui| {
                                // Browsing and scrolling are local UI operations;
                                // only the device controls require a ready session.
                                ui.add_enabled_ui(device_ready, |ui| {
                                    egui::Frame::new().inner_margin(4).show(ui, |ui| {
                                        if self.inspector_input {
                                            if let Some(id) = self.store.state.selected_input {
                                                ui.push_id(id.index(), |ui| {
                                                    self.input_inspector(ui, id)
                                                });
                                            } else {
                                                ui.label(self.language.tr(
                                                    "Select an input channel to edit.",
                                                    "选择输入通道以查看详情。",
                                                ));
                                            }
                                        } else {
                                            ui.push_id(
                                                (
                                                    "output",
                                                    self.store.state.selected_destination.index(),
                                                ),
                                                |ui| self.output_inspector(ui),
                                            );
                                        }
                                    });
                                });
                            });
                    },
                );
            }
        });
    }

    fn render_channel_strips(&mut self, ui: &mut egui::Ui, layout: LayoutMetrics) -> f32 {
        let metrics = self.metrics;
        let device_ready = self.device_controls_ready();
        let mut strip_height: f32 = 0.0;
        let viewport = ui.available_rect_before_wrap();
        if layout.mixer_scrolls && !layout.strips_overflow && ui.rect_contains_pointer(viewport) {
            // egui remaps the wheel only for single-axis areas; the strips keep
            // vertical scrolling as a fallback for very short windows.
            ui.input_mut(|input| {
                input.smooth_scroll_delta.x += input.smooth_scroll_delta.y;
                input.smooth_scroll_delta.y = 0.0;
            });
        }
        // Vertical scrolling only exists for very short windows; otherwise the
        // area is horizontal-only so the wheel remap below reads naturally.
        let area = if layout.strips_overflow {
            egui::ScrollArea::both()
        } else {
            egui::ScrollArea::horizontal()
        };
        let scroll = area
            .id_salt("mixer-strips")
            .max_width(layout.channel_area)
            .max_height(ui.available_height())
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin((STRIP_ROW_INSET * metrics.ui_scale).round_ui() as i8)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = layout.strip_gap;
                            ui.add_space(layout.strip_leading);
                            let settings = &self.store.state.routing.settings;
                            let usb12_on_input56 = settings
                                .input56_from_usb12
                                .effective()
                                .copied()
                                .unwrap_or(false);
                            let usb34_on_input78 = settings
                                .input78_from_usb34
                                .effective()
                                .copied()
                                .unwrap_or(false);
                            for id in InputId::ALL {
                                if !self.preferences.channel_visible[id.index()] {
                                    continue;
                                }
                                let channel = self.store.state.channels[id.index()].clone();
                                let meter_db = self.input_meter_display[id.index()].display_db;
                                let eq_modified = input_eq_modified(
                                    &channel,
                                    self.eq_initial[id.index()].as_ref(),
                                );
                                let selected = self.store.state.selected_input == Some(id);
                                let source_heading = match id {
                                    InputId::Input56 if usb12_on_input56 => "USB 1/2",
                                    InputId::Input78 if usb34_on_input78 => "USB 3/4",
                                    _ => channel_number(id),
                                };
                                let strip = ui.push_id(
                                    (id.index(), self.store.state.selected_destination.index()),
                                    |ui| {
                                        ui.add_enabled_ui(device_ready, |ui| {
                                            channel_strip(
                                                ui,
                                                &channel,
                                                meter_db,
                                                eq_modified,
                                                self.store.state.selected_destination,
                                                selected,
                                                source_heading,
                                                self.language,
                                                self.preferences.show_channel_icons,
                                                self.preferences.show_mute_buttons,
                                                metrics,
                                                layout.channel_width,
                                                layout.fader_height,
                                            )
                                        })
                                        .inner
                                    },
                                );
                                strip_height = strip_height.max(strip.response.rect.height());
                                if let Some(action) = strip.inner {
                                    self.apply_strip_action(id, action);
                                }
                            }
                        });
                    });
            });
        if layout.mixer_scrolls {
            let colors = palette(ui);
            let fade = (OVERFLOW_FADE_WIDTH * metrics.ui_scale).round_ui();
            let inner = scroll.inner_rect;
            let max_offset_x = (scroll.content_size.x - inner.width()).max(0.0);
            let edge = colors.bg.gamma_multiply(0.7);
            if scroll.state.offset.x > 0.5 {
                paint_fade(
                    ui.painter(),
                    Rect::from_min_max(
                        inner.left_top(),
                        Pos2::new(inner.left() + fade, inner.bottom()),
                    ),
                    edge,
                    true,
                );
            }
            if scroll.state.offset.x < max_offset_x - 0.5 {
                paint_fade(
                    ui.painter(),
                    Rect::from_min_max(
                        Pos2::new(inner.right() - fade, inner.top()),
                        inner.right_bottom(),
                    ),
                    edge,
                    false,
                );
            }
        }
        strip_height
    }

    fn apply_strip_action(&mut self, id: InputId, action: StripAction) {
        let selection_changed = self.store.state.selected_input != Some(id);
        self.store.state.selected_input = Some(id);
        match action {
            StripAction::Select => {
                self.inspector_input = true;
                self.inspector_open = true;
                if selection_changed && self.device_controls_ready() {
                    self.dispatch(SemanticCommand::RequestChannelState {
                        target: ChannelStateTarget::Input(id),
                    });
                }
            }
            StripAction::Route(value) => self.dispatch(SemanticCommand::SetRouteLevel {
                source: id,
                destination: self.store.state.selected_destination,
                normalized: value,
            }),
            StripAction::Pan(value) => self.dispatch(SemanticCommand::SetPan { input: id, value }),
            StripAction::Mute(value) => self.dispatch(SemanticCommand::SetMute {
                input: id,
                enabled: value,
            }),
            StripAction::Solo(value) => self.dispatch(SemanticCommand::SetSolo {
                input: id,
                enabled: value,
            }),
        }
    }

    fn destination_master(&mut self, ui: &mut egui::Ui, fader_height: f32, strip_height: f32) {
        let colors = palette(ui);
        let destination = self.store.state.selected_destination;
        egui::Frame::new()
            .fill(colors.master_surface)
            .stroke(Stroke::new(1.0, colors.blue.gamma_multiply(0.7)))
            .corner_radius(8)
            .inner_margin(8)
            .show(ui, |ui| {
                // Match the input strip's actual outer height, including its footer.
                // Both frames have 8-point margins and a 1-point stroke on each edge.
                ui.set_min_height((strip_height - 18.0).max(0.0));
                strip_controls(
                    ui,
                    ui.available_width(),
                    self.metrics,
                    self.preferences.show_channel_icons,
                    |ui| {
                        // Keep the title one row tall; a narrow master column
                        // must not squeeze it out of the fixed header.
                        let width = ui.available_width();
                        let title = format!(
                            "{} {}",
                            destination_name(destination),
                            self.language.tr("MASTER", "主控")
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, (self.metrics.body_font * 1.5).round_ui()),
                            Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                ui.label(
                                    egui::RichText::new(title)
                                        .size(self.metrics.body_font)
                                        .strong()
                                        .color(colors.blue),
                                );
                            },
                        );
                        if action_button(ui, self.language.tr("Output / FX", "输出 / FX")).clicked()
                        {
                            self.inspector_open = true;
                            self.inspector_input = false;
                        }
                    },
                );
                // An unreported level parks at the bottom like the channel
                // sends, never as a lit 0 dB bar.
                let (mut master, meter, confirmed_master, master_known) =
                    if let Some(bus) = self.store.state.bus_for_destination(destination) {
                        (
                            *bus.master_level.effective().unwrap_or(&0.0),
                            self.output_meter_display[destination.index()].display_db,
                            bus.master_level.confirmed,
                            bus.master_level.effective().is_some(),
                        )
                    } else {
                        let fx = &self.store.state.effects
                            [usize::from(destination == MixDestination::Fx2)];
                        (
                            *fx.master_level.effective().unwrap_or(&0.0),
                            self.output_meter_display[destination.index()].display_db,
                            fx.master_level.confirmed,
                            fx.master_level.effective().is_some(),
                        )
                    };
                ui.push_id(destination.index(), |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), fader_height),
                        Layout::left_to_right(Align::Min),
                        |ui| {
                            let fader_width =
                                (72.0 * self.metrics.ui_scale).max(fader_min_width(ui));
                            if fader_sized(
                                ui,
                                &mut master,
                                fader_width,
                                fader_height,
                                0.75,
                                confirmed_master,
                            )
                            .on_hover_text(self.language.tr(
                                "Drag to adjust · Shift: fine adjustment · Double-click: 0 dB",
                                "拖动调节 · Shift 精调 · 双击回到 0 dB",
                            ))
                            .changed()
                            {
                                self.dispatch(SemanticCommand::SetDestinationMaster {
                                    destination,
                                    normalized: master,
                                });
                            }
                            // Take what the fader leaves, so a narrow master
                            // column at small scales never overflows.
                            let meter_width = (ui.available_width() - ui.spacing().item_spacing.x)
                                .clamp(STRIP_METER_MIN_WIDTH, 42.0 * self.metrics.ui_scale);
                            meter_widget_sized(ui, meter, meter_width, fader_height);
                        },
                    )
                });
                // Centered like the channel footers; the frame's layout is
                // left-aligned.
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if master_known {
                            format!("{} dB", fader_level_text(master))
                        } else {
                            UNKNOWN_VALUE.to_owned()
                        })
                        .strong()
                        .color(if master_known {
                            colors.text
                        } else {
                            colors.secondary
                        }),
                    );
                });
            });
    }
}

/// A horizontal gradient from the background color to transparent, hinting
/// that the strips continue past the viewport edge.
fn paint_fade(painter: &egui::Painter, rect: Rect, color: Color32, from_left: bool) {
    let (left_color, right_color) = if from_left {
        (color, Color32::TRANSPARENT)
    } else {
        (Color32::TRANSPARENT, color)
    };
    let vertex = |pos, color| egui::epaint::Vertex {
        pos,
        uv: egui::epaint::WHITE_UV,
        color,
    };
    let (l, r) = (rect.left(), rect.right());
    let (t, b) = (rect.top(), rect.bottom());
    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(vertex(Pos2::new(l, t), left_color));
    mesh.vertices.push(vertex(Pos2::new(l, b), left_color));
    mesh.vertices.push(vertex(Pos2::new(r, t), right_color));
    mesh.vertices.push(vertex(Pos2::new(r, b), right_color));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(mesh);
}
