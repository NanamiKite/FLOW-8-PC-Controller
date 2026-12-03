use crate::app::confirmation::{ConfirmationAction, valid_snapshot_name};
use crate::app::pages::snapshots::{
    DeviceSlotStatus, centered_snapshot_content, device_slot_status, snapshot_action_button,
    snapshot_card, snapshot_name_row, snapshot_status_badge,
};
use crate::app::{Flow8App, Page, RoutingTab};
use crate::fonts::configure_fonts;
use crate::i18n::{Language, UNKNOWN_VALUE, channel_number};
use crate::metrics::{
    CHANNEL_MAX_WIDTH, FADER_MIN_HEIGHT, INSPECTOR_MIN_WIDTH, LayoutMetrics, STAGE_CARD_BODY,
    STAGE_CARD_WIDTH, SnapshotGridLayout, UI_SCALE_MAX, UI_SCALE_MIN, UiMetrics,
    stage_default_position,
};
use crate::theme::configure_style;
use crate::theme::{accent_text, contrast, state_style, tab_style, theme_palette};
use crate::widgets::{
    FADER_SCALE, FaderGesture, fader_level_text, fader_sized, fader_thumb_y, fader_value_at_y,
    parse_route_level, segmented_choice,
};
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Align, Layout, Pos2, Rect, Vec2};
use flow8_core::{Flow8Store, SemanticCommand, SessionState};
use flow8_model::{EvidenceStatus, InputId, MixDestination};

use crate::logging::flow8_ble_verbose_logging;

#[test]
fn headless_fader_ignores_delayed_rx_during_drag_and_after_release() {
    fn render(
        context: &egui::Context,
        events: Vec<egui::Event>,
        store_value: f32,
        time: f64,
    ) -> (f32, bool, Rect) {
        let mut displayed = store_value;
        let mut changed = false;
        let mut rect = Rect::NOTHING;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut output = context.run_ui(raw, |ui| {
            let response = fader_sized(ui, &mut displayed, 50.0, 200.0, 0.75, Some(store_value));
            changed = response.changed();
            rect = response.rect;
        });
        output.textures_delta.clear();
        (displayed, changed, rect)
    }

    let context = egui::Context::default();
    let (_, _, rect) = render(&context, vec![], 0.5, 0.0);
    let thumb = Pos2::new(rect.center().x, rect.center().y);
    let press = egui::Event::PointerButton {
        pos: thumb,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    };
    let (pressed, _, _) = render(
        &context,
        vec![egui::Event::PointerMoved(thumb), press],
        0.5,
        0.1,
    );
    assert!((pressed - 0.5).abs() < 1.0e-6);

    let moved = Pos2::new(thumb.x, thumb.y - 40.0);
    let (dragged, changed, _) = render(&context, vec![egui::Event::PointerMoved(moved)], 0.5, 0.2);
    assert!(changed);
    assert!(dragged > 0.6);

    let (held, repeated, _) = render(&context, vec![], 0.2, 0.3);
    assert!(
        !repeated,
        "stale RX must not enqueue another identical fader TX"
    );
    assert!((held - dragged).abs() < 1.0e-6);

    let release = egui::Event::PointerButton {
        pos: moved,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    };
    let (released, _, _) = render(&context, vec![release], 0.2, 0.4);
    assert!((released - dragged).abs() < 1.0e-6);
    let (confirmed, _, _) = render(&context, vec![], dragged, 0.5);
    assert!((confirmed - dragged).abs() < 1.0e-6);
}

#[test]
fn fader_drag_tracks_pointer_without_reusing_stale_device_values() {
    let track = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(5.0, 200.0));
    let mut gesture = FaderGesture::begin(0.5, 100.0, track, true, false);
    assert!(!gesture.update(100.0, track, false));
    assert!(gesture.update(60.0, track, false));
    let dragged_target = fader_value_at_y(track, fader_thumb_y(track, 0.5) - 40.0);
    assert!((gesture.target - dragged_target).abs() < 1.0e-6);
    // A delayed RX might replace the Store value with 0.2. The active
    // gesture still displays the dragged target and does not enqueue another TX.
    let stale_confirmed = 0.2;
    assert!((gesture.target - stale_confirmed).abs() > 0.4);
    assert!(!gesture.update(60.0, track, false));
    assert!((gesture.target - dragged_target).abs() < 1.0e-6);
}

#[test]
fn fader_track_click_and_fine_drag_preserve_pointer_position() {
    let track = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(5.0, 200.0));
    let mut click = FaderGesture::begin(0.25, 20.0, track, false, false);
    assert!(click.update(20.0, track, false));
    assert!((click.target - fader_value_at_y(track, 20.0)).abs() < 1.0e-6);

    let mut fine = FaderGesture::begin(0.5, 100.0, track, true, false);
    assert!(!fine.update(100.0, track, false));
    assert!(fine.update(80.0, track, true));
    assert!((fine.target - 0.51).abs() < 1.0e-6);
    assert!(!fine.update(80.0, track, false));
    assert!((fine.target - 0.51).abs() < 1.0e-6);
}

#[test]
fn fader_scale_matches_physical_labels_and_thumb_positions() {
    assert_eq!(
        FADER_SCALE.map(|(_, label)| label),
        ["10", "0", "-10", "-30", "-∞"]
    );
    let track = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(5.0, 200.0));
    for (level, _) in FADER_SCALE {
        let y = fader_thumb_y(track, level);
        assert!((fader_value_at_y(track, y) - level).abs() < 1.0e-6);
    }
    assert!(fader_thumb_y(track, 0.001) < fader_thumb_y(track, 0.0));
    assert_eq!(fader_value_at_y(track, track.bottom() - 5.0), 0.0);
    assert_eq!(fader_level_text(0.0), "−∞");
    assert_eq!(fader_level_text(0.0001), "-89.5");
    assert_eq!(fader_level_text(1.0), "+10.0");
    // The device's 0 dB wire code decodes to -0.04 dB: zero is never "-0.0".
    assert_eq!(fader_level_text(0.75), "+0.0");
    assert_eq!(fader_level_text(191.0 / 255.0), "+0.0");
    assert_eq!(fader_level_text(190.0 / 255.0), "-0.2");
}

