use crate::app::Flow8App;
use crate::app::confirmation::ConfirmationAction;
use crate::i18n::{destination_name, display_name, join_known, waiting_for_device_text};
use crate::metrics::{GRID_VALUE_WIDTH, PARAMETER_SLIDER_MIN_WIDTH};
use crate::theme::{add_enabled_ui_once, card, palette, section_heading};
use crate::widgets::mute_button;
use crate::widgets::{
    committed_text, eq_gain_graph, eq_gain_row, fader_level_text, parameter_response,
    parameter_slider_cell, parameter_value_cell, parameter_value_row, parse_route_level,
    state_button, value_cell, value_placeholder,
};
use eframe::egui::{self, RichText, Vec2};
use flow8_core::{ChannelStateTarget, SemanticCommand};
use flow8_model::CHANNEL_LABEL_MAX_BYTES;
use flow8_model::{InputChannelState, InputId, ParameterSpec, specs};

impl Flow8App {
    pub(in crate::app) fn input_inspector(&mut self, ui: &mut egui::Ui, id: InputId) {
        let channel = self.store.state.channels[id.index()].clone();
        card(ui, |ui| {
            self.input_header_controls(ui, id, &channel);
            self.input_filter_controls(ui, id, &channel);
            self.input_parameter_grid(ui, id, &channel);
            self.input_eq_controls(ui, id, &channel);
        });
    }

