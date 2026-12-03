use crate::app::{Flow8App, Page};
use crate::i18n::{Language, destination_name, localized_status_message, session_state_text};
use crate::theme::{add_enabled_ui_once, palette};
use crate::widgets::{action_button, small_tab, state_button};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, Color32, Layout, Shadow, Stroke};
use flow8_ble::DeviceCommand;
use flow8_core::{ChannelStateTarget, Flow8Store, SemanticCommand, SessionState};
use flow8_model::MixDestination;
use std::time::Duration;

const SHELL_MARGIN_X: i8 = 18;
const STATUS_BAR_HEIGHT: f32 = 24.0;
const SETUP_MENU_ID: &str = "setup-menu";

/// Shell bars are real panels so their frame spans the full window width.
/// The frame carries only the fill; the 1px boundary is painted separately
/// so the window's outer edges stay clean.
fn shell_bar(
    ui: &mut egui::Ui,
    id: &'static str,
    fill: Color32,
    margin_y: i8,
    add: impl FnOnce(&mut egui::Ui),
) {
    let colors = palette(ui);
    let frame = egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(SHELL_MARGIN_X, margin_y));
    let bar = egui::Panel::top(id).frame(frame).show(ui, add);
    ui.painter().hline(
        bar.response.rect.x_range(),
        bar.response.rect.bottom() - 0.5,
        Stroke::new(1.0, colors.border),
    );
}

/// Session status color: ready is ok, a session still working is attention,
/// an error is danger, and offline is simply quiet.
fn session_color(ui: &egui::Ui, state: SessionState) -> Color32 {
    let colors = palette(ui);
    match state {
        SessionState::Ready => colors.status_ok,
        SessionState::Error => colors.danger,
        SessionState::Disconnected => colors.secondary,
        _ => colors.attention,
    }
}