#[test]
fn fader_gesture_contains_only_active_drag_intent() {
    let track = Rect::from_min_max(Pos2::ZERO, Pos2::new(5.0, 200.0));
    let mut gesture = FaderGesture::begin(0.7, fader_thumb_y(track, 0.7), track, true, false);
    assert_eq!(gesture.target, 0.7);
    assert!(!gesture.update(fader_thumb_y(track, 0.7), track, false));
}

#[test]
fn snapshot_slots_use_only_confirmed_device_names_for_occupancy() {
    let mut slot = Flow8Store::disconnected().state.snapshots.device_slots[0].clone();
    assert_eq!(device_slot_status(&slot), DeviceSlotStatus::Unknown);
    slot.name.set_pending("Proposed name".into());
    assert_eq!(device_slot_status(&slot), DeviceSlotStatus::Unknown);
    slot.name
        .observe(String::new(), EvidenceStatus::VerifiedFromDevice);
    assert_eq!(device_slot_status(&slot), DeviceSlotStatus::Free);
    slot.name
        .observe("Vocal".into(), EvidenceStatus::VerifiedFromDevice);
    assert_eq!(
        device_slot_status(&slot),
        DeviceSlotStatus::Occupied("Vocal".into())
    );
}

#[test]
fn snapshot_grid_reflows_and_four_actions_keep_equal_nonoverlapping_widths() {
    assert_eq!(SnapshotGridLayout::new(831.0, 1.0, 8.0, 10).columns, 1);
    assert_eq!(SnapshotGridLayout::new(832.0, 1.0, 8.0, 10).columns, 2);
    let mut previous_columns = 0;
    for window_width in [1040.0, 1280.0, 1440.0, 1600.0, 1920.0, 2560.0] {
        let metrics = UiMetrics::calculate(Vec2::new(window_width, 920.0), 1.0, 1.0);
        let layout =
            SnapshotGridLayout::new(window_width - 36.0, metrics.ui_scale, metrics.spacing, 10);
        assert!(layout.columns >= previous_columns);
        previous_columns = layout.columns;
        assert!(4.0 * layout.button_width + 3.0 * layout.gap <= layout.card_inner_width + 0.1);
        for language in [Language::English, Language::Chinese] {
            let context = egui::Context::default();
            configure_style(&context, metrics);
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(window_width, 920.0),
                )),
                ..Default::default()
            };
            let mut rects = Vec::new();
            let mut output = context.run_ui(raw, |ui| {
                ui.set_width(layout.card_inner_width);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = layout.gap;
                    for (english, chinese) in [
                        ("Load", "载入"),
                        ("Save", "保存"),
                        ("Delete", "删除"),
                        ("Rename", "重命名"),
                    ] {
                        rects.push(
                            snapshot_action_button(
                                ui,
                                language.tr(english, chinese),
                                true,
                                Vec2::new(layout.button_width, metrics.control_height),
                            )
                            .rect,
                        );
                    }
                });
            });
            output.textures_delta.clear();
            assert_eq!(rects.len(), 4);
            for pair in rects.windows(2) {
                assert!(pair[0].right() <= pair[1].left());
                assert!((pair[0].width() - pair[1].width()).abs() < 0.1);
            }
            assert!(rects[3].right() - rects[0].left() <= layout.card_inner_width + 0.1);
        }
    }
    assert!(previous_columns > 1);
}

#[test]
fn snapshot_card_group_has_balanced_window_margins() {
    for width in [1040.0, 1280.0, 1440.0, 1600.0, 1920.0, 2560.0] {
        let metrics = UiMetrics::calculate(Vec2::new(width, 920.0), 1.0, 1.0);
        let layout = SnapshotGridLayout::new(width - 36.0, metrics.ui_scale, metrics.spacing, 10);
        let context = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 920.0))),
            ..Default::default()
        };
        let mut margins = (0.0, 0.0);
        let mut output = context.run_ui(raw, |ui| {
            let viewport = ui.max_rect();
            let group = centered_snapshot_content(ui, layout.group_width(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = layout.gap;
                    for _ in 0..layout.columns {
                        let _ = snapshot_card(ui, layout.card_inner_width, |ui| {
                            ui.label("01");
                        });
                    }
                });
            });
            margins = (
                group.response.rect.left() - viewport.left(),
                viewport.right() - group.response.rect.right(),
            );
        });
        output.textures_delta.clear();
        assert!(
            (margins.0 - margins.1).abs() <= 3.0,
            "width={width}, left={}, right={}",
            margins.0,
            margins.1
        );
        assert!(margins.0 >= 16.0 && margins.1 >= 16.0);
    }
}

#[test]
fn snapshot_cards_keep_status_in_header_and_reserve_name_height() {
    for language in [Language::English, Language::Chinese] {
        let context = egui::Context::default();
        let metrics = UiMetrics::calculate(Vec2::new(1040.0, 700.0), 1.0, 1.0);
        configure_style(&context, metrics);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1040.0, 700.0))),
            ..Default::default()
        };
        let mut cards = Vec::new();
        let mut output = context.run_ui(raw, |ui| {
            ui.horizontal(|ui| {
                for status in [
                    DeviceSlotStatus::Free,
                    DeviceSlotStatus::Occupied("Vocal".into()),
                ] {
                    let card = snapshot_card(ui, 410.0, |ui| {
                        let header = ui.horizontal(|ui| {
                            ui.label("01");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                snapshot_status_badge(ui, &status, language);
                            });
                        });
                        let name = match &status {
                            DeviceSlotStatus::Occupied(name) => Some(name.as_str()),
                            _ => None,
                        };
                        let name =
                            snapshot_name_row(ui, name, false, 410.0, metrics.body_font, language);
                        let actions = ui.horizontal(|ui| {
                            for (english, chinese) in [
                                ("Load", "载入"),
                                ("Save", "保存"),
                                ("Delete", "删除"),
                                ("Rename", "重命名"),
                            ] {
                                snapshot_action_button(
                                    ui,
                                    language.tr(english, chinese),
                                    true,
                                    Vec2::new(90.0, metrics.control_height),
                                );
                            }
                        });
                        (header.response.rect, name.rect, actions.response.rect)
                    });
                    cards.push((card.response.rect, card.inner));
                }
            });
        });
        output.textures_delta.clear();
        assert_eq!(cards.len(), 2);
        for (_, (header, name, actions)) in &cards {
            assert!(header.bottom() <= name.top());
            assert!(name.bottom() <= actions.top());
        }
        assert!((cards[0].0.height() - cards[1].0.height()).abs() < 0.1);
        assert!(cards[0].0.right() <= cards[1].0.left());
    }
}