    fn input_header_controls(
        &mut self,
        ui: &mut egui::Ui,
        id: InputId,
        channel: &InputChannelState,
    ) {
        let colors = palette(ui);
        self.inspector_header(ui, ChannelStateTarget::Input(id), |app, ui| {
            app.input_mute_solo(ui, id, channel);
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.language.tr("Label", "名称")).color(colors.text));
            let edited = add_enabled_ui_once(ui, channel.icon.effective().is_some(), |ui| {
                committed_text(
                    ui,
                    ("channel-name", self.session_generation, id),
                    channel.name.effective().map(String::as_str),
                    CHANNEL_LABEL_MAX_BYTES,
                    self.language,
                )
            })
            .inner;
            if let Some(icon) = channel.icon.effective().copied()
                && let Some(label) = edited
            {
                self.dispatch(SemanticCommand::SetLabel {
                    input: id,
                    icon,
                    name: label,
                });
            }
        });
    }

    fn input_mute_solo(&mut self, ui: &mut egui::Ui, id: InputId, channel: &InputChannelState) {
        let colors = palette(ui);
        let muted = channel.muted.effective().copied().unwrap_or(false);
        if mute_button(ui, muted, self.language.tr("Mute", "静音")).clicked() {
            self.dispatch(SemanticCommand::SetMute {
                input: id,
                enabled: !muted,
            });
        }
        let soloed = channel.soloed.effective().copied().unwrap_or(false);
        if state_button(
            ui,
            soloed,
            self.language.tr("Solo", "独奏"),
            colors.attention,
        )
        .clicked()
        {
            self.dispatch(SemanticCommand::SetSolo {
                input: id,
                enabled: !soloed,
            });
        }
    }

    fn input_filter_controls(
        &mut self,
        ui: &mut egui::Ui,
        id: InputId,
        channel: &InputChannelState,
    ) {
        let colors = palette(ui);
        ui.horizontal_wrapped(|ui| {
            if channel.capabilities.phantom {
                let enabled = *channel.phantom_48v.effective().unwrap_or(&false);
                if state_button(ui, enabled, "48 V", colors.danger_fill).clicked() {
                    if enabled {
                        self.pending_confirmation = None;
                        self.dispatch(SemanticCommand::SetPhantom {
                            input: id,
                            enabled: false,
                        });
                    } else {
                        self.request_confirmation(ConfirmationAction::EnablePhantom(id));
                    }
                }
            }
            if channel.capabilities.phase {
                let phase = *channel.phase_inverted.effective().unwrap_or(&false);
                if state_button(ui, phase, self.language.tr("Phase", "极性"), colors.accent)
                    .clicked()
                {
                    self.dispatch(SemanticCommand::SetPhase {
                        input: id,
                        inverted: !phase,
                    });
                }
            }
            if channel.capabilities.high_pass {
                let setting = channel
                    .high_pass_enabled
                    .effective()
                    .copied()
                    .zip(channel.high_pass_hz.effective().copied());
                let clicked = add_enabled_ui_once(ui, setting.is_some(), |ui| {
                    state_button(
                        ui,
                        setting.is_some_and(|(enabled, _)| enabled),
                        self.language.tr("Low Cut", "低切"),
                        colors.attention,
                    )
                    .clicked()
                })
                .inner;
                if clicked && let Some((hpf, frequency)) = setting {
                    self.dispatch(SemanticCommand::SetHighPass {
                        input: id,
                        enabled: !hpf,
                        frequency_hz: frequency as u16,
                    });
                }
            }
        });
    }

    /// Gain, Pan, the send to the selected bus, the low cut frequency and the
    /// compressor share one grid so every slider and value lines up and the
    /// rows below never shift when the low cut is switched.
    fn input_parameter_grid(
        &mut self,
        ui: &mut egui::Ui,
        id: InputId,
        channel: &InputChannelState,
    ) {
        let colors = palette(ui);
        let scale = self.metrics.ui_scale;
        let destination = self.store.state.selected_destination;
        let route_label = format!(
            "{} → {}",
            display_name(id, self.language),
            destination_name(destination)
        );
        let pan_label = if id.is_stereo() {
            self.language.tr("Balance", "平衡")
        } else {
            self.language.tr("Pan", "声像")
        };
        let low_cut_label = self.language.tr("Low Cut Freq", "低切频率");
        let low_cut = channel.high_pass_enabled.effective().copied();
        let labels = [
            channel
                .capabilities
                .gain
                .then(|| self.language.tr("Gain", "增益")),
            Some(pan_label),
            Some(route_label.as_str()),
            channel.capabilities.high_pass.then_some(low_cut_label),
            channel
                .capabilities
                .compressor
                .then(|| self.language.tr("Compressor", "压缩器")),
        ];
        let font = egui::FontId::proportional(self.metrics.label_font());
        let label_width = labels
            .iter()
            .flatten()
            .map(|label| {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), font.clone(), colors.text)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
            .ceil();
        let value_width = GRID_VALUE_WIDTH * scale;
        // The slider column takes whatever the labels and values leave, but
        // never less than a draggable length.
        let slider_width =
            (ui.available_width() - label_width - value_width - 2.0 * self.metrics.spacing)
                .max(PARAMETER_SLIDER_MIN_WIDTH * scale);
        // Values are the point of this panel: render them in the bright text
        // color instead of egui's dim default for noninteractive widgets.
        ui.scope(|ui| {
            ui.visuals_mut().override_text_color = Some(colors.text);
            egui::Grid::new(("input-parameters", self.session_generation, id))
                .num_columns(3)
                .spacing(Vec2::new(self.metrics.spacing, self.metrics.spacing))
                .show(ui, |ui| {
                    ui.spacing_mut().slider_width = slider_width;
                    if channel.capabilities.gain
                        && let Some(gain) = self.grid_parameter_row(
                            ui,
                            self.language.tr("Gain", "增益"),
                            channel.gain_db.effective().copied(),
                            specs::INPUT_GAIN_DISPLAY,
                            true,
                        )
                    {
                        self.dispatch(SemanticCommand::SetGain {
                            input: id,
                            db: gain,
                        });
                    }
                    if let Some(pan) = self.grid_parameter_row(
                        ui,
                        pan_label,
                        channel.pan.effective().copied(),
                        specs::PAN,
                        true,
                    ) {
                        self.dispatch(SemanticCommand::SetPan {
                            input: id,
                            value: pan,
                        });
                    }
                    let route_state = &channel.route_levels[destination.index()];
                    // The send is stored normalized but shown in dB like the
                    // strip fader; typed dB values map back through the curve.
                    let route_edit = match route_state.effective().copied() {
                        Some(original) => {
                            let mut route = original;
                            self.grid_row_label(ui, &route_label);
                            let slider =
                                parameter_slider_cell(ui, &mut route, specs::ROUTE_LEVEL, true);
                            let cell = value_cell(
                                ui,
                                egui::DragValue::new(&mut route)
                                    .range(0.0..=1.0)
                                    .speed(0.005)
                                    .custom_formatter(|value, _| {
                                        format!("{} dB", fader_level_text(value as f32))
                                    })
                                    .custom_parser(parse_route_level),
                                true,
                            );
                            ui.end_row();
                            parameter_response(ui, slider.union(cell), &mut route, original)
                                .changed()
                                .then_some(route)
                        }
                        None => {
                            self.grid_unknown_row(ui, &route_label, specs::ROUTE_LEVEL);
                            None
                        }
                    };
                    if let Some(route) = route_edit {
                        self.dispatch(SemanticCommand::SetRouteLevel {
                            source: id,
                            destination,
                            normalized: route,
                        });
                    }
                    if channel.capabilities.high_pass
                        && let Some(frequency) = self.grid_parameter_row(
                            ui,
                            low_cut_label,
                            channel.high_pass_hz.effective().copied(),
                            specs::HIGH_PASS,
                            low_cut == Some(true),
                        )
                    {
                        self.dispatch(SemanticCommand::SetHighPass {
                            input: id,
                            enabled: true,
                            frequency_hz: frequency.round() as u16,
                        });
                    }
                    if channel.capabilities.compressor
                        && let Some(compressor) = self.grid_parameter_row(
                            ui,
                            self.language.tr("Compressor", "压缩器"),
                            channel.compressor.amount.effective().copied(),
                            specs::COMPRESSOR_AMOUNT,
                            true,
                        )
                    {
                        self.dispatch(SemanticCommand::SetCompressorAmount {
                            input: id,
                            amount: compressor,
                        });
                    }
                });
        });
    }

    /// One grid row: label | slider | value. Returns the value only for a
    /// user edit; an unreported value shows a parked slider and a dash.
    fn grid_parameter_row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: Option<f32>,
        spec: ParameterSpec,
        enabled: bool,
    ) -> Option<f32> {
        let Some(original) = value else {
            self.grid_unknown_row(ui, label, spec);
            return None;
        };
        let mut value = original;
        self.grid_row_label(ui, label);
        let slider = parameter_slider_cell(ui, &mut value, spec, enabled);
        let cell = parameter_value_cell(ui, &mut value, spec, enabled);
        ui.end_row();
        parameter_response(ui, slider.union(cell), &mut value, original)
            .changed()
            .then_some(value)
    }

    /// The row of a parameter the device has not reported: the slider parked
    /// disabled at its default and a dash where the value goes.
    fn grid_unknown_row(&self, ui: &mut egui::Ui, label: &str, spec: ParameterSpec) {
        self.grid_row_label(ui, label);
        let mut parked = spec.default;
        parameter_slider_cell(ui, &mut parked, spec, false);
        value_placeholder(ui);
        ui.end_row();
    }

    fn grid_row_label(&self, ui: &mut egui::Ui, label: &str) {
        ui.label(
            RichText::new(label)
                .size(self.metrics.label_font())
                .color(palette(ui).secondary),
        );
    }

    fn input_eq_controls(&mut self, ui: &mut egui::Ui, id: InputId, channel: &InputChannelState) {
        let colors = palette(ui);
        if channel.capabilities.peq {
            ui.separator();
            section_heading(
                ui,
                self.language.tr("4-BAND PEQ", "四段参数均衡"),
                colors.text,
            );
            if let Some((band, gain)) = eq_gain_graph(ui, channel, self.metrics) {
                let state = &channel.eq.bands[band];
                if let (Some(frequency), Some(q)) =
                    (state.frequency_hz.effective(), state.q.effective())
                {
                    self.dispatch(SemanticCommand::SetPeqBand {
                        input: id,
                        band: band as u8,
                        frequency_hz: *frequency as u16,
                        q: *q,
                        gain_db: gain,
                    });
                }
            }
            ui.label(
                RichText::new(self.language.tr(
                    "Drag: edit · Shift: fine · Double-click: reset",
                    "拖动编辑 · Shift 精调 · 双击归零",
                ))
                .size(self.metrics.secondary_font)
                .color(colors.secondary),
            );
            for (index, band) in channel.eq.bands.iter().enumerate() {
                // The live values are presentation only: hashing them into
                // the widget ID resets expansion and child edits as they change.
                egui::CollapsingHeader::new(
                    RichText::new(join_known(vec![
                        Some(format!(
                            "{} {}",
                            self.language.tr("Band", "频段"),
                            index + 1
                        )),
                        band.frequency_hz
                            .effective()
                            .map(|frequency| format!("{frequency:.0} Hz")),
                        band.gain_db
                            .effective()
                            .map(|gain| format!("{gain:+.1} dB")),
                    ]))
                    .color(colors.text),
                )
                .id_salt(("input-peq-band", self.session_generation, id, index))
                .show(ui, |ui| {
                    let (Some(mut frequency), Some(mut q), Some(mut gain)) = (
                        band.frequency_hz.effective().copied(),
                        band.q.effective().copied(),
                        band.gain_db.effective().copied(),
                    ) else {
                        ui.label(waiting_for_device_text(self.language));
                        return;
                    };
                    let changed = parameter_value_row(
                        ui,
                        self.language.tr("Frequency", "频率"),
                        &mut frequency,
                        specs::EQ_FREQUENCY_WIRE,
                    )
                    .changed()
                        | parameter_value_row(ui, "Q", &mut q, specs::EQ_Q_WIRE).changed()
                        | eq_gain_row(
                            ui,
                            self.language.tr("Gain", "增益"),
                            &mut gain,
                            self.language,
                        )
                        .changed();
                    if changed {
                        self.dispatch(SemanticCommand::SetPeqBand {
                            input: id,
                            band: index as u8,
                            frequency_hz: frequency.round() as u16,
                            q,
                            gain_db: gain,
                        });
                    }
                });
            }
        }
    }
}
