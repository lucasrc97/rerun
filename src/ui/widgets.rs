//! Shared components from docs/DESIGN.md "Components".

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Response, RichText, Sense, Stroke,
    TextStyle, Ui, Vec2, WidgetText,
};
use egui_phosphor::regular as icon;

use crate::model::Game;
use crate::theme::{self, Palette, font, radius, size, space};

pub fn pal(ui: &Ui) -> Palette {
    theme::palette(ui.ctx())
}

/// Icon followed by a label, as one text run.
pub fn icon_text(glyph: &str, text: &str) -> String {
    if text.is_empty() {
        glyph.to_owned()
    } else {
        format!("{glyph}  {text}")
    }
}

pub fn headline_md(text: impl Into<String>) -> RichText {
    RichText::new(text).text_style(TextStyle::Name("headline-md".into()))
}

pub fn muted(ui: &Ui, text: impl Into<String>) -> RichText {
    RichText::new(text).color(pal(ui).on_surface_muted)
}

pub fn small_muted(ui: &Ui, text: impl Into<String>) -> RichText {
    RichText::new(text).small().color(pal(ui).on_surface_muted)
}

/// Filled button with a hover color and a visible keyboard focus ring.
fn filled_button(
    ui: &mut Ui,
    text: &str,
    enabled: bool,
    fill: Color32,
    hover: Color32,
    on: Color32,
) -> Response {
    let p = pal(ui);
    let r = ui
        .scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = fill;
            w.hovered.weak_bg_fill = hover;
            w.active.weak_bg_fill = hover;
            w.inactive.bg_stroke = Stroke::NONE;
            w.hovered.bg_stroke = Stroke::NONE;
            w.active.bg_stroke = Stroke::NONE;
            w.noninteractive.weak_bg_fill = p.neutral;
            let button = egui::Button::new(RichText::new(text).color(on).strong())
                .corner_radius(CornerRadius::same(radius::MD));
            ui.add_enabled(enabled, button)
        })
        .inner;
    focus_ring(ui, &r);
    r
}

/// The one main action of a view.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let p = pal(ui);
    filled_button(ui, text, enabled, p.primary, p.primary_hover, p.on_primary)
}

/// A destructive action; the label names the consequence.
pub fn danger_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let p = pal(ui);
    filled_button(ui, text, enabled, p.error, p.error_hover, p.on_error)
}

/// Icon-only button: the name is announced to screen readers and shown as the tooltip.
pub fn icon_button(ui: &mut Ui, glyph: &str, name: &str) -> Response {
    let r = ui.button(glyph);
    let enabled = ui.is_enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    r.on_hover_text(name)
}

/// Small frameless icon button (clear, dismiss, revert) with a name and focus ring.
pub fn icon_button_small(ui: &mut Ui, glyph: &str, name: &str) -> Response {
    let p = pal(ui);
    let r = ui.add(
        egui::Button::new(RichText::new(glyph).color(p.on_surface_muted))
            .frame(true)
            .frame_when_inactive(false),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    r.on_hover_text(name)
}

/// Secondary toolbar button: icon and label, tooltip for the consequence.
pub fn tool_button(ui: &mut Ui, glyph: &str, text: &str, enabled: bool, hint: &str) -> Response {
    let r = ui.add_enabled(enabled, egui::Button::new(icon_text(glyph, text)));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if hint.is_empty() {
        r
    } else {
        r.on_hover_text(hint).on_disabled_hover_text(hint)
    }
}

/// Toolbar button for an action that removes data.
pub fn tool_button_danger(
    ui: &mut Ui,
    glyph: &str,
    text: &str,
    enabled: bool,
    hint: &str,
) -> Response {
    let p = pal(ui);
    let label =
        RichText::new(icon_text(glyph, text)).color(if enabled { p.error } else { p.neutral });
    let r = ui.add_enabled(enabled, egui::Button::new(label));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    r.on_hover_text(hint).on_disabled_hover_text(hint)
}

/// Rounded pill with an icon and a label in a status color.
pub fn status_pill(ui: &mut Ui, glyph: &str, text: &str, color: Color32) -> Response {
    ui.scope(|ui| {
        ui.set_max_height(size::PILL_H);
        pill_frame(ui, glyph, text, color)
    })
    .inner
}

fn pill_frame(ui: &mut Ui, glyph: &str, text: &str, color: Color32) -> Response {
    // Opaque fill keeps the status text at 4.5:1; the border carries the color.
    Frame::new()
        .fill(pal(ui).surface_raised)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::symmetric(space::SM as i8 + 2, space::XS as i8))
        .show(ui, |ui| {
            ui.label(RichText::new(icon_text(glyph, text)).color(color).strong())
        })
        .inner
}