#[test]
fn long_snapshot_name_does_not_expand_responsive_grid() {
    fn render_width(language: Language, name: &str) -> f32 {
        let context = egui::Context::default();
        let mut app = Flow8App::from_context(&context);
        app.language = language;
        app.store.state.snapshots.device_slots[0]
            .name
            .observe(name.into(), EvidenceStatus::VerifiedFromDevice);
        let mut width = 0.0;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 920.0))),
            ..Default::default()
        };
        let mut output = context.run_ui(raw, |ui| {
            width = ui.scope(|ui| app.snapshots_page(ui)).response.rect.width();
        });
        output.textures_delta.clear();
        width
    }

    for language in [Language::English, Language::Chinese] {
        let short = render_width(language, "A");
        let long = render_width(language, &"VeryLongSnapshotName".repeat(20));
        assert!(
            (short - long).abs() < 1.0,
            "snapshot grid changed width for {language:?}: {short} vs {long}"
        );
    }
}

#[test]
fn device_snapshot_actions_require_confirmation_and_cancel_is_safe() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    app.store.state.session = SessionState::Ready;
    app.page = Page::Snapshots;
    app.store.state.snapshots.device_slots[0]
        .name
        .observe("Vocal".into(), EvidenceStatus::VerifiedFromDevice);
    let observed_name = Some("Vocal".into());
    app.request_confirmation(ConfirmationAction::LoadDeviceSnapshot {
        slot: 0,
        observed_name: observed_name.clone(),
    });
    assert!(app.store.queue.is_empty());
    app.pending_confirmation = None; // Explicit Cancel.
    assert!(app.store.queue.is_empty());

    app.request_confirmation(ConfirmationAction::DeleteDeviceSnapshot {
        slot: 0,
        observed_name: observed_name.clone(),
    });
    app.page = Page::Settings;
    app.clear_stale_confirmation();
    assert!(app.pending_confirmation.is_none());
    app.confirm_pending_action();
    assert!(app.store.queue.is_empty());

    app.page = Page::Snapshots;
    app.request_confirmation(ConfirmationAction::SaveDeviceSnapshot {
        slot: 0,
        name: "Vocal".into(),
        observed_name,
    });
    assert!(app.store.queue.is_empty());
    app.confirm_pending_action();
    assert!(matches!(
        app.store.queue.pop(),
        Some(SemanticCommand::SaveSnapshot { slot: 0, .. })
    ));
}

#[test]
fn snapshot_names_obey_protocol_byte_limit_and_submit_edited_name() {
    assert!(!valid_snapshot_name("  "));
    assert!(!valid_snapshot_name("line\nbreak"));
    assert!(valid_snapshot_name("中文中文中文")); // 18 UTF-8 bytes.
    assert!(!valid_snapshot_name("中文中文中文中")); // 21 UTF-8 bytes.
    assert!(valid_snapshot_name("  Vocal  "));

    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    app.store.state.session = SessionState::Ready;
    app.page = Page::Snapshots;
    app.store.state.snapshots.device_slots[0]
        .name
        .observe("Old".into(), EvidenceStatus::VerifiedFromDevice);

    app.request_confirmation(ConfirmationAction::SaveDeviceSnapshot {
        slot: 0,
        name: "  New name  ".into(),
        observed_name: Some("Old".into()),
    });
    assert!(app.store.queue.is_empty());
    app.confirm_pending_action();
    assert!(matches!(
        app.store.queue.pop(),
        Some(SemanticCommand::SaveSnapshot { slot: 0, name }) if name == "New name"
    ));

    app.request_confirmation(ConfirmationAction::RenameDeviceSnapshot {
        slot: 0,
        name: "Vocal".into(),
        observed_name: Some("Old".into()),
    });
    assert!(app.store.queue.is_empty());
    app.confirm_pending_action();
    assert!(matches!(
        app.store.queue.pop(),
        Some(SemanticCommand::RenameSnapshot { slot: 0, name }) if name == "Vocal"
    ));

    app.request_confirmation(ConfirmationAction::SaveDeviceSnapshot {
        slot: 0,
        name: "中文中文中文中".into(),
        observed_name: Some("Old".into()),
    });
    app.confirm_pending_action();
    assert!(app.store.queue.is_empty());
}

#[test]
fn phantom_confirmation_expires_when_input_or_session_changes() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    app.store.state.session = SessionState::Ready;
    app.store.state.channels[0]
        .phantom_48v
        .observe(false, EvidenceStatus::VerifiedFromDevice);
    app.request_confirmation(ConfirmationAction::EnablePhantom(InputId::Input1));
    assert!(app.store.queue.is_empty());
    app.store.state.selected_input = Some(InputId::Input2);
    app.clear_stale_confirmation();
    assert!(app.pending_confirmation.is_none());
    app.confirm_pending_action();
    assert!(app.store.queue.is_empty());

    app.store.state.selected_input = Some(InputId::Input1);
    app.request_confirmation(ConfirmationAction::EnablePhantom(InputId::Input1));
    app.store.state.session = SessionState::Disconnected;
    app.clear_stale_confirmation();
    assert!(app.pending_confirmation.is_none());
    assert!(app.store.queue.is_empty());
}

#[test]
fn snapshot_name_refresh_uses_existing_read_only_protocol_request() {
    let mut queue = flow8_core::SemanticCommandQueue::default();
    queue.push(SemanticCommand::RequestSnapshotNames).unwrap();
    assert!(matches!(
        queue.front_protocol_tracked(),
        Some((_, flow8_protocol::TxCommand::GetSnapshotNames))
    ));
}

