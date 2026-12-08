//! Design tokens from docs/DESIGN.md. Views read colors and sizes only from here.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Theme, Visuals,
};

pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 16.0;
    pub const LG: f32 = 24.0;
}

pub mod radius {
    pub const SM: u8 = 4;
    pub const MD: u8 = 8;
    pub const LG: u8 = 12;
}

pub mod size {
    pub const SIDEBAR_DEFAULT: f32 = 280.0;
    pub const SIDEBAR_MIN: f32 = 220.0;
    pub const SIDEBAR_MAX: f32 = 400.0;
    pub const TOP_BAR: f32 = 48.0;
    pub const STATUS_BAR: f32 = 28.0;
    pub const WINDOW_MIN: [f32; 2] = [960.0, 600.0];
    pub const WINDOW_DEFAULT: [f32; 2] = [1280.0, 800.0];
    pub const AVATAR_SM: f32 = 36.0;
    pub const AVATAR_LG: f32 = 64.0;
    pub const ICON_ROW: f32 = 40.0;
    pub const PROGRESS_H: f32 = 6.0;
    pub const PILL_H: f32 = 28.0;
    pub const TAB_H: f32 = 32.0;
    pub const FIELD_H: f32 = 28.0;
    /// Room for the search icon and the clear button around a search field's text.
    /// Search icon + gap + clear button + gap + frame stroke, always reserved so the
    /// field never changes width when the clear button appears.
    pub const FIELD_ICONS_W: f32 = 68.0;
    pub const FIELD_TEXT_MIN_W: f32 = 60.0;
    pub const SEARCH_MAX_W: f32 = 320.0;
    pub const TOGGLE: [f32; 2] = [40.0, 22.0];
    pub const EMPTY_TEXT_W: f32 = 420.0;
    pub const TOAST_W: f32 = 380.0;
    pub const PENDING_BAR_H: f32 = 60.0;
    /// Workspace width below which toolbars and the header stack into rows.
    pub const COMPACT_W: f32 = 820.0;
}

pub mod font {
    pub const HEADLINE_LG: f32 = 22.0;
    pub const HEADLINE_MD: f32 = 17.0;
    pub const BODY_MD: f32 = 14.0;
    pub const BODY_SM: f32 = 12.5;
    pub const LABEL_MD: f32 = 13.0;
    pub const ICON_LG: f32 = 40.0;
    pub const ICON_MD: f32 = 18.0;
    pub const ICON_LG_UI: f32 = 22.0;
    pub const ICON_BRAND: f32 = 20.0;
}

/// Semantic colors for one theme.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub primary: Color32,
    pub primary_hover: Color32,
    pub on_primary: Color32,
    pub error_hover: Color32,
    pub on_error: Color32,
    pub neutral: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub surface_sunken: Color32,
    pub on_surface: Color32,
    pub on_surface_muted: Color32,
    pub border: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const LIGHT: Palette = Palette {
    primary: hex(0x2A63D4),
    primary_hover: hex(0x1F54B8),
    on_primary: hex(0xFFFFFF),
    error_hover: hex(0xA02520),
    on_error: hex(0xFFFFFF),
    neutral: hex(0x6B7585),
    surface: hex(0xF6F7F9),
    surface_raised: hex(0xFFFFFF),
    surface_sunken: hex(0xECEEF2),
    on_surface: hex(0x141A23),
    on_surface_muted: hex(0x525C6B),
    border: hex(0xD5DAE1),
    success: hex(0x1A7A43),
    warning: hex(0x945700),
    error: hex(0xC4312B),
};

pub const DARK: Palette = Palette {
    primary: hex(0x5A8DF5),
    primary_hover: hex(0x7BA4F7),
    on_primary: hex(0x0D1015),
    error_hover: hex(0xF4908B),
    on_error: hex(0x0D1015),
    neutral: hex(0x6B7585),
    surface: hex(0x12161C),
    surface_raised: hex(0x1A1F27),
    surface_sunken: hex(0x0D1015),
    on_surface: hex(0xE7EBF0),
    on_surface_muted: hex(0x9AA4B2),
    border: hex(0x2A313C),
    success: hex(0x4CC37E),
    warning: hex(0xF0B145),
    error: hex(0xF0716B),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    palette_of(ctx.theme())
}

