//! AETHER design system: pitch-black OLED canvas, obsidian surfaces, 1px
//! borders, and a dynamic accent extracted from the playing cover art.

use iced::border::Radius;
use iced::widget::{button, container, scrollable, slider, text_input, toggler};
pub use iced::Color;
use iced::{Border, Theme};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub const BG: Color = rgb(0, 0, 0);
/// Glass surfaces: translucent fills over the app's accent-tinted gradient
/// backdrop, with hairline white borders — frosted panels, not flat black.
pub const SURFACE: Color = rgba(24, 24, 30, 0.60);
pub const SURFACE_ALT: Color = rgba(40, 40, 48, 0.55);
pub const SURFACE_HOVER: Color = rgba(68, 68, 80, 0.62);
pub const BORDER: Color = rgba(255, 255, 255, 0.10);
pub const GLASS_BORDER: Color = rgba(255, 255, 255, 0.16);
pub const TEXT: Color = rgb(255, 255, 255);
pub const TEXT_DIM: Color = rgb(142, 142, 147);
pub const TEXT_FAINT: Color = rgb(99, 99, 104);
pub const DANGER: Color = rgb(250, 77, 77);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub accent: Color,
    pub accent_dim: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            accent: Color::from_rgb8(210, 210, 215),
            accent_dim: Color::from_rgb8(90, 90, 96),
        }
    }
}

fn shade(c: Color, f: f32) -> Color {
    Color {
        r: c.r * f + 0.012,
        g: c.g * f + 0.012,
        b: c.b * f + 0.016,
        a: 1.0,
    }
}

/// Root backdrop: a near-black diagonal gradient with a whisper of the
/// accent colour (cover art) glowing from the top-left. The translucent
/// glass panels composite over this.
pub fn app_background(palette: Palette) -> iced::Background {
    let grad = iced::gradient::Linear::new(iced::Degrees(135.0))
        .add_stop(0.0, shade(palette.accent, 0.20))
        .add_stop(0.45, shade(palette.accent, 0.07))
        .add_stop(1.0, rgb(3, 3, 6));
    iced::Background::Gradient(grad.into())
}

impl Palette {
    /// Build a palette from the cover's average colour, muted toward grey so
    /// it stays refined on black. `monochrome` forces a pure grey accent.
    pub fn from_cover(avg_rgb: Option<[f32; 3]>, monochrome: bool) -> Palette {
        if monochrome {
            return Palette::default();
        }
        let Some([r, g, b]) = avg_rgb else {
            return Palette::default();
        };
        let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // Muted accent: 55% original colour, 45% grey at the same luminance,
        // with luminance clamped into a tasteful band on black.
        let lum = luminance.clamp(0.32, 0.78);
        let mix = |c: f32| (c * 0.55 + lum * 0.45).clamp(0.0, 1.0);
        let (ar, ag, ab) = (mix(r), mix(g), mix(b));
        Palette {
            accent: Color { r: ar, g: ag, b: ab, a: 1.0 },
            accent_dim: Color {
                r: ar * 0.55,
                g: ag * 0.55,
                b: ab * 0.55,
                a: 1.0,
            },
        }
    }

    pub fn accent_text_on(self) -> Color {
        // Accent is mid-tone by design: black text reads best on it.
        Color::BLACK
    }
}

/// Average colour of an image (downscaled to 24x24). `None` on decode error.
pub fn average_color(bytes: &[u8]) -> Option<[f32; 3]> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.thumbnail(24, 24).to_rgb8();
    let raw = small.as_raw();
    if raw.is_empty() {
        return None;
    }
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    for px in raw.chunks_exact(3) {
        r += u64::from(px[0]);
        g += u64::from(px[1]);
        b += u64::from(px[2]);
    }
    let n = (raw.len() / 3) as u64;
    Some([
        (r / n) as f32 / 255.0,
        (g / n) as f32 / 255.0,
        (b / n) as f32 / 255.0,
    ])
}

pub fn surface_container(radius: f32) -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        text_color: Some(TEXT),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: Radius::new(radius),
        },
        ..Default::default()
    }
}

pub fn alt_container(radius: f32) -> container::Style {
    container::Style {
        background: Some(SURFACE_ALT.into()),
        text_color: Some(TEXT),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: Radius::new(radius),
        },
        ..Default::default()
    }
}