#[test]
fn production_gui_starts_disconnected_without_simulator_source() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    assert!(!app.store.is_simulator());
    assert_eq!(app.store.state.session, SessionState::Disconnected);
    assert!(app.store.queue.is_empty());
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 920.0))),
        ..Default::default()
    };
    let mut output = context.run_ui(raw, |ui| {
        app.connection_bar(ui);
        ui.add_enabled_ui(false, |ui| app.mixer(ui));
    });
    assert!(!output.shapes.is_empty());
    output.textures_delta.clear();
    app.dispatch(SemanticCommand::SetMute {
        input: InputId::Input1,
        enabled: true,
    });
    assert!(app.store.queue.is_empty());
    assert_eq!(app.store.state.channels[0].muted.pending, None);
}

#[test]
fn idle_mixer_never_echoes_received_pan_to_tx_queue() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    app.store = Flow8Store::disconnected();
    app.store.state.session = SessionState::Ready;
    for (endpoint, value) in [(0, 1.0 / 127.0), (6, 0.0), (15, 0.0)] {
        app.store
            .apply_rx(
                flow8_protocol::RxCommand::Pan { endpoint, value },
                EvidenceStatus::VerifiedFromDevice,
            )
            .unwrap();
    }
    app.store
        .apply_rx(
            flow8_protocol::RxCommand::Compressor {
                endpoint: 0,
                amount: 101.0 / 255.0,
            },
            EvidenceStatus::VerifiedFromDevice,
        )
        .unwrap();
    for _ in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 920.0))),
            ..Default::default()
        };
        let mut output = context.run_ui(raw, |ui| app.mixer(ui));
        output.textures_delta.clear();
        let mut commands = Vec::new();
        while let Some(command) = app.store.queue.pop() {
            commands.push(command);
        }
        assert!(commands.is_empty(), "idle GUI sent commands: {commands:?}");
    }
}

