use crate::app::Flow8App;
use crate::i18n::{UNKNOWN_VALUE, channel_number, destination_name, display_name};
use crate::metrics::{
    STAGE_CARD_BODY, STAGE_CARD_WIDTH, STAGE_GRID_STEP, STAGE_KNOB_CENTER_Y, STAGE_KNOB_RADIUS,
    STAGE_SUBTITLE_STEP, STAGE_TITLE_Y, STATE_BUTTON_MIN_WIDTH, TAB_BUTTON_MIN_WIDTH,
    stage_default_position,
};
use crate::theme::palette;
use crate::widgets::{
    accessible_slider_input, accessible_slider_node, fader_level_text, state_button_at,
    state_button_sized,
};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, FontId, Layout, Rect, Sense, Stroke, StrokeKind, Vec2};
use flow8_core::{ChannelStateTarget, SemanticCommand};
use flow8_model::{InputId, MixDestination};

impl Flow8App {
    pub(in crate::app) fn stage_page(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        // Layout mode and the mix bus are view state; keep them usable while
        // disconnected like the MIXER header. Only the canvas is disabled.
        self.stage_toolbar(ui);
        ui.add_space(8.0);
        let ready = self.device_controls_ready();
        ui.add_enabled_ui(ready, |ui| self.stage_canvas(ui));
    }