/// Small status badge: icon plus label, never color alone.
pub fn badge(ui: &mut Ui, glyph: &str, text: &str, color: Color32) -> Response {
    Frame::new()
        .fill(pal(ui).surface_raised)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.7)))
        .corner_radius(CornerRadius::same(radius::SM))
        .inner_margin(Margin::symmetric(space::XS as i8 + 2, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(icon_text(glyph, text)).small().color(color))
        })
        .inner
}

/// Thin horizontal progress bar.
pub fn progress(ui: &mut Ui, fraction: f32, color: Color32, width: f32) -> Response {
    let p = pal(ui);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, size::PROGRESS_H), Sense::hover());
    let r = CornerRadius::same((size::PROGRESS_H / 2.0) as u8);
    ui.painter().rect_filled(rect, r, p.surface_sunken);
    ui.painter().rect_stroke(
        rect,
        r,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    if fill.width() > 0.0 {
        ui.painter().rect_filled(fill, r, color);
    }
    response
}

/// Placeholder game art: initials on a tinted square, stable color per game.
pub fn avatar(ui: &mut Ui, game: &Game, side: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let dark = ui.visuals().dark_mode;
    let hsva = egui::ecolor::Hsva::new(game.hue(), 0.45, if dark { 0.40 } else { 0.45 }, 1.0);
    let fill: Color32 = hsva.into();
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius::MD), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        game.initials(),
        egui::FontId::proportional(side * 0.38),
        Color32::WHITE,
    );
    response
}

/// Segmented control. Returns true when the value changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, String)]) -> bool {
    let mut changed = false;
    let p = pal(ui);
    Frame::new()
        .fill(p.surface_sunken)
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Keep reading order left to right even inside a right-to-left row.
            let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
            let ordered: Vec<&(T, String)> = if rtl {
                options.iter().rev().collect()
            } else {
                options.iter().collect()
            };
            ui.horizontal(|ui| {
                for (option, label) in ordered {
                    let selected = *value == *option;
                    let text = if selected {
                        RichText::new(label).strong().color(p.on_surface)
                    } else {
                        RichText::new(label).color(p.on_surface_muted)
                    };
                    let button = egui::Button::new(text)
                        .fill(if selected {
                            p.surface_raised
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(if selected {
                            Stroke::new(1.0, p.border)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(CornerRadius::same(radius::MD - 2));
                    let r = ui.add(button);
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label)
                    });
                    focus_ring(ui, &r);
                    if r.clicked() && !selected {
                        *value = *option;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Narrowest a search field can be.
pub fn search_field_min_w() -> f32 {
    size::FIELD_TEXT_MIN_W + size::FIELD_ICONS_W + 2.0 * space::SM
}

/// Search box with a leading icon. `width` is the whole field, frame included.
/// `focus` requests keyboard focus once.
pub fn search_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    focus: bool,
    clear_name: &str,
) -> Response {
    let p = pal(ui);
    let text_w = (width - size::FIELD_ICONS_W - 2.0 * space::SM).max(size::FIELD_TEXT_MIN_W);
    let inner = Frame::new()
        .fill(p.surface_sunken)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius::SM))
        .inner_margin(Margin::symmetric(space::SM as i8, 0))
        .show(ui, |ui| {
            // One fixed-height row, everything centered on the same line.
            let row = Vec2::new(text_w + size::FIELD_ICONS_W, size::FIELD_H);
            ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_height(size::FIELD_H);
                ui.label(RichText::new(icon::MAGNIFYING_GLASS).color(p.on_surface_muted));
                let edit = egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .align(egui::Align2::LEFT_CENTER)
                    .min_size(Vec2::new(0.0, size::FIELD_H))
                    .desired_width(text_w);
                let r = ui.add(edit);
                if focus {
                    r.request_focus();
                }
                if !text.is_empty() && icon_button_small(ui, icon::X, clear_name).clicked() {
                    text.clear();
                }
                if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    text.clear();
                }
                r
            })
            .inner
        });
    inner.inner
}