#[test]
fn all_pages_render_in_english_and_simplified_chinese() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);

    for size in [
        Vec2::new(1040.0, 700.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(1440.0, 920.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(2560.0, 1080.0),
    ] {
        app.metrics = UiMetrics::calculate(size, 1.0, app.preferences.ui_scale);
        configure_style(&context, app.metrics);
        for language in [Language::English, Language::Chinese] {
            app.language = language;
            for page in [
                Page::Mixer,
                Page::Stage,
                Page::Routing,
                Page::Snapshots,
                Page::Settings,
            ] {
                app.page = page;
                let routing_tabs: &[RoutingTab] = if page == Page::Routing {
                    &[RoutingTab::Routing, RoutingTab::Matrix]
                } else {
                    &[RoutingTab::Routing]
                };
                for routing_tab in routing_tabs {
                    app.routing_tab = *routing_tab;
                    let raw = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut output = context.run_ui(raw, |ui| {
                        app.connection_bar(ui);
                        app.layer_bar(ui);
                        app.status_bar(ui);
                        match page {
                            Page::Mixer => app.mixer(ui),
                            Page::Stage => app.stage_page(ui),
                            Page::Routing => app.routing_page(ui),
                            Page::Snapshots => app.snapshots_page(ui),
                            Page::Settings => app.settings_page(ui),
                        }
                    });
                    assert!(
                        !output.shapes.is_empty(),
                        "page {page:?} ({routing_tab:?}) rendered no shapes for {language:?} at {size:?}"
                    );
                    output.textures_delta.clear();
                    assert!(
                        app.store.queue.is_empty(),
                        "idle page {page:?} generated a device command for {language:?} at {size:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn stage_default_layout_spreads_with_the_canvas_and_stays_centered() {
    let card = Vec2::new(200.0, 190.0 + 30.0);
    let margin = 8.0;
    // A wide canvas caps the gaps and centers the block instead of piling
    // the cards up on the left.
    let wide = Vec2::new(1920.0, 891.0);
    let first = stage_default_position(0, wide, card, margin, 1.0);
    let fourth = stage_default_position(3, wide, card, margin, 1.0);
    let fifth = stage_default_position(4, wide, card, margin, 1.0);
    assert_eq!(fourth.x - first.x, 3.0 * (card.x + 120.0));
    assert!((first.x - (wide.x - fourth.x - card.x)).abs() <= 1.0);
    assert_eq!(fifth.x, first.x);
    assert_eq!(fifth.y - first.y, card.y + 80.0);
    assert!(first.y >= margin && fifth.y + card.y <= wide.y - margin + 1.0);
    // The minimum window shrinks the gaps toward their floor, never below.
    // (Pixel snapping only applies inside a live context; allow a point.)
    let small = Vec2::new(1040.0, 504.0);
    let first = stage_default_position(0, small, card, margin, 1.0);
    let fourth = stage_default_position(3, small, card, margin, 1.0);
    let fifth = stage_default_position(4, small, card, margin, 1.0);
    assert!((fourth.x - first.x - 3.0 * (card.x + 75.0)).abs() <= 3.0);
    assert!(fourth.x + card.x <= small.x - margin + 1.0);
    assert!((fifth.y - first.y - (card.y + 48.0)).abs() <= 1.0);
    assert!(first.x >= margin && first.y >= margin);
    // Scaled cards on a scaled canvas get the same treatment.
    let scaled = Vec2::new(1440.0, 705.0);
    let big = card * 1.2;
    let first = stage_default_position(0, scaled, big, margin * 1.2, 1.2);
    let fourth = stage_default_position(3, scaled, big, margin * 1.2, 1.2);
    assert!((fourth.x - first.x - 3.0 * (big.x + 144.0)).abs() <= 3.0);
}

#[test]
fn stage_layout_mode_renders_and_keeps_default_cards_inside_the_canvas() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    for scale in [UI_SCALE_MIN, 1.0, UI_SCALE_MAX] {
        let size = Vec2::new(1040.0, 700.0);
        app.metrics = UiMetrics::calculate(size, 1.0, scale);
        configure_style(&context, app.metrics);
        app.page = Page::Stage;
        app.stage_layout_mode = true;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut output = context.run_ui(raw, |ui| {
            app.connection_bar(ui);
            app.layer_bar(ui);
            app.status_bar(ui);
            app.stage_page(ui);
        });
        assert!(
            !output.shapes.is_empty(),
            "Layout mode rendered nothing at {scale}"
        );
        output.textures_delta.clear();
        let card = Vec2::new(
            (STAGE_CARD_WIDTH * scale).round_ui(),
            (STAGE_CARD_BODY * scale).round_ui() + app.metrics.control_height,
        );
        let margin = (8.0 * scale).round_ui();
        for (index, position) in app.stage_positions.iter().enumerate() {
            // Clamping into the canvas only ever pulls a card toward the
            // top-left corner.
            assert!(
                position.x >= margin && position.y >= margin,
                "{scale}: {position:?}"
            );
            if index < 4 {
                assert!(
                    position.x + card.x <= size.x - margin + 1.0,
                    "{scale}: {position:?}"
                );
            } else if scale <= 1.0 {
                // Two rows fit this window up to 100%; above that the clamp
                // may stack them, which Layout mode lets the user fix.
                let above = app.stage_positions[index - 4];
                assert!(
                    position.y >= above.y + card.y,
                    "{scale}: row 2 overlaps row 1"
                );
            }
        }
    }
}

#[test]
fn disconnected_pages_never_show_fabricated_values_or_stacked_dashes() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    assert_ne!(app.store.state.session, SessionState::Ready);
    let size = Vec2::new(1440.0, 920.0);
    app.metrics = UiMetrics::calculate(size, 1.0, 1.0);
    configure_style(&context, app.metrics);
    let mut texts = Vec::new();
    for page in [
        Page::Mixer,
        Page::Stage,
        Page::Routing,
        Page::Snapshots,
        Page::Settings,
    ] {
        app.page = page;
        let tabs: &[RoutingTab] = if page == Page::Routing {
            &[RoutingTab::Routing, RoutingTab::Matrix]
        } else {
            &[RoutingTab::Routing]
        };
        for routing_tab in tabs {
            app.routing_tab = *routing_tab;
            for inspector_input in [true, false] {
                for layout_mode in [false, true] {
                    app.inspector_input = inspector_input;
                    app.stage_layout_mode = layout_mode;
                    let raw = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut output = context.run_ui(raw, |ui| {
                        app.connection_bar(ui);
                        app.layer_bar(ui);
                        app.status_bar(ui);
                        match page {
                            Page::Mixer => app.mixer(ui),
                            Page::Stage => app.stage_page(ui),
                            Page::Routing => app.routing_page(ui),
                            Page::Snapshots => app.snapshots_page(ui),
                            Page::Settings => app.settings_page(ui),
                        }
                    });
                    collect_texts(&output.shapes, &mut texts);
                    output.textures_delta.clear();
                }
            }
        }
    }
    // Every unknown value reads "—"; nothing is formatted from a default.
    let fabricated = [
        "−∞ dB",
        " Hz",
        " ms",
        "+0.0 dB",
        "0.00",
        "PAN C",
        "BAL C",
        "· —",
        "— ·",
    ];
    for text in &texts {
        for needle in fabricated {
            assert!(
                !text.contains(needle),
                "{needle:?} leaked into disconnected text {text:?}"
            );
        }
    }
    // The placeholder itself is in use, so the check is not vacuous.
    assert!(texts.iter().any(|text| text.contains(UNKNOWN_VALUE)));
}

#[test]
fn stage_and_matrix_do_not_repeat_a_name_that_equals_its_channel_number() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    let size = Vec2::new(1920.0, 1080.0);
    app.metrics = UiMetrics::calculate(size, 1.0, 1.0);
    configure_style(&context, app.metrics);
    app.store.state.session = SessionState::Ready;
    app.channel_labels_requested = true;
    app.meter_request_target = Some(MixDestination::Main);
    for channel in &mut app.store.state.channels {
        channel.name.observe(
            channel_number(channel.id).to_owned(),
            EvidenceStatus::VerifiedFromDevice,
        );
    }
    let render = |app: &mut Flow8App| {
        let mut texts = Vec::new();
        for (page, tab) in [
            (Page::Stage, RoutingTab::Routing),
            (Page::Routing, RoutingTab::Matrix),
        ] {
            app.page = page;
            app.routing_tab = tab;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = context.run_ui(raw, |ui| {
                app.connection_bar(ui);
                app.layer_bar(ui);
                app.status_bar(ui);
                match page {
                    Page::Stage => app.stage_page(ui),
                    _ => app.routing_page(ui),
                }
            });
            collect_texts(&output.shapes, &mut texts);
            output.textures_delta.clear();
        }
        assert!(app.store.queue.is_empty());
        texts
    };
    let count = |texts: &[String], needle: &str| {
        texts.iter().filter(|text| text.as_str() == needle).count()
    };
    // A name that is the channel number is stated once per page.
    let texts = render(&mut app);
    assert_eq!(count(&texts, "USB / BT"), 2, "{texts:?}");
    assert_eq!(count(&texts, "CH 1"), 2, "{texts:?}");
    // A real name leads and the number follows.
    app.store.state.channels[InputId::UsbBluetooth.index()]
        .name
        .observe("Stream".into(), EvidenceStatus::VerifiedFromDevice);
    app.store.state.channels[InputId::Input1.index()]
        .name
        .observe("Vocal".into(), EvidenceStatus::VerifiedFromDevice);
    let texts = render(&mut app);
    assert_eq!(count(&texts, "USB / BT · Stream"), 1, "{texts:?}");
    assert_eq!(count(&texts, "CH 1 · Vocal"), 1, "{texts:?}");
    assert_eq!(count(&texts, "CH 1"), 1, "{texts:?}");
    assert!(
        texts.iter().all(|text| !text.contains("· USB / BT")),
        "{texts:?}"
    );
}

fn collect_texts(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<String>) {
    for clipped in shapes {
        collect_shape_texts(&clipped.shape, out);
    }
}

fn collect_shape_texts(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
        egui::Shape::Vec(inner) => inner.iter().for_each(|s| collect_shape_texts(s, out)),
        _ => {}
    }
}

#[test]
fn connected_buttons_in_one_row_share_top_and_bottom_edges() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    let size = Vec2::new(1920.0, 1080.0);
    app.metrics = UiMetrics::calculate(size, 1.0, 1.0);
    configure_style(&context, app.metrics);
    app.store.state.session = SessionState::Ready;
    app.channel_labels_requested = true;
    app.meter_request_target = Some(MixDestination::Main);
    for channel in &mut app.store.state.channels {
        channel
            .name
            .observe("MIC".into(), EvidenceStatus::VerifiedFromDevice);
    }
    let mut rows_checked = 0;
    for (page, tab) in [
        (Page::Settings, RoutingTab::Routing),
        (Page::Routing, RoutingTab::Routing),
        (Page::Stage, RoutingTab::Routing),
        (Page::Mixer, RoutingTab::Routing),
    ] {
        app.page = page;
        app.routing_tab = tab;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut output = context.run_ui(raw, |ui| {
            app.connection_bar(ui);
            app.layer_bar(ui);
            app.status_bar(ui);
            match page {
                Page::Settings => app.settings_page(ui),
                Page::Routing => app.routing_page(ui),
                Page::Stage => app.stage_page(ui),
                _ => app.mixer(ui),
            }
        });
        // Every painted button is a filled rect about one control tall (a
        // regressed stock button would be three points taller and still be
        // caught here). Buttons that share a row (overlapping y ranges,
        // within one card's width) must share their edges exactly: a stock
        // egui::Button is taller than the control height and let every
        // button in a row nudge the next one down.
        let mut rects: Vec<Rect> = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Rect(shape) = &clipped.shape {
                let rect = shape.rect;
                let height = rect.height();
                if shape.fill != egui::Color32::TRANSPARENT
                    && shape.stroke.width <= 2.0
                    && (app.metrics.control_height - 1.0..=app.metrics.control_height + 5.0)
                        .contains(&height)
                    && rect.width() >= 30.0
                {
                    rects.push(rect);
                }
            }
        }
        output.textures_delta.clear();
        // A segment sits inside its trough; nested rects are not siblings.
        let mut rects: Vec<Rect> = rects
            .iter()
            .copied()
            .filter(|rect| {
                !rects
                    .iter()
                    .any(|other| other != rect && other.contains_rect(*rect))
            })
            .collect();
        rects.sort_by(|a, b| {
            a.top()
                .total_cmp(&b.top())
                .then(a.left().total_cmp(&b.left()))
        });
        let mut row: Vec<Rect> = Vec::new();
        for rect in rects {
            // Same row: overlapping y ranges by at least half a button and
            // within one card's width.
            let same_row = |other: &Rect| {
                let overlap = rect.bottom().min(other.bottom()) - rect.top().max(other.top());
                overlap >= 0.5 * rect.height().min(other.height())
                    && other.left() - rect.right() < 300.0
                    && rect.left() - other.right() < 300.0
            };
            if row.iter().any(same_row) {
                row.push(rect);
                continue;
            }
            if !row.is_empty() {
                rows_checked += 1;
                for rect in &row {
                    assert_eq!(rect.top(), row[0].top(), "{page:?} row {row:?}");
                    assert_eq!(rect.bottom(), row[0].bottom(), "{page:?} row {row:?}");
                }
            }
            row = vec![rect];
        }
        assert!(app.store.queue.is_empty());
    }
    assert!(rows_checked > 10, "only {rows_checked} rows checked");
}