pub fn flat_container() -> container::Style {
    container::Style {
        background: Some(BG.into()),
        text_color: Some(TEXT),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnVariant {
    /// Sidebar navigation (active = accent).
    Nav,
    NavActive,
    /// Small icon/ghost button.
    Icon,
    IconActive,
    /// Primary play button (accent background, dark glyph).
    Primary,
    /// Danger (close button hover, destructive actions).
    Danger,
    /// Menu-ish plain button.
    Plain,
    PlainActive,
}

pub fn button_style(palette: Palette, variant: BtnVariant) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let (bg, fg, border_color) = match variant {
            BtnVariant::Nav => match status {
                button::Status::Hovered => (SURFACE_HOVER, TEXT, BORDER),
                button::Status::Pressed => (SURFACE, TEXT_DIM, BORDER),
                _ => (Color::TRANSPARENT, TEXT_DIM, Color::TRANSPARENT),
            },
            BtnVariant::NavActive => (SURFACE_ALT, TEXT, BORDER),
            BtnVariant::Icon => match status {
                button::Status::Hovered => (SURFACE_HOVER, TEXT, BORDER),
                button::Status::Pressed => (SURFACE_ALT, TEXT, BORDER),
                _ => (Color::TRANSPARENT, TEXT_DIM, Color::TRANSPARENT),
            },
            BtnVariant::IconActive => (SURFACE_ALT, palette.accent, BORDER),
            BtnVariant::Primary => match status {
                button::Status::Hovered => (palette.accent, Color::WHITE, Color::TRANSPARENT),
                button::Status::Pressed => (palette.accent_dim, palette.accent_text_on(), Color::TRANSPARENT),
                _ => (palette.accent, palette.accent_text_on(), Color::TRANSPARENT),
            },
            BtnVariant::Danger => match status {
                button::Status::Hovered => (DANGER, Color::WHITE, Color::TRANSPARENT),
                button::Status::Disabled => (Color::TRANSPARENT, TEXT_FAINT, Color::TRANSPARENT),
                _ => (Color::TRANSPARENT, TEXT_DIM, Color::TRANSPARENT),
            },
            BtnVariant::Plain => match status {
                button::Status::Hovered => (SURFACE_HOVER, TEXT, BORDER),
                button::Status::Pressed => (SURFACE_ALT, TEXT, BORDER),
                _ => (SURFACE_ALT, TEXT, BORDER),
            },
            BtnVariant::PlainActive => (palette.accent, palette.accent_text_on(), Color::TRANSPARENT),
        };
        button::Style {
            background: if bg.a > 0.0 { Some(bg.into()) } else { None },
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(10.0),
            },
            shadow: iced::Shadow::default(),
        }
    }
}

pub fn text_input_style(palette: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_theme: &Theme, status: text_input::Status| {
        let border_color = match status {
            text_input::Status::Focused => palette.accent,
            text_input::Status::Hovered => TEXT_DIM,
            _ => BORDER,
        };
        text_input::Style {
            background: iced::Background::Color(SURFACE_ALT),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(12.0),
            },
            icon: TEXT_DIM,
            placeholder: TEXT_FAINT,
            value: TEXT,
            selection: Color::from_rgba8(120, 120, 130, 0.4),
        }
    }
}

/// Accent-filled slider rail with a white circular handle.
pub fn slider_style(palette: Palette) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_theme: &Theme, status: slider::Status| {
        let handle_bg = match status {
            slider::Status::Dragged => palette.accent,
            _ => TEXT,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (SURFACE_HOVER.into(), palette.accent.into()),
                width: 4.0,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: Radius::new(2.0),
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: handle_bg.into(),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        }
    }
}

/// Accent toggler: accent track when on, obsidian when off.
pub fn toggler_style(palette: Palette) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_theme: &Theme, status: toggler::Status| {
        let (is_on, hovered) = match status {
            toggler::Status::Active { is_toggled } => (is_toggled, false),
            toggler::Status::Hovered { is_toggled } => (is_toggled, true),
            toggler::Status::Disabled => (false, false),
        };
        toggler::Style {
            background: if is_on {
                if hovered { palette.accent } else { palette.accent_dim }
            } else if hovered {
                SURFACE_HOVER
            } else {
                SURFACE_ALT
            },
            background_border_width: 1.0,
            background_border_color: if is_on { Color::TRANSPARENT } else { BORDER },
            foreground: if is_on { BG } else { TEXT_DIM },
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
        }
    }
}

/// Thin dark scrollbar rails; the thumb brightens on hover, accent on drag.
pub fn scrollable_style(palette: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_theme: &Theme, status: scrollable::Status| {
        let (scroller_color, rail_background) = match status {
            scrollable::Status::Active => (rgba(255, 255, 255, 0.16), None),
            scrollable::Status::Hovered { .. } => (rgba(255, 255, 255, 0.34), Some(SURFACE_ALT.into())),
            scrollable::Status::Dragged { .. } => (palette.accent, Some(SURFACE_ALT.into())),
        };
        let rail = scrollable::Rail {
            background: rail_background,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::new(4.0),
            },
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: Radius::new(4.0),
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: Some(SURFACE.into()),
        }
    }
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Wrap a colour as an iced `text::Style` (0.13 text styles are structs, not
/// bare colours): `.style(|_t| txt(TEXT_DIM))`.
pub fn txt(c: Color) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(c) }
}