    fn stage_canvas(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        let scale = self.metrics.ui_scale;
        let (canvas, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), ui.available_height().max(460.0)),
            Sense::hover(),
        );
        ui.painter().rect_filled(canvas, 8.0, colors.stage_surface);
        if self.stage_layout_mode {
            // Dragging stays free; the edge and dots are only a reference for
            // eyeing cards up against each other.
            ui.painter().rect_stroke(
                canvas,
                8.0,
                Stroke::new(1.0, colors.border),
                StrokeKind::Inside,
            );
            paint_dot_grid(
                ui.painter(),
                canvas,
                (STAGE_GRID_STEP * scale).round_ui(),
                colors.stage_grid,
            );
        }
        for id in InputId::ALL {
            let index = id.index();
            // Reserve the actual themed button height, rather than letting a
            // standard-height button overflow the bottom slot.
            let button_height = self.metrics.control_height;
            let size = Vec2::new(
                (STAGE_CARD_WIDTH * scale).round_ui(),
                (STAGE_CARD_BODY * scale).round_ui() + button_height,
            );
            let margin = (8.0 * scale).round_ui();
            let max_x = (canvas.width() - size.x - margin).max(0.0);
            let max_y = (canvas.height() - size.y - margin).max(0.0);
            // Until the first card is moved, the block spreads with the canvas
            // and sits centered; Layout mode clamps it when the window is small.
            let position = if self.stage_positions_custom {
                self.stage_positions[index]
            } else {
                stage_default_position(index, canvas.size(), size, margin, scale)
            };
            self.stage_positions[index] = Vec2::new(
                position.x.clamp(margin, max_x),
                position.y.clamp(margin, max_y),
            );
            let rect = Rect::from_min_size(canvas.min + self.stage_positions[index], size);
            let response = ui.interact(
                rect,
                ui.id().with(("stage-node", index)),
                Sense::click_and_drag(),
            );
            if response.clicked() || response.drag_started() {
                response.request_focus();
            }
            let keyboard_select = response.has_focus()
                && ui.input(|input| {
                    input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
                });
            if self.stage_layout_mode {
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        self.store.state.selected_input == Some(id),
                        format!(
                            "{} · {}",
                            display_name(id, self.language),
                            self.language.tr("Stage position", "舞台位置")
                        ),
                    )
                });
                if response.dragged() {
                    self.stage_positions_custom = true;
                    self.stage_positions[index] += ui.input(|input| input.pointer.delta());
                }
                if response.has_focus() && ui.is_enabled() {
                    let delta = ui.input(|input| {
                        let step = if input.modifiers.shift { 1.0 } else { 10.0 };
                        Vec2::new(
                            if input.key_pressed(egui::Key::ArrowRight) {
                                step
                            } else if input.key_pressed(egui::Key::ArrowLeft) {
                                -step
                            } else {
                                0.0
                            },
                            if input.key_pressed(egui::Key::ArrowDown) {
                                step
                            } else if input.key_pressed(egui::Key::ArrowUp) {
                                -step
                            } else {
                                0.0
                            },
                        )
                    });
                    self.stage_positions[index] += delta;
                    if delta != Vec2::ZERO {
                        self.stage_positions_custom = true;
                        ui.ctx().request_repaint();
                    }
                }
            } else {
                let destination = self.store.state.selected_destination;
                let current = self.store.state.channels[index].route_levels[destination.index()]
                    .effective()
                    .copied()
                    .unwrap_or(0.0);
                let editable = self.device_controls_ready() && ui.is_enabled();
                response.widget_info(|| {
                    egui::WidgetInfo::slider(
                        editable,
                        f64::from(current),
                        format!(
                            "{} → {}",
                            display_name(id, self.language),
                            destination_name(destination)
                        ),
                    )
                });
                if editable {
                    let mut next = current;
                    if response.dragged() {
                        next -= ui.input(|input| input.pointer.delta().y) / 180.0;
                    }
                    if response.has_focus() {
                        next = ui.input(|input| {
                            let step = if input.modifiers.shift { 0.001 } else { 0.01 };
                            if input.key_pressed(egui::Key::ArrowUp) {
                                next + step
                            } else if input.key_pressed(egui::Key::ArrowDown) {
                                next - step
                            } else if input.key_pressed(egui::Key::Home) {
                                0.0
                            } else if input.key_pressed(egui::Key::End) {
                                1.0
                            } else {
                                next
                            }
                        });
                    }
                    accessible_slider_input(ui, &response, &mut next, 0.0, 1.0, 0.01);
                    accessible_slider_node(ui, &response, current, 0.0, 1.0, 0.01);
                    next = next.clamp(0.0, 1.0);
                    if (next - current).abs() > f32::EPSILON {
                        self.dispatch(SemanticCommand::SetRouteLevel {
                            source: id,
                            destination,
                            normalized: next,
                        });
                    }
                }
            }
            if response.clicked() || keyboard_select {
                let selection_changed = self.store.state.selected_input != Some(id);
                self.store.state.selected_input = Some(id);
                if selection_changed && self.device_controls_ready() {
                    self.dispatch(SemanticCommand::RequestChannelState {
                        target: ChannelStateTarget::Input(id),
                    });
                }
            }
            let channel = self.store.state.channels[index].clone();
            let name = channel
                .name
                .effective()
                .map(String::as_str)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| display_name(id, self.language));
            let route = channel.route_levels[self.store.state.selected_destination.index()]
                .effective()
                .copied();
            let meter = self.input_meter_display[index].display_db;
            let selected = self.store.state.selected_input == Some(id);
            ui.painter().rect_filled(
                rect,
                8.0,
                if selected {
                    colors.stage_selected_surface
                } else {
                    colors.surface_alt
                },
            );
            ui.painter().rect_stroke(
                rect,
                8.0,
                Stroke::new(
                    if selected || response.has_focus() {
                        2.0
                    } else {
                        1.0
                    },
                    if response.has_focus() {
                        colors.blue
                    } else if selected {
                        colors.yellow
                    } else {
                        colors.border
                    },
                ),
                StrokeKind::Inside,
            );
            let inset = (12.0 * scale).round_ui();
            let title_y = (STAGE_TITLE_Y * scale).round_ui();
            // The synced channel name leads; the channel number underneath
            // keeps the card identifiable when names are reused. A name that
            // already is the number (USB / BT) is not repeated.
            ui.painter().text(
                rect.center_top() + Vec2::new(0.0, title_y),
                egui::Align2::CENTER_CENTER,
                name,
                FontId::proportional(self.metrics.body_font),
                colors.text,
            );
            let number = channel_number(id);
            if number != name {
                ui.painter().text(
                    rect.center_top()
                        + Vec2::new(0.0, title_y + (STAGE_SUBTITLE_STEP * scale).round_ui()),
                    egui::Align2::CENTER_CENTER,
                    number,
                    FontId::proportional(self.metrics.small_font),
                    colors.secondary,
                );
            }
            // Below the title and channel line, with a little air.
            let center =
                rect.center_top() + Vec2::new(0.0, (STAGE_KNOB_CENTER_Y * scale).round_ui());
            let knob_radius = STAGE_KNOB_RADIUS * scale;
            ui.painter().circle_stroke(
                center,
                knob_radius,
                Stroke::new(8.0 * scale, colors.stage_ring),
            );
            let filled = (route.unwrap_or(0.0) * 24.0).round() as usize;
            for segment in 0..filled {
                let angle = std::f32::consts::PI * (0.75 + segment as f32 / 18.0);
                let a = center + Vec2::angled(angle) * (knob_radius - 4.0 * scale);
                let b = center + Vec2::angled(angle) * (knob_radius + 4.0 * scale);
                ui.painter()
                    .line_segment([a, b], Stroke::new(3.0 * scale, colors.yellow));
            }
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                route
                    .map(fader_level_text)
                    .unwrap_or_else(|| UNKNOWN_VALUE.to_owned()),
                FontId::proportional(self.metrics.title_font()),
                colors.text,
            );
            let meter_width =
                ((meter + 60.0) / 70.0).clamp(0.0, 1.0) * (rect.width() - 2.0 * inset);
            let meter_rect = Rect::from_min_size(
                rect.left_bottom() + Vec2::new(inset, -button_height - title_y),
                Vec2::new(meter_width, (5.0 * scale).round_ui().max(3.0)),
            );
            ui.painter().rect_filled(
                meter_rect,
                2.0,
                if meter >= 0.0 {
                    colors.red
                } else {
                    colors.green
                },
            );
            let button_gap = (8.0 * scale).round_ui();
            let button_width = (rect.width() - 2.0 * inset - button_gap) / 2.0;
            let button_offset = Vec2::new(0.0, -button_height - button_gap);
            let mute_rect = Rect::from_min_size(
                rect.left_bottom() + button_offset + Vec2::new(inset, 0.0),
                Vec2::new(button_width, button_height),
            );
            let solo_rect = Rect::from_min_size(
                rect.right_bottom() + button_offset + Vec2::new(-inset - button_width, 0.0),
                Vec2::new(button_width, button_height),
            );
            let muted = channel.muted.effective().copied().unwrap_or(false);
            if state_button_at(
                ui,
                muted,
                self.language.tr("MUTE", "静音"),
                colors.red,
                mute_rect,
            )
            .clicked()
            {
                self.dispatch(SemanticCommand::SetMute {
                    input: id,
                    enabled: !muted,
                });
            }
            let soloed = channel.soloed.effective().copied().unwrap_or(false);
            if state_button_at(
                ui,
                soloed,
                self.language.tr("SOLO", "独奏"),
                colors.yellow,
                solo_rect,
            )
            .clicked()
            {
                self.dispatch(SemanticCommand::SetSolo {
                    input: id,
                    enabled: !soloed,
                });
            }
        }
    }

    fn stage_toolbar(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        let control_label = self.language.tr("Control", "控制");
        let layout_label = self.language.tr("Layout", "布局");
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(
                    text.to_owned(),
                    FontId::proportional(self.metrics.body_font),
                    colors.text,
                )
                .size()
                .x
        };
        let button_padding = 2.0 * ui.spacing().button_padding.x + 4.0;
        let mode_width = (measure(control_label).max(measure(layout_label)) + button_padding)
            .max(STATE_BUTTON_MIN_WIDTH)
            .ceil();
        let bus_width = (measure("MON1").max(measure("MAIN")) + button_padding)
            .max(TAB_BUTTON_MIN_WIDTH)
            .ceil();
        let gap = self.metrics.spacing;
        let height = self.metrics.control_height;
        let bus_group_width = MixDestination::ALL.len() as f32 * bus_width
            + (MixDestination::ALL.len() - 1) as f32 * gap;
        let heading = self.language.tr("Stage View", "舞台视图");
        let heading_width = ui
            .painter()
            .layout_no_wrap(
                heading.to_owned(),
                FontId::proportional(self.metrics.heading_font),
                colors.text,
            )
            .size()
            .x
            .ceil();
        // Every part of the toolbar sits in a slot exactly `height` tall:
        // heading, mode switch, rule, bus tabs and the tempo readout share
        // one top and bottom edge. The wrapping container is only the
        // fallback for a window too narrow to hold them in one row. The
        // margin insets the toolbar from the canvas edge like the mixer
        // header.
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(34, 0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0 * gap;
                    ui.allocate_ui_with_layout(
                        Vec2::new(heading_width, height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.heading(egui::RichText::new(heading).color(colors.text));
                        },
                    );
                    // Tighter around the rule than between the other groups.
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(
                        Vec2::new(2.0 * mode_width + gap, height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (layout_mode, label, accent) in [
                                (false, control_label, colors.yellow),
                                (true, layout_label, colors.blue),
                            ] {
                                if state_button_sized(
                                    ui,
                                    self.stage_layout_mode == layout_mode,
                                    label,
                                    accent,
                                    Vec2::new(mode_width, height),
                                )
                                .clicked()
                                {
                                    self.stage_layout_mode = layout_mode;
                                }
                            }
                        },
                    );
                    // A stock separator would take the whole page height in a
                    // wrapping row; draw the rule into a row-height slot, on
                    // the row's midline.
                    let (rule, _) = ui.allocate_exact_size(Vec2::new(1.0, height), Sense::hover());
                    let rule_half = (height * 0.3).round_ui();
                    ui.painter().line_segment(
                        [
                            egui::pos2(rule.center().x, rule.center().y - rule_half),
                            egui::pos2(rule.center().x, rule.center().y + rule_half),
                        ],
                        Stroke::new(1.0, colors.border),
                    );
                    ui.spacing_mut().item_spacing.x = 2.0 * gap;
                    ui.allocate_ui_with_layout(
                        Vec2::new(bus_group_width, height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            self.bus_buttons(ui);
                        },
                    );
                    let tempo = self
                        .store
                        .state
                        .global_tempo_bpm
                        .effective()
                        .map(|tempo| format!("{tempo:.0} BPM"))
                        .unwrap_or_else(|| "— BPM".to_owned());
                    // Right-aligned like a status readout, captioned so the
                    // number is not mistaken for a mix bus value. The child
                    // takes what is left of the row, so it is `height` tall
                    // like the slots before it.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.label(egui::RichText::new(tempo).color(colors.text));
                        ui.label(
                            egui::RichText::new(self.language.tr("Tempo", "速度"))
                                .color(colors.secondary),
                        );
                    });
                });
            });
    }
}

/// Reference dots every `step` points over the Layout-mode canvas, kept clear
/// of the rounded corners.
fn paint_dot_grid(painter: &egui::Painter, canvas: Rect, step: f32, color: egui::Color32) {
    let step = step.max(8.0);
    let mut x = canvas.left() + step;
    while x < canvas.right() - step * 0.5 {
        let mut y = canvas.top() + step;
        while y < canvas.bottom() - step * 0.5 {
            painter.rect_filled(
                Rect::from_min_size(egui::pos2(x.round_ui(), y.round_ui()), Vec2::splat(2.0)),
                1.0,
                color,
            );
            y += step;
        }
        x += step;
    }
}
