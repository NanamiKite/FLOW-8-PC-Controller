use super::fx_setup_values;
use crate::app::Flow8App;
use crate::i18n::waiting_for_device_text;
use crate::theme::{add_enabled_ui_once, card, palette, section_heading};
use crate::widgets::mute_button;
use crate::widgets::{parameter_row, parameter_row_waiting, state_button};
use eframe::egui;
use flow8_core::{ChannelStateTarget, MuteTarget, SemanticCommand};
use flow8_model::{FX_PRESET_COUNT, FxId, FxState, fx_preset_info, specs};

impl Flow8App {
    pub(in crate::app) fn fx_output_inspector(
        &mut self,
        ui: &mut egui::Ui,
        fx_id: FxId,
        index: usize,
        effect: &FxState,
    ) {
        card(ui, |ui| {
            self.inspector_header(
                ui,
                ChannelStateTarget::Destination(self.store.state.selected_destination),
                |_, _| (),
            );
            self.fx_header_controls(ui, fx_id, effect);
            self.fx_preset_controls(ui, fx_id, index, effect);
            self.fx_pan_controls(ui, fx_id, effect);
            self.fx_setup_controls(ui, fx_id, effect);
            self.fx_tempo_controls(ui);
        });
    }

    fn fx_header_controls(&mut self, ui: &mut egui::Ui, fx_id: FxId, effect: &FxState) {
        ui.horizontal(|ui| {
            let muted = effect.muted.effective().copied().unwrap_or(false);
            if mute_button(ui, muted, self.language.tr("Mute", "静音")).clicked() {
                self.dispatch(SemanticCommand::SetMuteTarget {
                    target: MuteTarget::Fx(fx_id),
                    enabled: !muted,
                });
            }
        });
    }

    fn fx_preset_controls(
        &mut self,
        ui: &mut egui::Ui,
        fx_id: FxId,
        index: usize,
        effect: &FxState,
    ) {
        ui.add_space(6.0);
        let current_preset = effect.preset.effective().copied();
        let preset_label = current_preset
            .and_then(|id| fx_preset_info(fx_id, id))
            .map(|info| format!("{:02} · {}", info.id + 1, info.name))
            .unwrap_or_else(|| match current_preset {
                Some(id) => {
                    format!("{} {}", self.language.tr("Unknown preset", "未知预设"), id)
                }
                None => self
                    .language
                    .tr("No preset reported", "尚未收到预设")
                    .to_owned(),
            });
        let mut selected_preset = None;
        ui.horizontal(|ui| {
            ui.label(self.language.tr("Preset", "预设"));
            add_enabled_ui_once(ui, self.device_controls_ready(), |ui| {
                egui::ComboBox::from_id_salt(("fx-preset", index))
                    .selected_text(preset_label)
                    .width(190.0 * self.metrics.ui_scale)
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(360.0)
                            .show(ui, |ui| {
                                for id in 0..FX_PRESET_COUNT as u8 {
                                    let info =
                                        fx_preset_info(fx_id, id).expect("preset ID in range");
                                    if ui
                                        .selectable_label(
                                            current_preset == Some(id),
                                            format!("{:02} · {}", id + 1, info.name),
                                        )
                                        .clicked()
                                    {
                                        if current_preset != Some(id) {
                                            selected_preset = Some(id);
                                        }
                                        ui.close();
                                    }
                                }
                            });
                    });
            });
        });
        if let Some(preset) = selected_preset {
            self.dispatch(SemanticCommand::SetFxPreset { fx: fx_id, preset });
        }
    }

    fn fx_pan_controls(&mut self, ui: &mut egui::Ui, fx_id: FxId, effect: &FxState) {
        let pan_label = self.language.tr("Pan", "声像");
        match effect.pan.effective().copied() {
            Some(mut pan) => {
                if parameter_row(ui, pan_label, &mut pan, specs::PAN).changed() {
                    self.dispatch(SemanticCommand::SetFxPan {
                        fx: fx_id,
                        value: pan,
                    });
                }
            }
            None => {
                parameter_row_waiting(ui, pan_label, specs::PAN);
            }
        }
    }

    fn fx_setup_controls(&mut self, ui: &mut egui::Ui, fx_id: FxId, effect: &FxState) {
        let colors = palette(ui);
        let setup = fx_setup_values(effect);
        let (values, routes) = match setup {
            Some((values, routes)) => (values, routes),
            None => {
                // Nothing to show for a composite the device has not sent.
                for index in 0..3 {
                    parameter_row_waiting(
                        ui,
                        &format!("{} {}", self.language.tr("Parameter", "参数"), index + 1),
                        specs::FX_RAW,
                    );
                }
                ui.separator();
                section_heading(
                    ui,
                    self.language.tr("Return routing", "返回路由"),
                    colors.secondary,
                );
                ui.label(waiting_for_device_text(self.language));
                return;
            }
        };
        let mut values = values;
        let mut routes = routes;
        let mut setup_changed = false;
        for (index, value) in values.iter_mut().enumerate() {
            let mut display = *value as f32;
            setup_changed |= parameter_row(
                ui,
                &format!("{} {}", self.language.tr("Parameter", "参数"), index + 1),
                &mut display,
                specs::FX_RAW,
            )
            .changed();
            *value = display.round() as u8;
        }
        ui.separator();
        section_heading(
            ui,
            self.language.tr("Return routing", "返回路由"),
            colors.secondary,
        );
        ui.horizontal_wrapped(|ui| {
            for (index, label) in ["MAIN", "MON1", "MON2"].into_iter().enumerate() {
                if state_button(ui, routes[index], label, colors.purple).clicked() {
                    routes[index] = !routes[index];
                    setup_changed = true;
                }
            }
        });
        if setup_changed {
            self.dispatch(SemanticCommand::SetFxSetup {
                fx: fx_id,
                values,
                return_to_main: routes[0],
                return_to_mon1: routes[1],
                return_to_mon2: routes[2],
            });
        }
    }

    fn fx_tempo_controls(&mut self, ui: &mut egui::Ui) {
        match self.store.state.global_tempo_bpm.effective().copied() {
            Some(mut tempo) => {
                if parameter_row(ui, "BPM", &mut tempo, specs::TEMPO_DISPLAY).changed() {
                    self.dispatch(SemanticCommand::SetTempo {
                        bpm: tempo.round() as u16,
                    });
                }
            }
            None => {
                parameter_row_waiting(ui, "BPM", specs::TEMPO_DISPLAY);
            }
        }
    }
}