#[test]
fn stage_cards_keep_their_mute_and_solo_buttons_inside() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    let size = Vec2::new(1920.0, 1080.0);
    app.metrics = UiMetrics::calculate(size, 1.0, 1.0);
    configure_style(&context, app.metrics);
    app.store.state.session = SessionState::Ready;
    app.channel_labels_requested = true;
    app.meter_request_target = Some(MixDestination::Main);
    app.page = Page::Stage;
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut output = context.run_ui(raw, |ui| {
        app.connection_bar(ui);
        app.layer_bar(ui);
        app.status_bar(ui);
        app.stage_page(ui);
    });
    let dark = theme_palette(true);
    let card_fill = [dark.surface_alt, dark.stage_selected_surface];
    let button_fill = dark.control_surface;
    let mut cards = Vec::new();
    let mut buttons = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::Rect(shape) = &clipped.shape {
            let rect = shape.rect;
            if card_fill.contains(&shape.fill) && rect.width() > 150.0 {
                cards.push(rect);
            } else if shape.fill == button_fill
                && rect.height() > 20.0
                // The card's half-width button; the toolbar's Layout
                // button shares the fill but is narrower.
                && (80.0..=90.0).contains(&rect.width())
            {
                buttons.push(rect);
            }
        }
    }
    output.textures_delta.clear();
    assert_eq!(cards.len(), 7, "{cards:?}");
    assert_eq!(buttons.len(), 14, "{buttons:?}");
    // Each card holds its own pair: MUTE left of SOLO on one row.
    for card in &cards {
        let inside: Vec<Rect> = buttons
            .iter()
            .copied()
            .filter(|button| card.contains_rect(*button))
            .collect();
        assert_eq!(inside.len(), 2, "card {card:?} holds {inside:?}");
        assert_eq!(inside[0].top(), inside[1].top());
        assert!(inside[0].right() <= inside[1].left());
    }
}

#[test]
fn segmented_choices_keep_their_segments_inside_one_trough() {
    let context = egui::Context::default();
    let size = Vec2::new(1440.0, 920.0);
    let metrics = UiMetrics::calculate(size, 1.0, 1.0);
    configure_style(&context, metrics);
    let mut rects = Vec::new();
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut output = context.run_ui(raw, |ui| {
        let row = ui.horizontal_top(|ui| {
            let picked = segmented_choice(
                ui,
                Some(1),
                [(0, "MON"), (1, "USB 1/2"), (2, "USB 3/4")],
                egui::Color32::BLUE,
                108.0,
                metrics.control_height,
                1.0,
            );
            assert_eq!(picked, None);
        });
        rects.push(row.response.rect);
    });
    output.textures_delta.clear();
    let row = rects[0];
    assert!(
        (row.height() - metrics.control_height).abs() <= 1.0,
        "trough is {row:?}, control height {}",
        metrics.control_height
    );
    // Three segments of 106 plus two gaps of two and the trough's rim.
    assert!(
        (row.width() - (3.0 * 106.0 + 2.0 * 2.0 + 2.0 * 3.0)).abs() <= 1.0,
        "{row:?}"
    );
}