pub fn palette_of(theme: Theme) -> Palette {
    match theme {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

/// Muted fill for avatars and badges, derived from a status or accent color.
pub fn tint(color: Color32, theme_dark: bool) -> Color32 {
    let alpha = if theme_dark { 46 } else { 30 };
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Selected-row fill: a light primary tint, so muted text on it keeps 4.5:1.
pub fn selection_fill(p: Palette, dark: bool) -> Color32 {
    tint(p.primary, dark)
}

fn visuals_for(p: Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let r_md = CornerRadius::same(radius::MD);
    v.override_text_color = Some(p.on_surface);
    v.weak_text_color = Some(p.on_surface_muted);
    v.panel_fill = p.surface;
    v.window_fill = p.surface_raised;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(radius::LG);
    v.menu_corner_radius = r_md;
    v.extreme_bg_color = p.surface_sunken;
    v.text_edit_bg_color = Some(p.surface_sunken);
    v.faint_bg_color = p.surface_sunken;
    v.hyperlink_color = p.primary;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;
    v.selection.bg_fill = selection_fill(p, dark);
    v.selection.stroke = Stroke::new(1.0, p.primary);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface_raised;
    w.noninteractive.weak_bg_fill = p.surface_raised;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.on_surface);
    w.noninteractive.corner_radius = r_md;

    for (state, fill) in [
        (&mut w.inactive, p.surface_raised),
        (&mut w.hovered, p.surface_sunken),
        (&mut w.active, p.surface_sunken),
        (&mut w.open, p.surface_sunken),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke = Stroke::new(1.0, p.on_surface);
        state.corner_radius = r_md;
    }
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.hovered.bg_stroke = Stroke::new(1.0, p.neutral);
    w.active.bg_stroke = Stroke::new(1.5, p.primary);
    w.open.bg_stroke = Stroke::new(1.0, p.primary);
    v
}

pub fn install(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Light, visuals_for(LIGHT, false));
    ctx.set_visuals_of(Theme::Dark, visuals_for(DARK, true));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(font::HEADLINE_LG, FontFamily::Proportional),
            ),
            (
                TextStyle::Name("headline-md".into()),
                FontId::new(font::HEADLINE_MD, FontFamily::Proportional),
            ),
            (
                TextStyle::Body,
                FontId::new(font::BODY_MD, FontFamily::Proportional),
            ),
            (
                TextStyle::Button,
                FontId::new(font::LABEL_MD, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(font::BODY_SM, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(font::BODY_SM, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(space::SM, space::SM);
        style.spacing.button_padding = egui::vec2(space::SM + 2.0, space::XS + 1.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.window_margin = Margin::same(space::MD as i8);
        style.spacing.menu_margin = Margin::same(space::SM as i8);
    });
}

#[cfg(test)]
/// WCAG 2.x relative luminance contrast ratio between two opaque colors.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn lum(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AA_TEXT: f32 = 4.5;
    const AA_UI: f32 = 3.0;

    fn check(p: Palette, name: &str, dark: bool) {
        for bg in [p.surface, p.surface_raised, p.surface_sunken] {
            for (fg, label, min) in [
                (p.on_surface, "on_surface", AA_TEXT),
                (p.on_surface_muted, "on_surface_muted", AA_TEXT),
                (p.success, "success", AA_TEXT),
                (p.warning, "warning", AA_TEXT),
                (p.error, "error", AA_TEXT),
                (p.primary, "primary", AA_TEXT),
            ] {
                let r = contrast_ratio(fg, bg);
                assert!(r >= min, "{name}: {label} on {bg:?} is {r:.2}, needs {min}");
            }
        }
        for (fg, bg, label) in [
            (p.on_primary, p.primary, "on_primary on primary"),
            (p.on_primary, p.primary_hover, "on_primary on primary_hover"),
            (p.on_error, p.error, "on_error on error"),
            (p.on_error, p.error_hover, "on_error on error_hover"),
        ] {
            let r = contrast_ratio(fg, bg);
            assert!(r >= AA_TEXT, "{name}: {label} is {r:.2}");
        }
        // Text on selected table rows (selection tint blended over each surface).
        for bg in [p.surface, p.surface_raised, p.surface_sunken] {
            let sel = blend(selection_fill(p, dark), bg);
            for (fg, label) in [(p.on_surface, "on_surface"), (p.on_surface_muted, "muted")] {
                let r = contrast_ratio(fg, sel);
                assert!(r >= AA_TEXT, "{name}: {label} on selected row is {r:.2}");
            }
        }
        let _ = AA_UI;
    }

    /// Source-over blend of an unmultiplied RGBA color onto an opaque background.
    fn blend(fg: Color32, bg: Color32) -> Color32 {
        let [r, g, b, a] = fg.to_srgba_unmultiplied();
        let a = a as f32 / 255.0;
        let mix = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
        Color32::from_rgb(mix(r, bg.r()), mix(g, bg.g()), mix(b, bg.b()))
    }

    #[test]
    fn light_palette_meets_wcag_aa() {
        check(LIGHT, "light", false);
    }

    #[test]
    fn dark_palette_meets_wcag_aa() {
        check(DARK, "dark", true);
    }
}
