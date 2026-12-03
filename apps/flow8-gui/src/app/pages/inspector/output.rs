use crate::app::Flow8App;
use crate::i18n::{UNKNOWN_VALUE, waiting_for_device_text};
use crate::theme::{card, palette, section_heading};
use crate::widgets::mute_button;
use crate::widgets::{output_eq_graph, parameter_row, parameter_row_waiting, state_button};
use eframe::egui;
use flow8_core::{ChannelStateTarget, KnownSetting, MuteTarget, SemanticCommand};
use flow8_model::DELAY_TICKS_PER_MILLISECOND;
use flow8_model::{MixBusId, MixBusState, specs};

impl Flow8App {
    pub(in crate::app) fn bus_output_inspector(
        &mut self,
        ui: &mut egui::Ui,
        bus_id: MixBusId,
        bus: &MixBusState,
    ) {
        card(ui, |ui| {
            self.inspector_header(
                ui,
                ChannelStateTarget::Destination(self.store.state.selected_destination),
                |_, _| (),
            );
            self.bus_header_controls(ui, bus_id, bus);
            self.bus_dynamics_controls(ui, bus_id, bus);
            self.bus_eq_controls(ui, bus_id, bus);
            self.bus_delay_indicator(ui, bus);
        });
    }

    fn bus_header_controls(&mut self, ui: &mut egui::Ui, bus_id: MixBusId, bus: &MixBusState) {
        let colors = palette(ui);
        ui.horizontal(|ui| {
            let muted = bus.muted.effective().copied().unwrap_or(false);
            if mute_button(ui, muted, self.language.tr("Mute", "静音")).clicked() {
                self.dispatch(SemanticCommand::SetMuteTarget {
                    target: MuteTarget::Bus(bus_id),
                    enabled: !muted,
                });
            }
            if matches!(bus_id, MixBusId::Monitor1 | MixBusId::Monitor2) {
                let linked = self
                    .store
                    .state
                    .routing
                    .monitor_link
                    .stereo_linked
                    .effective()
                    .copied()
                    .unwrap_or(false);
                if state_button(ui, linked, "MON1 ↔ MON2", colors.accent).clicked() {
                    self.dispatch(SemanticCommand::SetSetting(
                        KnownSetting::MonitorStereoLink(!linked),
                    ));
                }
            }
        });
    }

    fn bus_dynamics_controls(&mut self, ui: &mut egui::Ui, bus_id: MixBusId, bus: &MixBusState) {
        if let Some(balance) = bus.balance.as_ref() {
            let balance_label = self.language.tr("Balance", "平衡");
            match balance.effective().copied() {
                Some(mut value) => {
                    if parameter_row(ui, balance_label, &mut value, specs::PAN).changed() {
                        self.dispatch(SemanticCommand::SetBusBalance { bus: bus_id, value });
                    }
                }
                None => {
                    parameter_row_waiting(ui, balance_label, specs::PAN);
                }
            }
        }
        let limiter_label = self.language.tr("Limiter", "限制器");
        match bus.limiter.threshold_db.effective().copied() {
            Some(mut limiter) => {
                if parameter_row(ui, limiter_label, &mut limiter, specs::LIMITER).changed() {
                    self.dispatch(SemanticCommand::SetLimiter {
                        bus: bus_id,
                        threshold_db: limiter,
                    });
                }
            }
            None => {
                parameter_row_waiting(ui, limiter_label, specs::LIMITER);
            }
        }
    }

    fn bus_eq_controls(&mut self, ui: &mut egui::Ui, bus_id: MixBusId, bus: &MixBusState) {
        let colors = palette(ui);
        ui.separator();
        section_heading(
            ui,
            self.language.tr("9-band GEQ", "9 段图示均衡"),
            colors.secondary,
        );
        if let Some((index, gain_db)) = output_eq_graph(ui, &bus.eq, self.metrics) {
            let band = &bus.eq.bands[index];
            if let (Some(frequency), Some(q)) = (band.frequency_hz.effective(), band.q.effective())
            {
                self.dispatch(SemanticCommand::SetGeqBand {
                    bus: bus_id,
                    band: index as u8,
                    frequency_hz: *frequency as u16,
                    q: *q,
                    gain_db,
                });
            }
        }
        ui.label(
            egui::RichText::new(self.language.tr(
                "Drag a point · Shift: fine · Double-click: 0 dB",
                "拖动节点 · Shift 精调 · 双击归零",
            ))
            .size(self.metrics.small_font)
            .color(colors.secondary),
        );
        ui.collapsing(self.language.tr("Band values", "各频段数值"), |ui| {
            for (index, band) in bus.eq.bands.iter().enumerate() {
                let (Some(frequency), Some(q), Some(mut gain)) = (
                    band.frequency_hz.effective().copied(),
                    band.q.effective().copied(),
                    band.gain_db.effective().copied(),
                ) else {
                    ui.label(waiting_for_device_text(self.language));
                    continue;
                };
                if parameter_row(ui, &format!("{frequency} Hz"), &mut gain, specs::EQ_GAIN)
                    .changed()
                {
                    self.dispatch(SemanticCommand::SetGeqBand {
                        bus: bus_id,
                        band: index as u8,
                        frequency_hz: frequency as u16,
                        q,
                        gain_db: gain,
                    });
                }
            }
        });
    }

    fn bus_delay_indicator(&mut self, ui: &mut egui::Ui, bus: &MixBusState) {
        let colors = palette(ui);
        if self.preferences.show_output_delay_indicator {
            let delay = bus
                .delay_ticks
                .effective()
                .copied()
                .map(|ticks| {
                    format!(
                        "{:.2} ms",
                        ticks as f32 / DELAY_TICKS_PER_MILLISECOND as f32
                    )
                })
                .unwrap_or_else(|| UNKNOWN_VALUE.to_owned());
            ui.label(
                egui::RichText::new(format!("{}: {delay}", self.language.tr("Delay", "延迟")))
                    .size(10.0)
                    .color(colors.secondary),
            );
        }
    }
}