#[test]
fn ui_scale_clamps_to_the_supported_range() {
    let window = Vec2::new(1440.0, 920.0);
    assert_eq!(
        UiMetrics::calculate(window, 1.0, 0.5).ui_scale,
        UI_SCALE_MIN
    );
    assert_eq!(UiMetrics::calculate(window, 1.0, 0.85).ui_scale, 0.85);
    assert_eq!(
        UiMetrics::calculate(window, 1.0, 1.99).ui_scale,
        UI_SCALE_MAX
    );
    let shrunk = UiMetrics::calculate(window, 1.0, 0.80);
    assert!(shrunk.body_font < 14.0 && shrunk.control_height < 30.0);
    // The slider value is the rendered scale: window size no longer scales it.
    for size in [Vec2::new(1040.0, 700.0), Vec2::new(2560.0, 1080.0)] {
        assert_eq!(UiMetrics::calculate(size, 1.0, 1.0).ui_scale, 1.0);
        assert_eq!(UiMetrics::calculate(size, 1.0, 1.2).ui_scale, 1.2);
    }
}

#[test]
fn no_text_style_drops_below_twelve_points() {
    for scale in [UI_SCALE_MIN, 0.9, 1.0, 1.25, UI_SCALE_MAX] {
        let ui = UiMetrics::calculate(Vec2::new(1440.0, 920.0), 1.0, scale);
        for size in [
            ui.body_font,
            ui.button_font,
            ui.secondary_font,
            ui.small_font,
            ui.heading_font,
            ui.title_font(),
            ui.label_font(),
        ] {
            assert!(size >= 12.0, "{size} pt at {scale}");
        }
    }
}

#[test]
fn state_button_styles_meet_wcag_contrast_in_both_themes() {
    for dark in [true, false] {
        let colors = theme_palette(dark);
        // The three accents a state button can carry.
        for (name, accent) in [
            ("accent", colors.accent),
            ("danger", colors.danger_fill),
            ("attention", colors.attention),
        ] {
            for selected in [true, false] {
                let (text, fill, _) = state_style(colors, dark, selected, accent);
                let ratio = contrast(text, fill);
                assert!(
                    ratio >= 4.5,
                    "{name} selected={selected} dark={dark}: {ratio:.2}:1 ({text:?} on {fill:?})"
                );
            }
        }
        // Fills are opaque: a selected control reads the same wherever it
        // sits, which is what the contrast above assumes. In the light
        // theme the fill is the saturated accent itself, never a tint.
        let (_, fill, _) = state_style(colors, dark, true, colors.accent);
        assert!(fill.is_opaque(), "{fill:?}");
        if !dark {
            assert_eq!(fill, colors.accent);
            assert_eq!(
                state_style(colors, dark, true, colors.danger).1,
                colors.danger
            );
        }
        // Blue and red take white text; amber the dark one.
        for accent in [colors.accent, colors.danger] {
            assert_eq!(
                state_style(colors, dark, true, accent).0,
                egui::Color32::WHITE
            );
        }
        assert_ne!(
            state_style(colors, dark, true, colors.attention).0,
            egui::Color32::WHITE,
            "amber carries dark text"
        );
        let (tab_text, tab_fill) = tab_style(colors, dark, true);
        let tab_ratio = contrast(tab_text, tab_fill);
        assert!(
            tab_ratio >= 4.5,
            "tab dark={dark}: {tab_ratio:.2}:1 ({tab_text:?} on {tab_fill:?})"
        );
        // A panel toggle on: accent text and frame on the neutral fill.
        assert!(contrast(accent_text(colors), colors.control_surface) >= 4.5);
        // Labels on the surfaces they sit on, and the quiet text on the
        // trough of a segmented control.
        for (name, color) in [
            ("text", colors.text),
            ("accent", colors.accent),
            ("danger", colors.danger),
            ("ok", colors.ok),
            ("fx", colors.fx),
        ] {
            let ratio = contrast(color, colors.surface);
            assert!(ratio >= 4.5, "{name} label dark={dark}: {ratio:.2}:1");
        }
        assert!(contrast(colors.text, colors.segment_trough) >= 4.5);
        assert!(contrast(colors.secondary, colors.surface) >= 4.5);
    }
}

#[test]
fn route_db_text_round_trips_through_the_display_curve() {
    for normalized in [0.3, 0.5, 0.75, 0.9, 1.0] {
        let text = format!("{} dB", fader_level_text(normalized));
        let back = parse_route_level(&text).unwrap_or(-1.0);
        assert!(
            (back as f32 - normalized).abs() < 0.02,
            "{normalized} -> {text:?} -> {back}"
        );
    }
    assert_eq!(parse_route_level("−∞ dB"), Some(0.0));
    assert_eq!(parse_route_level("garbage"), None);
}

