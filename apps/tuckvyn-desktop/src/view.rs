//! Appearance helpers for F-13: theme tri-state (dark / light / follow system)
//! and high-DPI readiness (contrast, CJK font fallback, system text scale).
//!
//! CPUI already follows the display scale factor (125/150/200%) for every
//! logical pixel and for text; the desktop app only has to avoid raw pixel
//! math that bypasses the scale. The helpers here produce the CPUI values from
//! the persisted preferences so `main.rs` (startup) and `app.rs` (live switch)
//! agree on one definition.

use cpui::{Appearance, BaseColor, Color, FontSet, FontSpec, Locale, TextScale, Theme};

use crate::prefs::{LocaleChoice, Prefs, ThemeMode};

/// Primary interface font. Missing fonts are skipped by CPUI without error.
pub const UI_FONT: &str = "Segoe UI";
/// Monospaced interface font (log preview, paths).
pub const MONO_FONT: &str = "Consolas";
/// Simplified-Chinese UI fallback chain appended after the Latin interface
/// font, so CJK characters render through YaHei instead of a last-resort
/// system fallback.
pub const CJK_UI_FONTS: [&str; 3] = ["Microsoft YaHei UI", "Microsoft YaHei", "SimSun"];
/// Simplified-Chinese fallback chain for monospaced text.
pub const CJK_MONO_FONTS: [&str; 2] = ["NSimSun", "SimSun"];

/// Brand accent (Tailwind blue-600). CPUI derives hover/active/ring/selection
/// states and a readable foreground from this single accent color.
pub const ACCENT: u32 = 0x2563eb;
/// Base neutral family. Slate gives a cooler, lower-chroma gray than the
/// default Zinc and pairs with blue accents.
pub const BASE_COLOR: BaseColor = BaseColor::Slate;
/// Corner radius for controls (logical pixels). CPUI scales the small/large
/// radii from this anchor so nested surfaces stay proportional.
pub const CONTROL_RADIUS: f32 = 8.0;

/// CPUI appearance for a persisted theme mode. `System` lets CPUI follow the
/// OS light/dark setting (including live `system_appearance_changed` events);
/// `Light` and `Dark` pin the theme regardless of the OS setting.
pub fn appearance(mode: ThemeMode) -> Appearance {
    mode.to_appearance()
}

/// CPUI locale for a persisted locale choice.
pub fn locale(choice: LocaleChoice) -> Locale {
    match choice {
        LocaleChoice::ZhCn => Locale::zh_cn(),
        LocaleChoice::En => Locale::en(),
    }
}

/// Text scale: follow the OS text-size setting (default of CPUI).
pub fn text_scale() -> TextScale {
    TextScale::System
}

/// Interface font chain for `choice`.
pub fn ui_fonts(choice: LocaleChoice) -> Vec<FontSpec> {
    let mut fonts = vec![FontSpec::Name(UI_FONT.to_string())];
    if choice == LocaleChoice::ZhCn {
        fonts.extend(
            CJK_UI_FONTS
                .iter()
                .map(|name| FontSpec::Name((*name).to_string())),
        );
    }
    fonts
}

/// Monospaced font chain for `choice`.
pub fn mono_fonts(choice: LocaleChoice) -> Vec<FontSpec> {
    let mut fonts = vec![FontSpec::Name(MONO_FONT.to_string())];
    if choice == LocaleChoice::ZhCn {
        fonts.extend(
            CJK_MONO_FONTS
                .iter()
                .map(|name| FontSpec::Name((*name).to_string())),
        );
    }
    fonts
}

/// Font set for the persisted preferences: Latin interface/mono fonts with a
/// Simplified-Chinese fallback chain and the CJK language tag CPUI uses to pick
/// Han-unification glyph forms (Simplified Chinese when the UI is `zh-CN`).
pub fn font_set(prefs: &Prefs) -> FontSet {
    let mut fonts = FontSet::default();
    fonts.ui = ui_fonts(prefs.locale);
    fonts.mono = mono_fonts(prefs.locale);
    fonts.cjk_language = match prefs.locale {
        LocaleChoice::ZhCn => Some("zh-CN".to_string()),
        LocaleChoice::En => None,
    };
    fonts
}

/// The light/dark theme pair. CPUI's built-in themes guarantee readable text
/// contrast (it derives readable foregrounds when a custom base color is set);
/// the desktop app only tunes the neutral family, brand accent and corner
/// radius on top of them instead of hard-coding its own colors.
pub fn themes() -> (Theme, Theme) {
    let tune = |base: Theme| {
        base.with_base_color(BASE_COLOR)
            .with_accent(Color::hex(ACCENT))
            .with_radius(CONTROL_RADIUS)
    };
    (tune(Theme::light()), tune(Theme::dark()))
}

