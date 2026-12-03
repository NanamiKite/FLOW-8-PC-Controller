use crate::theme::palette;
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, FontId, Vec2};

use crate::i18n::Language;

pub(super) const UI_SCALE_MIN: f32 = 0.75;
pub(super) const UI_SCALE_MAX: f32 = 1.50;
/// Step of the UI Scale slider; 100 % lands on a step in both halves.
pub(super) const UI_SCALE_STEP: f32 = 0.05;

pub(super) const SETTINGS_CONTENT_MAX_WIDTH: f32 = 1400.0;
pub(super) const ROUTING_CONTENT_MAX_WIDTH: f32 = 1440.0;
pub(super) const TAB_BUTTON_MIN_WIDTH: f32 = 72.0;
pub(super) const STATE_BUTTON_MIN_WIDTH: f32 = 52.0;
pub(super) const PARAMETER_VALUE_MIN_WIDTH: f32 = 88.0;
/// Value box of the three-column Details grid: narrow, with tight padding,
/// so the slider between label and value keeps its travel.
pub(super) const GRID_VALUE_WIDTH: f32 = 64.0;

// Mixer column geometry, in logical points at 100% scale.
pub(super) const CHANNEL_MAX_WIDTH: f32 = 168.0;
pub(super) const INSPECTOR_MIN_WIDTH: f32 = 320.0;
pub(super) const INSPECTOR_MAX_WIDTH: f32 = 430.0;
pub(super) const MASTER_WIDTH: f32 = 166.0;
pub(super) const MIXER_DIVIDER_WIDTH: f32 = 24.0;
pub(super) const FADER_MIN_HEIGHT: f32 = 140.0;
/// Channel strip frame: 8-point margins plus the 1-point stroke on each side.
pub(super) const STRIP_FRAME_INSET: f32 = 18.0;
/// The 4-point frame around the strip row inside the scroll area.
pub(super) const STRIP_ROW_INSET: f32 = 8.0;
/// The 48 V / STEREO slot under the channel name keeps every PAN aligned.
pub(super) const STRIP_STATUS_HEIGHT: f32 = 16.0;
/// The level meter is drawn between x=3 and x=14 of its slot.
pub(super) const STRIP_METER_MIN_WIDTH: f32 = 18.0;
/// Horizontal padding of the MUTE / SOLO buttons, so both fit a minimum strip.
pub(super) const STRIP_BUTTON_PADDING: f32 = 4.0;
/// Mixer scroll bars: handle width plus egui's 4-point inner margin. Every
/// strip-row width is budgeted against the viewport minus this, because a
/// bar that appears shrinks the viewport and would otherwise sustain itself.
pub(super) const MIXER_SCROLL_BAR_WIDTH: f32 = 10.0;
pub(super) const MIXER_SCROLL_BAR_ALLOCATED: f32 = MIXER_SCROLL_BAR_WIDTH + 4.0;
/// Draggable length the Details sliders keep even at the minimum panel width.
pub(super) const PARAMETER_SLIDER_MIN_WIDTH: f32 = 95.0;

// Stage card geometry, in logical points at 100% scale. The MUTE / SOLO row
// adds the themed control height below the card body.
pub(super) const STAGE_CARD_WIDTH: f32 = 200.0;
pub(super) const STAGE_CARD_BODY: f32 = 190.0;
pub(super) const STAGE_KNOB_RADIUS: f32 = 46.0;
/// Centers of the card title, the channel number under it, and the knob, from
/// the card top. The knob sits clear of the number's baseline by a visible
/// gap rather than touching its tick marks.
pub(super) const STAGE_TITLE_Y: f32 = 18.0;
pub(super) const STAGE_SUBTITLE_STEP: f32 = 13.0;
pub(super) const STAGE_KNOB_CENTER_Y: f32 = 104.0;
/// Pitch of the reference dot grid drawn on the Layout-mode canvas.
pub(super) const STAGE_GRID_STEP: f32 = 24.0;
/// Default card gaps: what a tight canvas still keeps between cards, and the
/// most a wide one spreads them before the block is centered instead.
pub(super) const STAGE_MIN_GAP: f32 = 40.0;
pub(super) const STAGE_MAX_GAP_X: f32 = 120.0;
pub(super) const STAGE_MAX_GAP_Y: f32 = 80.0;
const STAGE_COLUMNS: f32 = 4.0;
const STAGE_ROWS: f32 = 2.0;