impl Flow8App {
    pub(super) fn connection_bar(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        shell_bar(ui, "connection-bar", colors.surface, 10, |ui| {
            ui.spacing_mut().item_spacing.x = self.metrics.spacing;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("FLOW 8")
                        .size(self.metrics.heading_font)
                        .strong()
                        .color(colors.text),
                );
                ui.label(
                    egui::RichText::new(self.language.tr("PC CONTROLLER", "PC 控制器"))
                        .size(self.metrics.small_font)
                        .color(colors.secondary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.setup_menu(ui);
                    let language_label = match self.language {
                        Language::English => "中文",
                        Language::Chinese => "English",
                    };
                    if action_button(ui, language_label).clicked() {
                        self.language = if self.language == Language::English {
                            Language::Chinese
                        } else {
                            Language::English
                        };
                        self.message =
                            localized_status_message(self.store.state.session, self.language);
                        ui.ctx().request_repaint();
                    }
                    self.connection_buttons(ui);
                    ui.add_space(self.metrics.spacing);
                    ui.separator();
                    ui.add_space(self.metrics.spacing);
                    ui.label(
                        egui::RichText::new(self.language.tr("Bluetooth", "蓝牙"))
                            .color(colors.secondary),
                    );
                    let state_text = if self.disconnect_request_pending {
                        self.language.tr("Disconnecting", "正在断开")
                    } else {
                        session_state_text(self.store.state.session, self.language)
                    };
                    // The dot carries the status color; the words stay in
                    // the readable text color.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            egui::RichText::new("●")
                                .strong()
                                .color(session_color(ui, self.store.state.session)),
                        );
                        ui.label(egui::RichText::new(state_text).color(colors.text));
                    });
                });
            });
        });
    }

    fn connection_buttons(&mut self, ui: &mut egui::Ui) {
        let disconnect = add_enabled_ui_once(ui, !self.disconnect_request_pending, |ui| {
            action_button(ui, self.language.tr("Disconnect", "断开"))
        })
        .inner;
        if disconnect.clicked()
            && let Err(error) = self.request_disconnect()
        {
            self.message = format!(
                "{}: {error}",
                self.language.tr("Could not disconnect", "无法断开连接")
            );
        }
        let idle = !self.connection_request_pending
            && !self.disconnect_request_pending
            && matches!(
                self.store.state.session,
                SessionState::Disconnected | SessionState::Error
            );
        let connect = add_enabled_ui_once(ui, idle, |ui| {
            action_button(ui, self.language.tr("Connect", "连接"))
        })
        .inner;
        if connect.clicked() {
            // A fresh session must not expose stale values from the prior device.
            self.store = Flow8Store::disconnected();
            self.reset_device_requests();
            self.state_sync_applied = false;
            self.eq_initial = [None; 7];
            self.delay_ms_draft = std::array::from_fn(|_| String::new());
            self.delay_ms_dirty = [false; 3];
            match self.runtime.send(DeviceCommand::Connect) {
                Ok(()) => {
                    self.connection_request_pending = true;
                    self.native_stage = None;
                    self.last_ble_error = None;
                }
                Err(error) => self.message = error,
            }
        }
        let scan = add_enabled_ui_once(ui, idle, |ui| {
            action_button(ui, self.language.tr("Scan", "扫描"))
        })
        .inner
        .on_disabled_hover_text(self.language.tr(
            "Disconnect before scanning for devices.",
            "请先断开当前设备，再扫描其他设备。",
        ));
        if scan.clicked() {
            match self.runtime.send(DeviceCommand::Scan {
                duration: Duration::from_secs(4),
            }) {
                Ok(()) => {
                    self.connection_request_pending = true;
                    self.native_stage = None;
                    self.last_ble_error = None;
                }
                Err(error) => self.message = error,
            }
        }
    }

    fn setup_menu(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        let on_setup_page = Page::SETUP_PAGES.contains(&self.page);
        // The accent selected state marks the open setup page in both
        // themes; the stock selection fill is too faint in the light one.
        let button = state_button(
            ui,
            on_setup_page,
            self.language.tr("Setup", "设置"),
            colors.accent,
        );
        // Right-align the menu to its button so it opens inside the window
        // instead of being clamped against the right edge; the bar margin
        // keeps it clear of the window border.
        egui::Popup::menu(&button)
            .id(egui::Id::new(SETUP_MENU_ID))
            .align(egui::RectAlign::BOTTOM_END)
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(Stroke::new(1.0, colors.border))
                    .shadow(Shadow {
                        offset: [0, 4],
                        blur: 12,
                        spread: 0,
                        color: colors.menu_shadow,
                    })
                    .corner_radius(6)
                    .inner_margin(6),
            )
            .show(|ui| {
                ui.set_min_width((150.0 * self.metrics.ui_scale).round_ui());
                if ui
                    .button(self.language.tr("Preferences", "偏好设置"))
                    .clicked()
                {
                    self.open_setup_page(Page::Settings);
                    ui.close();
                }
                if ui.button(self.language.tr("Snapshots", "快照")).clicked() {
                    self.open_setup_page(Page::Snapshots);
                    ui.close();
                }
            });
    }

    fn open_setup_page(&mut self, page: Page) {
        if !Page::SETUP_PAGES.contains(&self.page) {
            self.setup_return_page = self.page;
        }
        self.page = page;
    }

    /// Entry at the left of a Setup sub-page title: back to the main view
    /// the user was on before opening Setup.
    pub(super) fn setup_back_button(&mut self, ui: &mut egui::Ui) {
        if action_button(ui, self.language.tr("← Back", "← 返回")).clicked() {
            self.page = self.setup_return_page;
        }
    }

    pub(super) fn layer_bar(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        shell_bar(ui, "layer-bar", colors.toolbar_surface, 7, |ui| {
            ui.horizontal(|ui| {
                self.view_button(ui, Page::Mixer, self.language.tr("MIXER", "混音器"));
                self.view_button(ui, Page::Stage, self.language.tr("STAGE", "舞台"));
                self.view_button(ui, Page::Routing, self.language.tr("ROUTING", "路由"));
            });
        });
    }

    /// The only bus switch in the app; the MIXER and STAGE toolbars both show it.
    pub(super) fn bus_buttons(&mut self, ui: &mut egui::Ui) {
        for destination in MixDestination::ALL {
            let selected = self.store.state.selected_destination == destination;
            if small_tab(ui, selected, destination_name(destination)).clicked() {
                self.select_destination(destination);
            }
        }
    }

    fn view_button(&mut self, ui: &mut egui::Ui, page: Page, label: &str) {
        if small_tab(ui, self.page == page, label).clicked() {
            self.page = page;
        }
    }

    fn select_destination(&mut self, destination: MixDestination) {
        if self.store.state.selected_destination == destination {
            return;
        }
        self.store.state.selected_destination = destination;
        if self.device_controls_ready() {
            self.dispatch(SemanticCommand::RequestChannelState {
                target: ChannelStateTarget::Destination(destination),
            });
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let colors = palette(ui);
        let height = (STATUS_BAR_HEIGHT * self.metrics.ui_scale).round_ui();
        let frame = egui::Frame::new()
            .fill(colors.toolbar_surface)
            .inner_margin(egui::Margin::symmetric(SHELL_MARGIN_X, 0));
        let bar = egui::Panel::bottom("status-bar")
            .exact_size(height)
            .frame(frame)
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(&self.message)
                            .size(self.metrics.small_font)
                            .color(colors.secondary),
                    );
                });
            });
        ui.painter().hline(
            bar.response.rect.x_range(),
            bar.response.rect.top() + 0.5,
            Stroke::new(1.0, colors.border),
        );
    }
}