/// Relative luminance of an sRGB color (WCAG 2.x), used by the contrast tests.
#[cfg(test)]
pub fn relative_luminance(color: cpui::Color) -> f32 {
    fn channel(value: f32) -> f32 {
        let value = value.clamp(0.0, 1.0);
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// WCAG contrast ratio between two opaque colors (1.0 – 21.0).
#[cfg(test)]
pub fn contrast_ratio(a: cpui::Color, b: cpui::Color) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_maps_to_cpui_appearance() {
        assert_eq!(appearance(ThemeMode::System), Appearance::System);
        assert_eq!(appearance(ThemeMode::Light), Appearance::Light);
        assert_eq!(appearance(ThemeMode::Dark), Appearance::Dark);
    }

    #[test]
    fn locale_choice_maps_to_cpui_locale() {
        assert_eq!(locale(LocaleChoice::ZhCn), Locale::zh_cn());
        assert_eq!(locale(LocaleChoice::En), Locale::en());
        // CPUI locales are translation tables; the confirm button shows which one was picked.
        assert_eq!(locale(LocaleChoice::ZhCn).ok, "确定");
        assert_eq!(locale(LocaleChoice::En).ok, "OK");
        assert_eq!(locale(LocaleChoice::ZhCn).cancel, "取消");
        assert_eq!(locale(LocaleChoice::En).cancel, "Cancel");
        assert_eq!(text_scale(), TextScale::System);
    }

    #[test]
    fn chinese_ui_gets_cjk_fallbacks_and_language_tag() {
        let prefs = Prefs {
            locale: LocaleChoice::ZhCn,
            ..Prefs::default()
        };
        let fonts = font_set(&prefs);
        let names: Vec<String> = fonts
            .ui
            .iter()
            .map(|spec| match spec {
                FontSpec::Name(name) => name.clone(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(names.first().map(String::as_str), Some(UI_FONT));
        for cjk in CJK_UI_FONTS {
            assert!(
                names.iter().any(|name| name == cjk),
                "missing fallback {cjk}: {names:?}"
            );
        }
        assert_eq!(fonts.cjk_language.as_deref(), Some("zh-CN"));
        assert!(!fonts.mono.is_empty());
    }

    #[test]
    fn english_ui_keeps_latin_fonts_without_cjk_tag() {
        let prefs = Prefs {
            locale: LocaleChoice::En,
            ..Prefs::default()
        };
        let fonts = font_set(&prefs);
        assert_eq!(fonts.ui.len(), 1);
        assert_eq!(fonts.mono.len(), 1);
        assert_eq!(fonts.cjk_language, None);
    }

    #[test]
    fn light_and_dark_themes_keep_readable_text_contrast() {
        let (light, dark) = themes();
        assert!(!light.is_dark());
        assert!(dark.is_dark());
        for (name, theme) in [("light", light), ("dark", dark)] {
            let pairs = [
                ("foreground/background", theme.foreground, theme.background),
                ("foreground/surface", theme.foreground, theme.surface),
                (
                    "muted_foreground/background",
                    theme.muted_foreground,
                    theme.background,
                ),
                (
                    "muted_foreground/surface",
                    theme.muted_foreground,
                    theme.surface,
                ),
                (
                    "accent_foreground/accent",
                    theme.accent_foreground,
                    theme.accent,
                ),
                (
                    "secondary_foreground/secondary",
                    theme.secondary_foreground,
                    theme.secondary,
                ),
                (
                    "tooltip_foreground/tooltip",
                    theme.tooltip_foreground,
                    theme.tooltip,
                ),
            ];
            for (label, fg, bg) in pairs {
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{name} {label}: contrast {ratio:.2} below WCAG AA 4.5:1"
                );
            }
            // Theme colors must be opaque: no hard-coded translucent surfaces.
            for (label, color) in [
                ("background", theme.background),
                ("foreground", theme.foreground),
                ("border", theme.border),
                ("accent", theme.accent),
            ] {
                assert_eq!(color.a, 1.0, "{name} {label} must be opaque");
            }
        }
        // Dark theme really is darker than the light theme.
        assert!(relative_luminance(dark.background) < relative_luminance(light.background));
    }

    #[test]
    fn brand_tokens_are_applied_to_both_themes() {
        let (light, dark) = themes();
        for (name, theme) in [("light", light), ("dark", dark)] {
            assert_eq!(theme.accent, Color::hex(ACCENT), "{name} accent");
            assert!(
                (theme.radius - CONTROL_RADIUS).abs() < f32::EPSILON,
                "{name} radius"
            );
        }
        // Slate neutrals are recognizably bluer than the default Zinc family.
        let (default_light, _) = (Theme::light(), Theme::dark());
        assert_ne!(light.muted, default_light.muted);
    }

    #[test]
    fn contrast_ratio_matches_wcag_reference_values() {
        let white = cpui::Color::hex(0xFF_FF_FF);
        let black = cpui::Color::hex(0x00_00_00);
        assert!((contrast_ratio(white, black) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(white, white) - 1.0).abs() < 0.001);
    }
}