#[test]
fn responsive_metrics_scale_fonts_controls_and_mixer_widths() {
    // Fader labels, the gap, the meter and the strip frame at 100%.
    const MIN_STRIP: f32 = 126.0;
    let compact = UiMetrics::calculate(Vec2::new(1040.0, 700.0), 1.0, 1.0);
    let enlarged = UiMetrics::calculate(Vec2::new(1040.0, 700.0), 1.0, 1.40);
    assert!(enlarged.body_font > compact.body_font);
    assert!(enlarged.control_height > compact.control_height);

    let narrow =
        LayoutMetrics::calculate(Vec2::new(650.0, 700.0), compact, 7, true, true, MIN_STRIP);
    assert!(narrow.mixer_scrolls);
    assert_eq!(narrow.channel_width, MIN_STRIP);

    let wide = LayoutMetrics::calculate(
        Vec2::new(1920.0, 1080.0),
        enlarged,
        7,
        true,
        true,
        MIN_STRIP,
    );
    assert!(!wide.mixer_scrolls);
    assert!(wide.channel_width <= CHANNEL_MAX_WIDTH * enlarged.ui_scale);
    assert!(wide.channel_width > MIN_STRIP);
    // No upper clamp: a tall window keeps lengthening the fader.
    assert!(wide.fader_height > 320.0 * enlarged.ui_scale);

    // With the inspector closed the strips get its column as well.
    let collapsed = LayoutMetrics::calculate(
        Vec2::new(1920.0, 1080.0),
        enlarged,
        7,
        false,
        false,
        MIN_STRIP,
    );
    assert_eq!(collapsed.inspector_width, 0.0);
    assert!(collapsed.channel_area > wide.channel_area);

    let short =
        LayoutMetrics::calculate(Vec2::new(1600.0, 300.0), enlarged, 7, true, true, MIN_STRIP);
    assert!(short.strips_overflow);
    assert!((short.fader_height - FADER_MIN_HEIGHT * enlarged.ui_scale).abs() < 0.5);

    let base = UiMetrics::calculate(Vec2::new(1440.0, 920.0), 1.0, 1.0);
    assert_eq!(base.ui_scale, 1.0);

    // Capped strips on a wide window: gaps widen up to 3x, the rest is centered,
    // and the row still fits the channel area.
    let capped =
        LayoutMetrics::calculate(Vec2::new(1896.0, 900.0), base, 7, false, true, MIN_STRIP);
    assert!((capped.channel_width - CHANNEL_MAX_WIDTH).abs() < 0.5);
    assert_eq!(capped.strip_gap, 3.0 * base.spacing);
    assert!(capped.strip_leading > 0.0);
    let row = 16.0 + capped.strip_leading + 7.0 * capped.channel_width + 6.0 * capped.strip_gap;
    assert!(
        row <= capped.channel_area + 1.0,
        "row {row} exceeds {}",
        capped.channel_area
    );

    // Exact fill keeps the default gap and no leading space.
    let filled =
        LayoutMetrics::calculate(Vec2::new(1416.0, 900.0), base, 7, false, true, MIN_STRIP);
    assert_eq!(filled.strip_gap, base.spacing);
    assert_eq!(filled.strip_leading, 0.0);
}

#[test]
fn inspector_gives_up_its_width_before_the_strips_scroll() {
    let base = UiMetrics::calculate(Vec2::new(1440.0, 920.0), 1.0, 1.0);
    let shrunk = UiMetrics::calculate(Vec2::new(1440.0, 920.0), 1.0, 0.85);
    let min_at_85 = 121.0;

    // 100%: even the minimum inspector leaves no room, so the strips scroll
    // and the inspector keeps its preferred width.
    let full = LayoutMetrics::calculate(Vec2::new(1416.0, 900.0), base, 7, true, true, 126.0);
    assert!(full.mixer_scrolls);
    assert!(full.inspector_width > INSPECTOR_MIN_WIDTH);

    // 85%: dropping the inspector to its minimum makes seven strips fit.
    let small =
        LayoutMetrics::calculate(Vec2::new(1416.0, 900.0), shrunk, 7, true, true, min_at_85);
    assert!(!small.mixer_scrolls);
    assert!((small.inspector_width - INSPECTOR_MIN_WIDTH * shrunk.ui_scale).abs() < 1.0);
    assert!(small.channel_width >= min_at_85);
}

#[test]
fn interactive_visual_states_are_distinct() {
    let context = egui::Context::default();
    let metrics = UiMetrics::calculate(Vec2::new(1440.0, 920.0), 1.0, 1.0);
    configure_style(&context, metrics);
    let style = context.style_of(egui::Theme::Dark);
    assert_ne!(
        style.visuals.widgets.inactive.bg_fill,
        style.visuals.widgets.hovered.bg_fill
    );
    assert_ne!(
        style.visuals.widgets.hovered.bg_fill,
        style.visuals.widgets.active.bg_fill
    );
    assert_ne!(
        style.visuals.widgets.inactive.fg_stroke.color,
        style.visuals.widgets.noninteractive.fg_stroke.color
    );
    assert_eq!(
        style.visuals.widgets.inactive.bg_stroke.width,
        style.visuals.widgets.hovered.bg_stroke.width
    );
    assert_eq!(
        style.visuals.widgets.hovered.bg_stroke.width,
        style.visuals.widgets.active.bg_stroke.width
    );
    assert!((style.animation_time - 0.14).abs() < f32::EPSILON);
}

#[test]
fn language_switch_changes_all_representative_visible_strings() {
    let keys = [
        ("Connect", "连接"),
        ("MIXER", "混音器"),
        ("INPUT DETAIL", "输入详情"),
        ("MAIN OUT", "主输出"),
        ("FX ENGINE", "效果器"),
        ("Routing", "路由"),
        ("Stage View", "舞台视图"),
        ("Device Snapshots", "设备快照"),
        ("Preferences", "偏好设置"),
        ("Connection failed", "连接失败"),
        (
            "Wait for a complete FLOW 8 state sync before editing.",
            "请等待 FLOW 8 完成状态同步后再进行调整。",
        ),
    ];
    for (english, chinese) in keys {
        assert!(!english.is_empty());
        assert!(!chinese.is_empty());
        assert_ne!(
            Language::English.tr(english, chinese),
            Language::Chinese.tr(english, chinese)
        );
    }
}

#[test]
fn system_cjk_fallback_initialization_never_panics() {
    let context = egui::Context::default();
    configure_fonts(&context);
}

#[test]
fn settings_render_does_not_enqueue_unknown_or_disabled_writes() {
    let context = egui::Context::default();
    let mut app = Flow8App::from_context(&context);
    app.language = Language::Chinese;
    assert!(app.store.queue.is_empty());
    let mut output = context.run_ui(egui::RawInput::default(), |ui| app.settings_page(ui));
    assert!(!output.shapes.is_empty());
    assert!(app.store.queue.is_empty());
    output.textures_delta.clear();
}

#[test]
fn verbose_flow8_ble_filter_enables_production_log_capture() {
    assert!(flow8_ble_verbose_logging("flow8_ble=debug,flow8_gui=info"));
    assert!(flow8_ble_verbose_logging("flow8_ble=trace"));
    assert!(!flow8_ble_verbose_logging("flow8_ble=info"));
    assert!(!flow8_ble_verbose_logging("flow8_gui=debug"));
}
