use crate::metrics::UiMetrics;
use eframe::egui::emath::GuiRounding as _;
use eframe::egui::{self, Color32, FontId, Stroke, Vec2};
use flow8_model::MixDestination;

/// Every color the app paints, by role, for one theme. Controls take their
/// state colors from the five accents only; bus identity colors (monitor
/// green, FX purple) stay on labels and headings. Read the palette from the
/// current Ui, never from global mutable state.
#[derive(Clone, Copy)]
pub(super) struct ThemePalette {
    // Surfaces
    pub(super) bg: Color32,
    pub(super) surface: Color32,
    pub(super) surface_alt: Color32,
    pub(super) toolbar_surface: Color32,
    pub(super) graph_surface: Color32,
    pub(super) master_surface: Color32,
    pub(super) stage_surface: Color32,
    pub(super) stage_selected_surface: Color32,
    pub(super) meter_surface: Color32,
    pub(super) menu_shadow: Color32,
    // Lines and reference marks
    pub(super) border: Color32,
    pub(super) mixer_divider: Color32,
    pub(super) stage_ring: Color32,
    /// Reference dots and canvas edge of the Layout-mode stage.
    pub(super) stage_grid: Color32,
    // Text
    pub(super) text: Color32,
    pub(super) secondary: Color32,
    // Control faces
    pub(super) control_surface: Color32,
    pub(super) control_border: Color32,
    pub(super) control_hover_surface: Color32,
    pub(super) control_hover_border: Color32,
    pub(super) control_active_surface: Color32,
    pub(super) control_open_surface: Color32,
    pub(super) control_track: Color32,
    pub(super) control_thumb: Color32,
    pub(super) control_thumb_border: Color32,
    /// Trough behind a segmented control; the selected segment sits inside it.
    pub(super) segment_trough: Color32,
    /// The one accent for selection, focus and primary actions.
    pub(super) accent: Color32,
    /// 48 V, Mute, clipping, errors; light enough to read as text.
    pub(super) danger: Color32,
    /// The saturated red of a danger switch that is on, white on top.
    pub(super) danger_fill: Color32,
    /// Solo, Low Cut, and a session still working.
    pub(super) attention: Color32,
    /// Ok: a free snapshot slot, a healthy meter. Also the identity color
    /// of the monitor buses; readable as text in both themes.
    pub(super) ok: Color32,
    /// The vivid green of the ready dot; not used for text.
    pub(super) status_ok: Color32,
    /// Identity color of the FX buses.
    pub(super) fx: Color32,
    pub(super) active_badge_text: Color32,
    pub(super) active_badge_surface: Color32,
}

const DARK: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(17, 19, 23),
    surface: Color32::from_rgb(24, 27, 32),
    surface_alt: Color32::from_rgb(27, 30, 36),
    toolbar_surface: Color32::from_rgb(20, 23, 27),
    graph_surface: Color32::from_rgb(13, 15, 18),
    master_surface: Color32::from_rgb(29, 35, 45),
    stage_surface: Color32::from_rgb(14, 16, 19),
    stage_selected_surface: Color32::from_rgb(36, 37, 42),
    meter_surface: Color32::from_rgb(12, 14, 17),
    menu_shadow: Color32::from_black_alpha(160),
    border: Color32::from_rgb(43, 47, 54),
    mixer_divider: Color32::from_rgb(78, 88, 103),
    stage_ring: Color32::from_rgb(50, 55, 63),
    stage_grid: Color32::from_rgb(30, 33, 39),
    text: Color32::from_rgb(230, 233, 238),
    secondary: Color32::from_rgb(142, 150, 162),
    control_surface: Color32::from_rgb(37, 41, 48),
    control_border: Color32::from_rgb(53, 58, 67),
    control_hover_surface: Color32::from_rgb(55, 62, 73),
    control_hover_border: Color32::from_rgb(130, 145, 164),
    control_active_surface: Color32::from_rgb(72, 79, 91),
    control_open_surface: Color32::from_rgb(49, 55, 65),
    control_track: Color32::from_rgb(52, 57, 67),
    control_thumb: Color32::from_rgb(215, 220, 227),
    control_thumb_border: Color32::from_rgb(90, 96, 105),
    segment_trough: Color32::from_rgb(13, 15, 18),
    accent: Color32::from_rgb(79, 146, 232),
    danger: Color32::from_rgb(235, 90, 99),
    danger_fill: Color32::from_rgb(220, 38, 38),
    attention: Color32::from_rgb(242, 201, 76),
    ok: Color32::from_rgb(85, 185, 121),
    status_ok: Color32::from_rgb(85, 185, 121),
    fx: Color32::from_rgb(163, 114, 222),
    active_badge_text: Color32::from_rgb(200, 240, 213),
    active_badge_surface: Color32::from_rgb(27, 48, 35),
};