/// Default position of stage card `index` before the user moves anything:
/// four columns and two rows with canvas-sized gaps, the whole block centered.
/// A canvas too small for the cards falls back to the minimum gaps; the
/// caller clamps the result into the canvas.
pub(super) fn stage_default_position(
    index: usize,
    canvas: Vec2,
    card: Vec2,
    margin: f32,
    scale: f32,
) -> Vec2 {
    let min_gap = (STAGE_MIN_GAP * scale).round_ui();
    let gap = Vec2::new(
        ((canvas.x - 2.0 * margin - STAGE_COLUMNS * card.x) / (STAGE_COLUMNS - 1.0))
            .clamp(min_gap, (STAGE_MAX_GAP_X * scale).round_ui())
            .round_ui(),
        ((canvas.y - 2.0 * margin - STAGE_ROWS * card.y) / (STAGE_ROWS - 1.0))
            .clamp(min_gap, (STAGE_MAX_GAP_Y * scale).round_ui())
            .round_ui(),
    );
    let block = Vec2::new(
        STAGE_COLUMNS * card.x + (STAGE_COLUMNS - 1.0) * gap.x,
        STAGE_ROWS * card.y + (STAGE_ROWS - 1.0) * gap.y,
    );
    let origin = Vec2::new(
        ((canvas.x - block.x) / 2.0).max(margin),
        ((canvas.y - block.y) / 2.0).max(margin),
    );
    let (column, row) = ((index % 4) as f32, (index / 4) as f32);
    origin + Vec2::new(column * (card.x + gap.x), row * (card.y + gap.y))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct UiMetrics {
    pub(super) ui_scale: f32,
    pub(super) body_font: f32,
    pub(super) button_font: f32,
    pub(super) secondary_font: f32,
    pub(super) small_font: f32,
    pub(super) heading_font: f32,
    pub(super) control_height: f32,
    pub(super) spacing: f32,
}

impl UiMetrics {
    pub(super) fn calculate(_available: Vec2, _pixels_per_point: f32, user_scale: f32) -> Self {
        // The slider value is the rendered scale: persisted or hand-edited
        // values outside the supported range load as the nearest bound.
        let scale = user_scale.clamp(UI_SCALE_MIN, UI_SCALE_MAX);
        // Fractional point sizes render soft; every text style lands on a whole
        // point, and none below the 12-point legibility floor.
        Self {
            ui_scale: scale,
            body_font: (14.0 * scale).round().max(12.0),
            button_font: (13.0 * scale).round().max(12.0),
            secondary_font: (12.0 * scale).round().max(12.0),
            small_font: (12.0 * scale).round().max(12.0),
            heading_font: (22.0 * scale).round(),
            control_height: (30.0 * scale).round_ui(),
            // add_space advances the cursor without rounding it. Keep scaled
            // spacing on egui's logical grid so trailing gaps stay aligned too.
            spacing: (8.0 * scale).round_ui(),
        }
    }

    /// Details panel title: one step above body text.
    pub(super) fn title_font(self) -> f32 {
        (self.body_font * 1.15).round()
    }

    /// Parameter labels: one step below body text, never under 12 points.
    pub(super) fn label_font(self) -> f32 {
        (self.body_font * 0.9).round().max(12.0)
    }
}

/// Fixed strip rows shared by every channel and the master, so the fader
/// area is whatever the viewport leaves after them.
pub(super) fn strip_header_height(ui: UiMetrics, show_icons: bool) -> f32 {
    ((if show_icons { 182.0 } else { 152.0 }) * ui.ui_scale).round_ui()
}

/// dB readout, MUTE/SOLO and the EQ/COMP badges, with two 3-point gaps.
pub(super) fn strip_footer_height(ui: UiMetrics) -> f32 {
    (ui.body_font * 1.5).round_ui()
        + ui.control_height
        + (ui.button_font * 1.5).round_ui()
        + 2.0 * (3.0 + ui.spacing)
}

pub(super) fn strip_fixed_height(ui: UiMetrics, show_icons: bool) -> f32 {
    2.0 * STRIP_ROW_INSET * ui.ui_scale
        + STRIP_FRAME_INSET
        + strip_header_height(ui, show_icons)
        + strip_footer_height(ui)
        + 2.0 * ui.spacing
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LayoutMetrics {
    pub(super) channel_width: f32,
    pub(super) fader_height: f32,
    pub(super) inspector_width: f32,
    pub(super) channel_area: f32,
    /// Gap between strips; wider than the spacing only when capped strips
    /// leave spare width.
    pub(super) strip_gap: f32,
    /// Leading space that centers whatever spare the wider gaps did not use.
    pub(super) strip_leading: f32,
    /// The strips do not fit side by side and scroll horizontally.
    pub(super) mixer_scrolls: bool,
    /// Even the minimum fader leaves the strips taller than the viewport.
    pub(super) strips_overflow: bool,
}

impl LayoutMetrics {
    /// `available` is the strip row: the full mixer width and the height
    /// left below the INPUTS header. `min_channel_width` is what one strip
    /// needs for its fader and meter side by side.
    pub(super) fn calculate(
        available: Vec2,
        ui: UiMetrics,
        visible_channels: usize,
        inspector_open: bool,
        show_icons: bool,
        min_channel_width: f32,
    ) -> Self {
        let scale = ui.ui_scale;
        let wide = available.x >= 1760.0 * scale;
        let channels = visible_channels.max(1) as f32;
        let gaps = (channels - 1.0).max(1.0);
        // Same rounding as the frame around the strip row.
        let inset = 2.0 * (STRIP_ROW_INSET * scale).round_ui();
        let dividers = MIXER_DIVIDER_WIDTH * scale * if inspector_open { 2.0 } else { 1.0 };
        let area_for = |inspector: f32| {
            (available.x - MASTER_WIDTH * scale - inspector - dividers)
                .max(0.0)
                .round_ui()
        };
        // A scrollbar shrinks the viewport by its own width, so the strips are
        // budgeted against the smaller viewport: content that exactly fills
        // the larger one would otherwise keep a bar alive forever.
        let budget_for =
            |inspector: f32| (area_for(inspector) - MIXER_SCROLL_BAR_ALLOCATED).max(0.0);
        let strips_min = min_channel_width * channels + ui.spacing * gaps + inset;
        let inspector_width = if inspector_open {
            let preferred = (available.x * if wide { 0.24 } else { 0.27 })
                .clamp(INSPECTOR_MIN_WIDTH * scale, INSPECTOR_MAX_WIDTH * scale)
                .round_ui();
            // Give the strips room before making them scroll: drop the
            // inspector to its minimum when that is enough.
            let minimum = (INSPECTOR_MIN_WIDTH * scale).round_ui();
            if budget_for(preferred) >= strips_min || budget_for(minimum) < strips_min {
                preferred
            } else {
                minimum
            }
        } else {
            0.0
        };
        let channel_area = area_for(inspector_width);
        let budget = budget_for(inspector_width);
        let natural_width = ((budget - inset - ui.spacing * gaps) / channels).max(0.0);
        let channel_width = natural_width.clamp(min_channel_width, CHANNEL_MAX_WIDTH * scale);
        // Capped strips leave spare width: spread it into the gaps first so the
        // row still reaches MAIN MASTER, then center what is left.
        let spare =
            (budget - inset - (channel_width + ui.spacing) * channels + ui.spacing).max(0.0);
        let strip_gap = (ui.spacing + spare / gaps).min(3.0 * ui.spacing);
        let strip_leading = ((spare - (strip_gap - ui.spacing) * gaps) / 2.0).max(0.0);
        let fixed_height = strip_fixed_height(ui, show_icons);
        let min_fader = FADER_MIN_HEIGHT * scale;
        Self {
            // Floor: rounding up would make the strips a fraction taller or
            // wider than the viewport and trigger a spurious scrollbar.
            channel_width: channel_width.floor(),
            fader_height: (available.y - fixed_height).max(min_fader).floor(),
            inspector_width,
            channel_area,
            strip_gap: strip_gap.floor(),
            strip_leading: strip_leading.floor(),
            mixer_scrolls: natural_width < min_channel_width,
            strips_overflow: available.y - fixed_height < min_fader,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SnapshotGridLayout {
    pub(super) columns: usize,
    pub(super) card_inner_width: f32,
    pub(super) button_width: f32,
    pub(super) gap: f32,
}

impl SnapshotGridLayout {
    pub(super) fn new(available_width: f32, scale: f32, gap: f32, slots: usize) -> Self {
        // Count a new column only when another complete card, including four
        // usable buttons and the card margins, fits in the visible width.
        let min_card_width = (4.0 * 90.0 * scale + 3.0 * gap + 28.0).max(410.0 * scale);
        let columns = (((available_width + gap) / (min_card_width + gap)).floor() as usize)
            .clamp(1, slots.max(1));
        let card_width =
            ((available_width - gap * (columns - 1) as f32) / columns as f32).min(560.0 * scale);
        // The card has 12-point side margins; leave extra rounding slack.
        let card_inner_width = (card_width - 28.0).max(0.0).floor();
        let button_width = ((card_inner_width - 3.0 * gap) / 4.0).max(0.0).floor();
        Self {
            columns,
            card_inner_width,
            button_width,
            gap,
        }
    }

    pub(super) fn group_width(self) -> f32 {
        // Frame: two 12-point inner margins and two 1-point strokes.
        self.columns as f32 * (self.card_inner_width + 26.0) + (self.columns - 1) as f32 * self.gap
    }
}

#[derive(Clone, Copy)]
pub(super) struct SettingsGridLayout {
    pub(super) two_columns: bool,
    pub(super) column_width: f32,
    pub(super) label_width: f32,
    pub(super) control_width: f32,
    pub(super) choice_width: f32,
    pub(super) row_height: f32,
    pub(super) control_gap: f32,
    pub(super) row_gap: f32,
    pub(super) gap: f32,
    pub(super) scale: f32,
}

impl SettingsGridLayout {
    pub(super) fn calculate(
        ui: &egui::Ui,
        content_width: f32,
        metrics: UiMetrics,
        language: Language,
    ) -> Self {
        let colors = palette(ui);
        let gap = (18.0 * metrics.ui_scale).round_ui();
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(
                    text.to_owned(),
                    FontId::proportional(metrics.body_font),
                    colors.text,
                )
                .size()
                .x
        };
        let label_width = [
            language.tr("Device-linked Output Selection", "设备联动输出选择"),
            language.tr("Show Output Delay Indicator", "显示输出延迟指示"),
            language.tr("Connection progress", "连接进度"),
            language.tr("Last connection error", "最近连接错误"),
        ]
        .into_iter()
        .map(measure)
        .fold(0.0, f32::max)
        .min(220.0 * metrics.ui_scale)
        .ceil();
        let button_padding = 2.0 * ui.spacing().button_padding.x + 4.0;
        let choice_width = [
            "English",
            "简体中文",
            language.tr("Parametric", "参数"),
            language.tr("Snapshot", "快照"),
        ]
        .into_iter()
        .map(measure)
        .fold(STATE_BUTTON_MIN_WIDTH, f32::max)
            + button_padding;
        let choice_width = choice_width.ceil();
        let control_gap = metrics.spacing;
        let control_width = (2.0 * choice_width + control_gap).max(220.0 * metrics.ui_scale);
        // Reserve room for two preference choices, labels (long labels may wrap),
        // the card's 16-point padding and one-point border, and the row gap.
        let min_column_width = label_width + control_width + 34.0 + control_gap;
        let two_columns = content_width >= 2.0 * min_column_width + gap;
        let column_width = if two_columns {
            ((content_width - gap) / 2.0).floor()
        } else {
            content_width
        };
        Self {
            two_columns,
            column_width,
            label_width,
            control_width,
            choice_width,
            row_height: metrics.control_height,
            control_gap,
            // Room between form rows, so two stacked highlighted controls
            // (English over Dark) never read as one block.
            row_gap: (12.0 * metrics.ui_scale).round_ui(),
            gap,
            scale: metrics.ui_scale,
        }
    }
}
