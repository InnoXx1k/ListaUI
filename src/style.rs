//! Styles of everything that ListaUI draws: colours, shapes and the font.

use crate::graphics::{Color, WHITE, rgba};
use crate::lang::t;
use crate::tint;
use crate::wallpaper::Motif;
use serde::{Deserialize, Serialize};

/// Colours and shapes that everything is drawn with.
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    /// Upper and lower colour of a surface.
    pub background: Color,
    pub bottom: Color,
    pub border: Color,
    pub border_width: f32,
    pub text: Color,
    /// Buttons and cards are the text colour with low opacity.
    pub shade: f32,
    pub accent: Color,
    pub on_accent: Color,
    /// Dark text on a light background.
    pub light: bool,
    /// Multiplies the radius of all corners.
    pub roundness: f32,
    /// Made of squares: raised edges and symbols of large pixels.
    pub blocky: bool,
    /// Text lies directly on the wallpaper and needs a shadow.
    pub shadow: bool,
    pub typeface: Typeface,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Typeface {
    /// The font of Windows.
    System,
    Round,
    Serif,
    Pixel,
    Console,
    /// Only the large text is made of dots.
    Dots,
}

impl Typeface {
    pub const ALL: [Typeface; 6] = [
        Typeface::System,
        Typeface::Round,
        Typeface::Serif,
        Typeface::Pixel,
        Typeface::Console,
        Typeface::Dots,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Typeface::System => t("Z Windows"),
            Typeface::Round => t("Kulaté"),
            Typeface::Serif => t("Knižní"),
            Typeface::Pixel => t("Pixelové"),
            Typeface::Console => t("Terminál"),
            Typeface::Dots => t("Tečkové"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Style {
    /// Light or dark, with the colours of the wallpaper or Windows.
    Lista,
    Glass,
    Black,
    Pastel,
    Neon,
    Retro,
    Nature,
    Paper,
    Ink,
    Arcade,
    Blocks,
    Fox,
    /// What the user put together.
    Own,
}

impl Style {
    pub const ALL: [Style; 13] = [
        Style::Lista,
        Style::Glass,
        Style::Black,
        Style::Pastel,
        Style::Neon,
        Style::Retro,
        Style::Nature,
        Style::Paper,
        Style::Ink,
        Style::Arcade,
        Style::Blocks,
        Style::Fox,
        Style::Own,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Lista => "ListaUI",
            Style::Glass => t("Sklo"),
            Style::Black => t("Čistá černá"),
            Style::Pastel => t("Pastel"),
            Style::Neon => t("Neon"),
            Style::Retro => t("Retro"),
            Style::Nature => t("Příroda"),
            Style::Paper => t("Papír"),
            Style::Ink => t("Inkoust"),
            Style::Arcade => t("Herna"),
            Style::Blocks => t("Kostky"),
            Style::Fox => t("Liška"),
            Style::Own => t("Vlastní"),
        }
    }

    /// The wallpaper that was drawn for it.
    pub fn motif(self) -> Option<Motif> {
        Some(match self {
            Style::Lista | Style::Own => return None,
            Style::Glass => Motif::Silk,
            Style::Black => Motif::Eclipse,
            Style::Pastel => Motif::Clouds,
            Style::Neon => Motif::Grid,
            Style::Retro => Motif::Stripes,
            Style::Nature => Motif::Forest,
            Style::Paper => Motif::Paper,
            Style::Ink => Motif::Halftone,
            Style::Arcade => Motif::PixelCity,
            Style::Blocks => Motif::PixelHills,
            Style::Fox => Motif::Autumn,
        })
    }

    /// None for the two that depend on other settings.
    pub fn palette(self) -> Option<Palette> {
        /// The common part of the dark ones.
        const DARK: Palette = Palette {
            background: rgba(0x17171D, 0.98),
            bottom: rgba(0x17171D, 0.98),
            border: rgba(0xFFFFFF, 0.13),
            border_width: 1.0,
            text: WHITE,
            shade: 1.0,
            accent: WHITE,
            on_accent: rgba(0x14141A, 1.0),
            light: false,
            roundness: 1.0,
            blocky: false,
            shadow: false,
            typeface: Typeface::System,
        };
        const LIGHT: Palette = Palette {
            on_accent: WHITE,
            shade: 0.85,
            light: true,
            ..DARK
        };
        Some(match self {
            Style::Lista | Style::Own => return None,
            Style::Glass => Palette {
                background: rgba(0x5A5470, 0.70),
                bottom: rgba(0x231F33, 0.80),
                border: rgba(0xFFFFFF, 0.38),
                accent: rgba(0xDCD0FF, 1.0),
                ..DARK
            },
            Style::Black => Palette {
                background: rgba(0x000000, 1.0),
                bottom: rgba(0x000000, 1.0),
                border: rgba(0xFFFFFF, 0.12),
                accent: rgba(0x8AB4FF, 1.0),
                ..DARK
            },
            Style::Pastel => Palette {
                background: rgba(0xFFF0F5, 0.97),
                bottom: rgba(0xEDE8FF, 0.97),
                border: rgba(0xB98BD0, 0.40),
                text: rgba(0x4B3B57, 1.0),
                accent: rgba(0x8A58B8, 1.0),
                typeface: Typeface::Round,
                ..LIGHT
            },
            Style::Neon => Palette {
                background: rgba(0x0B0716, 0.96),
                bottom: rgba(0x150A2B, 0.96),
                border: rgba(0x00E5FF, 0.75),
                border_width: 1.5,
                text: rgba(0xEDEBFF, 1.0),
                accent: rgba(0xFF4DB5, 1.0),
                roundness: 0.8,
                ..DARK
            },
            Style::Retro => Palette {
                background: rgba(0xF5E8CF, 0.99),
                bottom: rgba(0xEDD8B3, 0.99),
                border: rgba(0x5A3A22, 0.55),
                border_width: 1.5,
                text: rgba(0x3E2817, 1.0),
                accent: rgba(0xBF4A1E, 1.0),
                roundness: 0.5,
                typeface: Typeface::Serif,
                ..LIGHT
            },
            Style::Nature => Palette {
                background: rgba(0x25341F, 0.97),
                bottom: rgba(0x192617, 0.97),
                border: rgba(0xB7D08A, 0.25),
                text: rgba(0xF1F0DF, 1.0),
                accent: rgba(0xA9CC6D, 1.0),
                on_accent: rgba(0x16210F, 1.0),
                ..DARK
            },
            Style::Paper => Palette {
                background: rgba(0x1F221E, 1.0),
                bottom: rgba(0x1F221E, 1.0),
                border: rgba(0xFFFFFF, 0.05),
                text: rgba(0xECEFE6, 1.0),
                accent: rgba(0x86B874, 1.0),
                roundness: 0.6,
                ..DARK
            },
            Style::Ink => Palette {
                background: rgba(0x0A0A0A, 0.99),
                bottom: rgba(0x0A0A0A, 0.99),
                border: rgba(0xFFFFFF, 0.24),
                accent: rgba(0xDB1F2A, 1.0),
                on_accent: WHITE,
                typeface: Typeface::Dots,
                ..DARK
            },
            Style::Arcade => Palette {
                background: rgba(0x2F124D, 0.98),
                bottom: rgba(0x190A31, 0.98),
                border: rgba(0xFF5FA2, 0.95),
                border_width: 2.0,
                text: rgba(0xFFF0FA, 1.0),
                accent: rgba(0x3CE3E8, 1.0),
                on_accent: rgba(0x190A31, 1.0),
                roundness: 0.2,
                typeface: Typeface::Console,
                ..DARK
            },
            Style::Blocks => Palette {
                background: rgba(0x474B52, 0.99),
                bottom: rgba(0x3A3D44, 0.99),
                border: rgba(0x121316, 1.0),
                border_width: 2.0,
                accent: rgba(0x7CC653, 1.0),
                roundness: 0.0,
                blocky: true,
                typeface: Typeface::Pixel,
                ..DARK
            },
            Style::Fox => Palette {
                background: rgba(0xFFF6E8, 0.98),
                bottom: rgba(0xFCE6CB, 0.98),
                border: rgba(0xA2521D, 0.30),
                text: rgba(0x43240F, 1.0),
                accent: rgba(0xCE5A14, 1.0),
                typeface: Typeface::Round,
                ..LIGHT
            },
        })
    }
}

/// The style that the user puts together; numbers go from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub hue: f32,
    pub saturation: f32,
    pub lightness: f32,
    pub accent: f32,
    pub roundness: f32,
    pub opacity: f32,
    pub typeface: Typeface,
}

impl Default for Own {
    fn default() -> Self {
        Self {
            hue: 0.62,
            saturation: 0.30,
            lightness: 0.14,
            accent: 0.08,
            roundness: 1.0,
            opacity: 0.95,
            typeface: Typeface::System,
        }
    }
}

impl Own {
    pub fn palette(self) -> Palette {
        let color = |hue, saturation, lightness, a| {
            let [r, g, b] = tint::color(hue, saturation, lightness);
            Color { r, g, b, a }
        };
        let background = color(self.hue, self.saturation, self.lightness, self.opacity);
        let light = brightness(background) > 0.5;
        let accent = accent(self.accent, light);
        let ink = |light: bool| rgba(if light { 0x14141A } else { 0xFFFFFF }, 1.0);
        Palette {
            background,
            bottom: background,
            border: Color {
                a: 0.14,
                ..ink(light)
            },
            border_width: 1.0,
            text: ink(light),
            shade: if light { 0.75 } else { 1.0 },
            accent,
            on_accent: ink(brightness(accent) > 0.5),
            light,
            roundness: self.roundness,
            blocky: false,
            shadow: false,
            typeface: self.typeface,
        }
    }
}

/// A colour for buttons that is easy to see on a light or dark surface.
pub fn accent(hue: f32, light: bool) -> Color {
    let (saturation, lightness) = if light { (0.60, 0.38) } else { (0.72, 0.74) };
    let [r, g, b] = tint::color(hue, saturation, lightness);
    Color { r, g, b, a: 1.0 }
}

/// How bright the colour looks to people, 0 to 1.
fn brightness(color: Color) -> f32 {
    0.299 * color.r + 0.587 * color.g + 0.114 * color.b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color, b: Color) -> f32 {
        let light = |color: Color| {
            let linear = [color.r, color.g, color.b].map(|part| {
                if part <= 0.04045 {
                    part / 12.92
                } else {
                    ((part + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2] + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_can_be_read() {
        for style in Style::ALL {
            let Some(palette) = style.palette() else {
                continue;
            };
            for background in [palette.background, palette.bottom] {
                assert!(contrast(palette.text, background) > 6.0, "{style:?}");
                assert!(contrast(palette.accent, background) > 3.0, "{style:?}");
            }
            assert!(
                contrast(palette.on_accent, palette.accent) > 4.0,
                "{style:?}"
            );
        }
    }

    #[test]
    fn own_text_stands_out() {
        for step in 0..=10 {
            let own = Own {
                lightness: step as f32 / 10.0,
                ..Default::default()
            };
            let palette = own.palette();
            assert!(contrast(palette.text, palette.background) > 3.5);
        }
    }
}