const LIGHT: ThemePalette = ThemePalette {
    bg: Color32::from_rgb(233, 234, 231),
    surface: Color32::from_rgb(249, 249, 247),
    surface_alt: Color32::from_rgb(239, 241, 238),
    toolbar_surface: Color32::from_rgb(242, 244, 241),
    graph_surface: Color32::from_rgb(239, 242, 239),
    master_surface: Color32::from_rgb(232, 238, 240),
    stage_surface: Color32::from_rgb(225, 230, 225),
    stage_selected_surface: Color32::from_rgb(219, 228, 240),
    meter_surface: Color32::from_rgb(215, 223, 218),
    menu_shadow: Color32::from_black_alpha(48),
    border: Color32::from_rgb(208, 213, 211),
    mixer_divider: Color32::from_rgb(196, 206, 204),
    stage_ring: Color32::from_rgb(193, 205, 199),
    stage_grid: Color32::from_rgb(207, 213, 208),
    text: Color32::from_rgb(52, 61, 67),
    secondary: Color32::from_rgb(99, 110, 117),
    control_surface: Color32::from_rgb(232, 236, 233),
    control_border: Color32::from_rgb(195, 203, 201),
    control_hover_surface: Color32::from_rgb(222, 230, 229),
    control_hover_border: Color32::from_rgb(154, 173, 179),
    control_active_surface: Color32::from_rgb(213, 225, 228),
    control_open_surface: Color32::from_rgb(225, 232, 231),
    control_track: Color32::from_rgb(139, 154, 158),
    control_thumb: Color32::from_rgb(252, 252, 249),
    control_thumb_border: Color32::from_rgb(155, 170, 173),
    segment_trough: Color32::from_rgb(221, 227, 224),
    accent: Color32::from_rgb(37, 99, 235),
    danger: Color32::from_rgb(220, 38, 38),
    danger_fill: Color32::from_rgb(220, 38, 38),
    attention: Color32::from_rgb(245, 158, 11),
    ok: Color32::from_rgb(67, 119, 90),
    status_ok: Color32::from_rgb(22, 163, 74),
    fx: Color32::from_rgb(119, 98, 143),
    active_badge_text: Color32::from_rgb(62, 110, 82),
    active_badge_surface: Color32::from_rgb(221, 234, 224),
};

pub(super) fn theme_palette(dark: bool) -> ThemePalette {
    if dark { DARK } else { LIGHT }
}

pub(super) fn palette(ui: &egui::Ui) -> ThemePalette {
    theme_palette(ui.visuals().dark_mode)
}

/// Identity color of a mix bus, for labels, headings and matrix columns.
pub(super) fn bus_color(ui: &egui::Ui, destination: MixDestination) -> Color32 {
    let colors = palette(ui);
    match destination {
        MixDestination::Main => colors.accent,
        MixDestination::Monitor1 | MixDestination::Monitor2 => colors.ok,
        MixDestination::Fx1 | MixDestination::Fx2 => colors.fx,
    }
}