/// Centered empty, loading or error state. Returns true when the action was clicked.
pub fn empty_state(
    ui: &mut Ui,
    glyph: &str,
    color: Color32,
    title: &str,
    body: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        let top = ((ui.available_height() - 220.0) / 2.0).max(space::LG);
        ui.add_space(top);
        ui.label(RichText::new(glyph).size(font::ICON_LG).color(color));
        ui.add_space(space::SM);
        ui.label(headline_md(title));
        ui.add_space(space::XS);
        ui.allocate_ui(
            Vec2::new(size::EMPTY_TEXT_W.min(ui.available_width()), 0.0),
            |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.label(muted(ui, body));
                });
            },
        );
        if let Some(action) = action {
            ui.add_space(space::MD);
            clicked = primary_button(ui, action, true).clicked();
        }
    });
    clicked
}

/// Loading spinner with a label, centered.
pub fn loading_state(ui: &mut Ui, text: &str) {
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.add_space(((ui.available_height() - 80.0) / 2.0).max(space::LG));
        ui.add(egui::Spinner::new().size(space::LG + space::SM));
        ui.add_space(space::SM);
        ui.label(muted(ui, text));
    });
}

/// Raised card container.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    Frame::new()
        .fill(p.surface_raised)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(Margin::same(space::MD as i8 - 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A tab header button with an optional count.
pub fn tab(ui: &mut Ui, selected: bool, glyph: &str, text: &str, count: Option<usize>) -> Response {
    let p = pal(ui);
    let label = match count {
        Some(n) => format!("{}  {n}", icon_text(glyph, text)),
        None => icon_text(glyph, text),
    };
    let rich = if selected {
        RichText::new(label).strong().color(p.on_surface)
    } else {
        RichText::new(label).color(p.on_surface_muted)
    };
    let response = ui.add(
        egui::Button::new(rich)
            .frame(false)
            .min_size(Vec2::new(0.0, size::TAB_H)),
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, text));
    focus_ring(ui, &response);
    if selected {
        let r = response.rect;
        let line =
            egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.right_bottom());
        ui.painter()
            .rect_filled(line, CornerRadius::ZERO, p.primary);
    }
    response
}

pub fn label_widget(text: impl Into<WidgetText>) -> egui::Label {
    egui::Label::new(text).truncate()
}

/// On/off switch. `label` names it for screen readers and the tooltip.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let p = pal(ui);
    let desired = Vec2::from(size::TOGGLE);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label)
    });
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let track = if *on { p.primary } else { p.surface_sunken };
    let stroke = if response.has_focus() {
        Stroke::new(2.0, p.primary)
    } else {
        Stroke::new(1.0, if *on { p.primary } else { p.neutral })
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(radius as u8),
        track,
        stroke,
        egui::StrokeKind::Inside,
    );
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob = if *on {
        p.on_primary
    } else {
        p.on_surface_muted
    };
    painter.circle_filled(egui::pos2(x, rect.center().y), radius - 4.0, knob);
    response.on_hover_text(label)
}

/// Draws a focus ring around a custom clickable area when it has keyboard focus.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            CornerRadius::same(radius::MD),
            Stroke::new(2.0, pal(ui).primary),
            egui::StrokeKind::Outside,
        );
    }
}

/// Opens a folder or a `steam://` link with the system handler (Explorer on Windows).
pub fn open_external(target: &str) {
    let program = if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(target).spawn();
}
