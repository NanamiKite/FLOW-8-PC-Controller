use crate::app::{Flow8App, bus_id_for_destination};
use crate::i18n::{destination_name, display_name};
use crate::theme::palette;
use eframe::egui::{self, Align, Layout};
use flow8_core::{ChannelStateTarget, SemanticCommand};
use flow8_model::{FxId, MixDestination};

mod fx;
mod input;
mod output;

impl Flow8App {
    /// Title row of a Details card. `controls` sits right after the title so
    /// frequent switches such as Mute/Solo stay visible without scrolling.
    fn inspector_header(
        &mut self,
        ui: &mut egui::Ui,
        target: ChannelStateTarget,
        controls: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let colors = palette(ui);
        let title = match target {
            ChannelStateTarget::Input(input) => display_name(input, self.language),
            ChannelStateTarget::Destination(destination) => destination_name(destination),
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(self.metrics.title_font())
                    .strong()
                    .color(colors.text),
            );
            controls(self, ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(
                        egui::RichText::new(self.language.tr("Refresh", "刷新")).color(colors.text),
                    ))
                    .on_hover_text(self.language.tr("Refresh channel", "刷新通道"))
                    .clicked()
                {
                    self.dispatch(SemanticCommand::RequestChannelState { target });
                }
            });
        });
        ui.separator();
    }

    pub(in crate::app) fn output_inspector(&mut self, ui: &mut egui::Ui) {
        let destination = self.store.state.selected_destination;
        if let Some(bus_id) = bus_id_for_destination(destination)
            && let Some(bus) = self.store.state.bus_for_destination(destination).cloned()
        {
            self.bus_output_inspector(ui, bus_id, &bus);
        } else if matches!(destination, MixDestination::Fx1 | MixDestination::Fx2) {
            let (fx_id, index) = if destination == MixDestination::Fx1 {
                (FxId::Fx1, 0)
            } else {
                (FxId::Fx2, 1)
            };
            let effect = self.store.state.effects[index].clone();
            self.fx_output_inspector(ui, fx_id, index, &effect);
        }
    }
}

pub(super) fn fx_setup_values(effect: &flow8_model::FxState) -> Option<([u8; 3], [bool; 3])> {
    Some((
        [
            *effect.parameters[0].effective()?,
            *effect.parameters[1].effective()?,
            *effect.parameters[2].effective()?,
        ],
        [
            *effect.return_to_main.effective()?,
            *effect.return_to_mon1.effective()?,
            *effect.return_to_mon2.effective()?,
        ],
    ))
}