/// `color` at `factor` strength over `background`, as an opaque color.
/// `Color32::gamma_multiply` keeps alpha and so only tints whatever happens
/// to be behind it; contrast guarantees need the composited color.
pub(super) fn tint(color: Color32, background: Color32, factor: f32) -> Color32 {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * factor).round() as u8;
    Color32::from_rgb(
        mix(background.r(), color.r()),
        mix(background.g(), color.g()),
        mix(background.b(), color.b()),
    )
}

/// Text, fill and stroke of a state button for the current theme.
///
/// In the light theme a selected control is the saturated accent itself, so
/// it never reads as a tint: blue and red take white text, amber the dark
/// text. In the dark theme blue and amber are dimmed toward the background
/// (amber brightened step by step until its dark text passes AA); red stays
/// saturated in both themes, white on top.
pub(super) fn state_style(
    colors: ThemePalette,
    dark: bool,
    selected: bool,
    accent: Color32,
) -> (Color32, Color32, Stroke) {
    if !selected {
        return (
            colors.text,
            colors.control_surface,
            Stroke::new(1.0, colors.control_border),
        );
    }
    let dark_text = theme_palette(false).text;
    let best_text = |fill: Color32| {
        [Color32::WHITE, dark_text]
            .into_iter()
            .max_by(|a, b| contrast(fill, *a).total_cmp(&contrast(fill, *b)))
            .unwrap_or(colors.text)
    };
    // Fills to try in order of preference; the first whose best text passes
    // AA wins, else the last one.
    let mut fills = [accent; 3];
    let count = if dark && accent != colors.danger_fill {
        fills = [
            tint(accent, colors.bg, 0.72),
            tint(accent, colors.bg, 0.85),
            accent,
        ];
        3
    } else {
        1
    };
    let (fill, text) = fills[..count]
        .iter()
        .copied()
        .find_map(|fill| {
            let text = best_text(fill);
            (contrast(text, fill) >= 4.5).then_some((fill, text))
        })
        .unwrap_or_else(|| {
            let fill = fills[count - 1];
            (fill, best_text(fill))
        });
    let stroke = Stroke::new(1.0, accent);
    (text, fill, stroke)
}

/// Text and fill of a view or bus tab: quiet text until selected, then the
/// accent, saturated with white text in the light theme, on a tint of the
/// toolbar in the dark one.
pub(super) fn tab_style(colors: ThemePalette, dark: bool, selected: bool) -> (Color32, Color32) {
    if !selected {
        return (colors.secondary, Color32::TRANSPARENT);
    }
    if !dark {
        return (Color32::WHITE, colors.accent);
    }
    // As light a tint of the toolbar as the accent text needs to pass AA.
    let fill = [0.17_f32, 0.14, 0.10]
        .into_iter()
        .map(|factor| tint(colors.accent, colors.toolbar_surface, factor))
        .find(|fill| contrast(colors.accent, *fill) >= 4.5)
        .unwrap_or_else(|| tint(colors.accent, colors.toolbar_surface, 0.10));
    (colors.accent, fill)
}

/// The accent pulled a third of the way toward the text color: far enough
/// to read as a label on a control face, still unmistakably the accent.
pub(super) fn accent_text(colors: ThemePalette) -> Color32 {
    tint(colors.accent, colors.text, 0.35)
}

/// Card title in the routing style: a 3-point strip of the section's color,
/// then the title in the neutral text color.
pub(super) fn card_title(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 14.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 1.0, color);
        ui.label(egui::RichText::new(text).strong().color(palette(ui).text))
    })
    .inner
}

/// WCAG contrast ratio of two opaque colors.
pub(super) fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |c: Color32| {
        let channel = |v: u8| {
            let s = f32::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Scroll bar handle grays for both themes: quiet at rest, brighter only
/// while the bar is hovered or dragged.
pub(super) const SCROLL_HANDLE_REST: Color32 = Color32::from_gray(112);
pub(super) const SCROLL_HANDLE_HOVER: Color32 = Color32::from_gray(150);
pub(super) const SCROLL_HANDLE_DRAG: Color32 = Color32::from_gray(190);

pub(super) fn card_frame(ui: &egui::Ui) -> egui::Frame {
    let colors = palette(ui);
    egui::Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(8)
        .inner_margin(12)
}

pub(super) fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_frame(ui).show(ui, add).inner
}

/// `ui.add_enabled_ui(enabled, add)` without a second fade. egui multiplies
/// the disabled alpha of a child by its parent's, so a control that is off
/// inside an already disabled section would dim to a quarter and no longer
/// match its neighbours; the child inherits the parent's disabled state.
pub(super) fn add_enabled_ui_once<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    if enabled || !ui.is_enabled() {
        ui.scope(add)
    } else {
        ui.add_enabled_ui(false, add)
    }
}

pub(super) fn configure_style(context: &egui::Context, metrics: UiMetrics) {
    // Install both styles without resetting the user's choice when resizing.
    for (theme, colors) in [
        (egui::Theme::Dark, theme_palette(true)),
        (egui::Theme::Light, theme_palette(false)),
    ] {
        let mut style = (*context.style_of(theme)).clone();
        style.text_styles.insert(
            egui::TextStyle::Heading,
            FontId::proportional(metrics.heading_font),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            FontId::proportional(metrics.body_font),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            FontId::proportional(metrics.button_font),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            FontId::proportional(metrics.small_font),
        );
        style.visuals = match theme {
            egui::Theme::Dark => egui::Visuals::dark(),
            egui::Theme::Light => egui::Visuals::light(),
        };
        style.visuals.panel_fill = colors.bg;
        style.visuals.window_fill = colors.surface;
        style.visuals.widgets.inactive.bg_fill = colors.control_surface;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, colors.control_border);
        style.visuals.widgets.hovered.bg_fill = colors.control_hover_surface;
        // egui includes this stroke width in Button layout on the next frame.
        // Keep it constant so hover/focus cannot move neighboring top-bar buttons.
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, colors.control_hover_border);
        let interactive_text = match theme {
            egui::Theme::Dark => Color32::WHITE,
            egui::Theme::Light => colors.text,
        };
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, interactive_text);
        style.visuals.widgets.active.bg_fill = colors.control_active_surface;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, colors.accent);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.5, interactive_text);
        style.visuals.widgets.open.bg_fill = colors.control_open_surface;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, colors.text);
        // Text selection and selected widgets: a translucent tint under light
        // text in the dark theme, the saturated accent under white in the
        // light one, like every selected control.
        style.visuals.selection.bg_fill = match theme {
            egui::Theme::Dark => colors.accent.gamma_multiply(0.55),
            egui::Theme::Light => colors.accent,
        };
        style.visuals.selection.stroke = Stroke::new(1.5, Color32::WHITE);
        if theme == egui::Theme::Light {
            // Offline sections can contain another disabled control group. The
            // default 0.5 compounds to 0.25 and makes labels nearly disappear.
            // Keep disabled content readable; interaction remains disabled.
            style.visuals.disabled_alpha = 0.86;
            style.visuals.weak_text_color = Some(colors.secondary);
            style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, colors.text);
            style.visuals.widgets.inactive.weak_bg_fill = colors.control_surface;
            style.visuals.widgets.hovered.weak_bg_fill = colors.control_hover_surface;
            style.visuals.widgets.active.weak_bg_fill = colors.control_active_surface;
            style.visuals.widgets.open.weak_bg_fill = colors.control_open_surface;
            style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.border);
            style.visuals.window_stroke = Stroke::new(1.0, colors.border);
        }
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        style.spacing.item_spacing = Vec2::splat(metrics.spacing);
        style.spacing.button_padding =
            Vec2::new(12.0 * metrics.ui_scale, 7.0 * metrics.ui_scale).round_ui();
        style.spacing.interact_size.y = metrics.control_height;
        style.animation_time = 0.14;
        context.set_style_of(theme, style);
    }
}

pub(super) fn section_heading(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.label(
        egui::RichText::new(text)
            .text_style(egui::TextStyle::Body)
            .strong()
            .color(color),
    )
}
