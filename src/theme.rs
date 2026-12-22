//! The themes: eight palettes for the lake, each an hour, a season or another lake (see
//! docs/DESIGN.md).
//!
//! The palette being drawn with is kept here for `render` to read. While the theme changes the
//! two are blended, so the change washes over in a moment.

use std::cell::Cell;

use macroquad::color::Color;
use macroquad::prelude::color_u8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The background, from the top of the sky down to the snow on the shore.
    pub sky: Color,
    pub shore: Color,
    /// The far spruce line.
    pub trees: Color,
    /// Text and marks on the shore.
    pub ink: Color,
    /// Swept ice, and its lighter patches.
    pub ice: Color,
    pub ice_lit: Color,
    /// Lines scored in the ice between cells, and hairline cracks.
    pub score: Color,
    /// Text and marks on ice.
    pub frost: Color,
    /// Snow lying on a covered cell, and its shadowed side.
    pub snow: Color,
    pub snow_shade: Color,
    /// Marks drawn in snow, and text on a snow button.
    pub trace: Color,
    /// The flag: a spruce sprig and its ribbon.
    pub sprig: Color,
    pub ribbon: Color,
    /// Open water where the ice gave way.
    pub water: Color,
    /// The one warm light: the main button, the cursor, the cell under the finger.
    pub lamp: Color,
    /// Text on the lamp colour.
    pub on_lamp: Color,
    /// The numbers 1 to 8, on ice.
    pub numbers: [Color; 8],
}

pub struct Theme {
    pub name: &'static str,
    pub palette: Palette,
}

pub const THEMES: [Theme; 8] = [
    Theme {
        name: "First Light",
        // Pale morning: blue-black ice, white snow.
        palette: Palette {
            sky: color_u8!(0xDC, 0xE6, 0xEE, 0xFF),
            shore: color_u8!(0xEE, 0xF2, 0xF4, 0xFF),
            trees: color_u8!(0xC3, 0xD2, 0xDC, 0xFF),
            ink: color_u8!(0x1F, 0x2D, 0x3A, 0xFF),
            ice: color_u8!(0x21, 0x39, 0x4A, 0xFF),
            ice_lit: color_u8!(0x2A, 0x45, 0x57, 0xFF),
            score: color_u8!(0x44, 0x65, 0x7A, 0xFF),
            frost: color_u8!(0xE9, 0xF2, 0xF5, 0xFF),
            snow: color_u8!(0xF6, 0xFA, 0xFC, 0xFF),
            snow_shade: color_u8!(0xB4, 0xC8, 0xD6, 0xFF),
            trace: color_u8!(0x4F, 0x6B, 0x7F, 0xFF),
            sprig: color_u8!(0x2C, 0x66, 0x46, 0xFF),
            ribbon: color_u8!(0xBE, 0x3A, 0x2E, 0xFF),
            water: color_u8!(0x08, 0x14, 0x20, 0xFF),
            lamp: color_u8!(0xF0, 0xB0, 0x4A, 0xFF),
            on_lamp: color_u8!(0x2A, 0x1E, 0x0A, 0xFF),
            numbers: [
                color_u8!(0x8F, 0xCB, 0xF5, 0xFF),
                color_u8!(0x93, 0xDD, 0xA0, 0xFF),
                color_u8!(0xFF, 0xA0, 0x8C, 0xFF),
                color_u8!(0xCD, 0xBB, 0xFF, 0xFF),
                color_u8!(0xFF, 0xC8, 0x71, 0xFF),
                color_u8!(0x74, 0xE2, 0xD6, 0xFF),
                color_u8!(0xF3, 0xF3, 0xEE, 0xFF),
                color_u8!(0xF9, 0xAE, 0xDB, 0xFF),
            ],
        },
    },
    Theme {
        name: "Blue Hour",
        // Dusk: slate sky, navy ice, snow gone periwinkle.
        palette: Palette {
            sky: color_u8!(0x2A, 0x3B, 0x60, 0xFF),
            shore: color_u8!(0x38, 0x4E, 0x7D, 0xFF),
            trees: color_u8!(0x22, 0x30, 0x4F, 0xFF),
            ink: color_u8!(0xEE, 0xF3, 0xFC, 0xFF),
            ice: color_u8!(0x0F, 0x19, 0x30, 0xFF),
            ice_lit: color_u8!(0x17, 0x23, 0x3F, 0xFF),
            score: color_u8!(0x33, 0x47, 0x6F, 0xFF),
            frost: color_u8!(0xE6, 0xED, 0xFA, 0xFF),
            snow: color_u8!(0xB4, 0xC7, 0xE6, 0xFF),
            snow_shade: color_u8!(0x71, 0x89, 0xB8, 0xFF),
            trace: color_u8!(0x2E, 0x43, 0x70, 0xFF),
            sprig: color_u8!(0x17, 0x46, 0x3A, 0xFF),
            ribbon: color_u8!(0xA0, 0x1F, 0x38, 0xFF),
            water: color_u8!(0x04, 0x08, 0x14, 0xFF),
            lamp: color_u8!(0xFF, 0xC1, 0x5E, 0xFF),
            on_lamp: color_u8!(0x2B, 0x1B, 0x06, 0xFF),
            numbers: [
                color_u8!(0x86, 0xBF, 0xFF, 0xFF),
                color_u8!(0x8B, 0xE0, 0xAE, 0xFF),
                color_u8!(0xFF, 0x9C, 0x93, 0xFF),
                color_u8!(0xC6, 0xB4, 0xFF, 0xFF),
                color_u8!(0xFF, 0xCB, 0x7A, 0xFF),
                color_u8!(0x6F, 0xE0, 0xE4, 0xFF),
                color_u8!(0xF2, 0xF4, 0xFA, 0xFF),
                color_u8!(0xFF, 0xA9, 0xD6, 0xFF),
            ],
        },
    },
    Theme {
        name: "Rowan",
        // Low afternoon sun: wine-dark ice, berry ribbons.
        palette: Palette {
            sky: color_u8!(0xF1, 0xD5, 0xC0, 0xFF),
            shore: color_u8!(0xF8, 0xEA, 0xDE, 0xFF),
            trees: color_u8!(0xE3, 0xC0, 0xAB, 0xFF),
            ink: color_u8!(0x3B, 0x23, 0x20, 0xFF),
            ice: color_u8!(0x43, 0x26, 0x2F, 0xFF),
            ice_lit: color_u8!(0x50, 0x30, 0x3A, 0xFF),
            score: color_u8!(0x76, 0x50, 0x5A, 0xFF),
            frost: color_u8!(0xFB, 0xED, 0xE4, 0xFF),
            snow: color_u8!(0xFF, 0xF9, 0xF3, 0xFF),
            snow_shade: color_u8!(0xDF, 0xC0, 0xB4, 0xFF),
            trace: color_u8!(0x86, 0x58, 0x4F, 0xFF),
            sprig: color_u8!(0x56, 0x60, 0x2A, 0xFF),
            ribbon: color_u8!(0xC0, 0x2A, 0x2C, 0xFF),
            water: color_u8!(0x1B, 0x0A, 0x10, 0xFF),
            lamp: color_u8!(0xF2, 0xA3, 0x40, 0xFF),
            on_lamp: color_u8!(0x33, 0x1C, 0x06, 0xFF),
            numbers: [
                color_u8!(0xA5, 0xCF, 0xF7, 0xFF),
                color_u8!(0xA9, 0xDE, 0x9A, 0xFF),
                color_u8!(0xFF, 0xA3, 0x8F, 0xFF),
                color_u8!(0xD9, 0xBE, 0xFF, 0xFF),
                color_u8!(0xFF, 0xCB, 0x75, 0xFF),
                color_u8!(0x82, 0xE3, 0xD2, 0xFF),
                color_u8!(0xFB, 0xF1, 0xEA, 0xFF),
                color_u8!(0xFF, 0xB0, 0xD4, 0xFF),
            ],
        },
    },
    Theme {
        name: "Bog Lake",
        // A reed-beige shore over ice brown as tea.
        palette: Palette {
            sky: color_u8!(0xD3, 0xD0, 0xBC, 0xFF),
            shore: color_u8!(0xE6, 0xE3, 0xD3, 0xFF),
            trees: color_u8!(0xB9, 0xB7, 0x9E, 0xFF),
            ink: color_u8!(0x2A, 0x28, 0x18, 0xFF),
            ice: color_u8!(0x2C, 0x21, 0x13, 0xFF),
            ice_lit: color_u8!(0x38, 0x2B, 0x1A, 0xFF),
            score: color_u8!(0x5C, 0x4A, 0x30, 0xFF),
            frost: color_u8!(0xF3, 0xEC, 0xD9, 0xFF),
            snow: color_u8!(0xF5, 0xF1, 0xE4, 0xFF),
            snow_shade: color_u8!(0xC7, 0xBC, 0x9C, 0xFF),
            trace: color_u8!(0x6B, 0x5E, 0x3C, 0xFF),
            sprig: color_u8!(0x44, 0x64, 0x2A, 0xFF),
            ribbon: color_u8!(0xB3, 0x3A, 0x24, 0xFF),
            water: color_u8!(0x10, 0x0A, 0x04, 0xFF),
            lamp: color_u8!(0xE2, 0xA9, 0x3C, 0xFF),
            on_lamp: color_u8!(0x2A, 0x1C, 0x05, 0xFF),
            numbers: [
                color_u8!(0x93, 0xCB, 0xEA, 0xFF),
                color_u8!(0xA7, 0xDC, 0x8B, 0xFF),
                color_u8!(0xFF, 0x9F, 0x7C, 0xFF),
                color_u8!(0xCF, 0xBA, 0xF5, 0xFF),
                color_u8!(0xFF, 0xCF, 0x6B, 0xFF),
                color_u8!(0x7F, 0xDD, 0xC6, 0xFF),
                color_u8!(0xF6, 0xF0, 0xDF, 0xFF),
                color_u8!(0xF7, 0xAA, 0xCB, 0xFF),
            ],
        },
    },
    Theme {
        name: "Lantern Fair",
        // A night market: snow lit amber, plum-black ice.
        palette: Palette {
            sky: color_u8!(0x1C, 0x14, 0x22, 0xFF),
            shore: color_u8!(0x30, 0x22, 0x2F, 0xFF),
            trees: color_u8!(0x15, 0x0E, 0x19, 0xFF),
            ink: color_u8!(0xF9, 0xE8, 0xD2, 0xFF),
            ice: color_u8!(0x17, 0x0F, 0x1C, 0xFF),
            ice_lit: color_u8!(0x22, 0x17, 0x2A, 0xFF),
            score: color_u8!(0x4A, 0x33, 0x47, 0xFF),
            frost: color_u8!(0xFB, 0xE9, 0xD2, 0xFF),
            snow: color_u8!(0xEB, 0xC2, 0x94, 0xFF),
            snow_shade: color_u8!(0xAC, 0x77, 0x4C, 0xFF),
            trace: color_u8!(0x63, 0x39, 0x1F, 0xFF),
            sprig: color_u8!(0x1F, 0x4A, 0x33, 0xFF),
            ribbon: color_u8!(0x9A, 0x1C, 0x2B, 0xFF),
            water: color_u8!(0x06, 0x03, 0x08, 0xFF),
            lamp: color_u8!(0xFF, 0xB3, 0x47, 0xFF),
            on_lamp: color_u8!(0x2E, 0x17, 0x03, 0xFF),
            numbers: [
                color_u8!(0x8F, 0xC4, 0xFF, 0xFF),
                color_u8!(0x98, 0xDE, 0x9C, 0xFF),
                color_u8!(0xFF, 0x96, 0x7F, 0xFF),
                color_u8!(0xCD, 0xB2, 0xFF, 0xFF),
                color_u8!(0xFF, 0xC7, 0x66, 0xFF),
                color_u8!(0x70, 0xDF, 0xCD, 0xFF),
                color_u8!(0xFA, 0xF0, 0xE2, 0xFF),
                color_u8!(0xFF, 0xA3, 0xCC, 0xFF),
            ],
        },
    },
    Theme {
        name: "Thaw",
        // Spring: green-white snow, teal ice, a pink ribbon.
        palette: Palette {
            sky: color_u8!(0xCB, 0xE4, 0xDA, 0xFF),
            shore: color_u8!(0xE6, 0xF2, 0xE6, 0xFF),
            trees: color_u8!(0xAB, 0xD0, 0xC0, 0xFF),
            ink: color_u8!(0x18, 0x33, 0x2D, 0xFF),
            ice: color_u8!(0x18, 0x42, 0x42, 0xFF),
            ice_lit: color_u8!(0x21, 0x50, 0x50, 0xFF),
            score: color_u8!(0x42, 0x75, 0x75, 0xFF),
            frost: color_u8!(0xE8, 0xF6, 0xEE, 0xFF),
            snow: color_u8!(0xF7, 0xFC, 0xF5, 0xFF),
            snow_shade: color_u8!(0xB2, 0xD1, 0xC1, 0xFF),
            trace: color_u8!(0x47, 0x75, 0x65, 0xFF),
            sprig: color_u8!(0x3A, 0x70, 0x30, 0xFF),
            ribbon: color_u8!(0xB9, 0x35, 0x72, 0xFF),
            water: color_u8!(0x06, 0x1A, 0x1C, 0xFF),
            lamp: color_u8!(0xF3, 0xCF, 0x4C, 0xFF),
            on_lamp: color_u8!(0x2B, 0x23, 0x04, 0xFF),
            numbers: [
                color_u8!(0x97, 0xD2, 0xFA, 0xFF),
                color_u8!(0xA2, 0xE5, 0x94, 0xFF),
                color_u8!(0xFF, 0xAB, 0x95, 0xFF),
                color_u8!(0xD3, 0xC2, 0xFF, 0xFF),
                color_u8!(0xFF, 0xD3, 0x6F, 0xFF),
                color_u8!(0x7C, 0xEB, 0xDD, 0xFF),
                color_u8!(0xF4, 0xF8, 0xEE, 0xFF),
                color_u8!(0xFF, 0xB5, 0xDC, 0xFF),
            ],
        },
    },
    Theme {
        name: "Northern Lights",
        // Aurora-green snow under a night sky.
        palette: Palette {
            sky: color_u8!(0x0D, 0x14, 0x30, 0xFF),
            shore: color_u8!(0x1A, 0x27, 0x50, 0xFF),
            trees: color_u8!(0x08, 0x0D, 0x22, 0xFF),
            ink: color_u8!(0xE6, 0xF5, 0xF4, 0xFF),
            ice: color_u8!(0x08, 0x0D, 0x1E, 0xFF),
            ice_lit: color_u8!(0x10, 0x18, 0x2E, 0xFF),
            score: color_u8!(0x2B, 0x45, 0x60, 0xFF),
            frost: color_u8!(0xE2, 0xF5, 0xF1, 0xFF),
            snow: color_u8!(0x93, 0xDD, 0xC8, 0xFF),
            snow_shade: color_u8!(0x4C, 0x92, 0x96, 0xFF),
            trace: color_u8!(0x17, 0x46, 0x50, 0xFF),
            sprig: color_u8!(0x0F, 0x40, 0x36, 0xFF),
            ribbon: color_u8!(0x7F, 0x1B, 0x5E, 0xFF),
            water: color_u8!(0x02, 0x04, 0x0C, 0xFF),
            lamp: color_u8!(0xC4, 0xF2, 0x7E, 0xFF),
            on_lamp: color_u8!(0x17, 0x24, 0x0A, 0xFF),
            numbers: [
                color_u8!(0x83, 0xBD, 0xFF, 0xFF),
                color_u8!(0x8D, 0xEB, 0xA4, 0xFF),
                color_u8!(0xFF, 0x9A, 0x9E, 0xFF),
                color_u8!(0xC7, 0xAE, 0xFF, 0xFF),
                color_u8!(0xFF, 0xD0, 0x76, 0xFF),
                color_u8!(0x66, 0xE6, 0xEC, 0xFF),
                color_u8!(0xF0, 0xF7, 0xF6, 0xFF),
                color_u8!(0xFF, 0x9F, 0xDC, 0xFF),
            ],
        },
    },
    Theme {
        name: "Midwinter",
        // No sun at all: black, white and grey.
        palette: Palette {
            sky: color_u8!(0x16, 0x17, 0x1B, 0xFF),
            shore: color_u8!(0x22, 0x24, 0x2A, 0xFF),
            trees: color_u8!(0x0D, 0x0E, 0x11, 0xFF),
            ink: color_u8!(0xF2, 0xF2, 0xEF, 0xFF),
            ice: color_u8!(0x13, 0x14, 0x17, 0xFF),
            ice_lit: color_u8!(0x1E, 0x20, 0x24, 0xFF),
            score: color_u8!(0x4A, 0x4D, 0x54, 0xFF),
            frost: color_u8!(0xF0, 0xF0, 0xEC, 0xFF),
            snow: color_u8!(0xF1, 0xF1, 0xEE, 0xFF),
            snow_shade: color_u8!(0xA9, 0xAC, 0xB3, 0xFF),
            trace: color_u8!(0x55, 0x58, 0x5F, 0xFF),
            sprig: color_u8!(0x2B, 0x5A, 0x41, 0xFF),
            ribbon: color_u8!(0xB0, 0x25, 0x2B, 0xFF),
            water: color_u8!(0x00, 0x00, 0x00, 0xFF),
            lamp: color_u8!(0xF2, 0xF2, 0xEF, 0xFF),
            on_lamp: color_u8!(0x16, 0x17, 0x1B, 0xFF),
            numbers: [
                color_u8!(0x8C, 0xC6, 0xFF, 0xFF),
                color_u8!(0x96, 0xDF, 0x9F, 0xFF),
                color_u8!(0xFF, 0x9B, 0x8B, 0xFF),
                color_u8!(0xCB, 0xB7, 0xFF, 0xFF),
                color_u8!(0xFF, 0xCC, 0x70, 0xFF),
                color_u8!(0x74, 0xE2, 0xD6, 0xFF),
                color_u8!(0xFF, 0xFF, 0xFF, 0xFF),
                color_u8!(0xFF, 0xA8, 0xD4, 0xFF),
            ],
        },
    },
];

/// The numbers 1 to 8 for colour-blind eyes, the same in every theme. They were searched for:
/// as far apart as eight colours this light can be, to ordinary sight and with each of the
/// three kinds of cone missing, 1 to 4 most of all. 1 is still blue and 3 still warm.
pub const SAFE_NUMBERS: [Color; 8] = [
    color_u8!(0xAD, 0xB8, 0xFF, 0xFF),
    color_u8!(0x3C, 0xD5, 0xBB, 0xFF),
    color_u8!(0xFA, 0xB0, 0x64, 0xFF),
    color_u8!(0xEF, 0xF8, 0x1D, 0xFF),
    color_u8!(0xAD, 0xCC, 0x0A, 0xFF),
    color_u8!(0xD4, 0xBB, 0x8B, 0xFF),
    color_u8!(0xD7, 0xFF, 0xCC, 0xFF),
    color_u8!(0xAB, 0xFF, 0xFF, 0xFF),
];

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

impl Palette {
    /// `t` of the way from `self` to `other`.
    pub fn blend(&self, other: &Palette, t: f32) -> Palette {
        if t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *other;
        }
        let m = |a: Color, b: Color| mix(a, b, t);
        Palette {
            sky: m(self.sky, other.sky),
            shore: m(self.shore, other.shore),
            trees: m(self.trees, other.trees),
            ink: m(self.ink, other.ink),
            ice: m(self.ice, other.ice),
            ice_lit: m(self.ice_lit, other.ice_lit),
            score: m(self.score, other.score),
            frost: m(self.frost, other.frost),
            snow: m(self.snow, other.snow),
            snow_shade: m(self.snow_shade, other.snow_shade),
            trace: m(self.trace, other.trace),
            sprig: m(self.sprig, other.sprig),
            ribbon: m(self.ribbon, other.ribbon),
            water: m(self.water, other.water),
            lamp: m(self.lamp, other.lamp),
            on_lamp: m(self.on_lamp, other.on_lamp),
            numbers: std::array::from_fn(|i| m(self.numbers[i], other.numbers[i])),
        }
    }
}

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(THEMES[0].palette) };
    static SAFE: Cell<bool> = const { Cell::new(false) };
}

/// The palette to draw with.
pub fn current() -> Palette {
    CURRENT.with(Cell::get)
}

/// Sets the palette to draw with, once a frame before drawing. Its numbers give way to
/// [`SAFE_NUMBERS`] if those were asked for.
pub fn set(mut p: Palette) {
    if SAFE.with(Cell::get) {
        p.numbers = SAFE_NUMBERS;
    }
    CURRENT.with(|c| c.set(p));
}

/// Whether to draw the numbers in [`SAFE_NUMBERS`] from the next [`set`] on.
pub fn use_safe_numbers(on: bool) {
    SAFE.with(|s| s.set(on));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light in `c`: red, green and blue, each 0 to 1.
    fn linear(c: Color) -> [f32; 3] {
        [c.r, c.g, c.b].map(|v| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn luminance(c: Color) -> f32 {
        dot([0.2126, 0.7152, 0.0722], linear(c))
    }

    /// What light becomes to someone without the long, the middle or the short cones: Machado,
    /// Oliveira and Fernandes, 2009, at full severity.
    const BLIND: [(&str, [[f32; 3]; 3]); 3] = [
        (
            "protanopia",
            [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
        ),
        (
            "deuteranopia",
            [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.011820, 0.042940, 0.968881],
            ],
        ),
        (
            "tritanopia",
            [
                [1.255528, -0.076749, -0.178779],
                [-0.078411, 0.930809, 0.147602],
                [0.004733, 0.691367, 0.303900],
            ],
        ),
    ];

    /// CIELAB, where distance is roughly how different two colours look: 2 is just visible
    /// side by side.
    fn lab(light: [f32; 3]) -> [f32; 3] {
        let f = |t: f32| {
            if t > 216.0 / 24389.0 {
                t.cbrt()
            } else {
                (24389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let x = f(dot([0.4124564, 0.3575761, 0.1804375], light) / 0.95047);
        let y = f(dot([0.2126729, 0.7151522, 0.0721750], light));
        let z = f(dot([0.0193339, 0.119_192, 0.9503041], light) / 1.08883);
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    /// How far apart the two closest of `colours` are, to ordinary sight and with each kind of
    /// cone missing, and to whom.
    fn closest(colours: &[Color]) -> (f32, &'static str) {
        let mut least = (f32::MAX, "nobody");
        let ordinary = (
            "ordinary sight",
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        );
        for (who, m) in BLIND.into_iter().chain([ordinary]) {
            let seen: Vec<[f32; 3]> = colours
                .iter()
                .map(|&c| lab(m.map(|row| dot(row, linear(c)).clamp(0.0, 1.0))))
                .collect();
            for (i, a) in seen.iter().enumerate() {
                for b in &seen[..i] {
                    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                    let d = dot(d, d).sqrt();
                    if d < least.0 {
                        least = (d, who);
                    }
                }
            }
        }
        least
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Fails unless `a` on `b` reaches `least` : 1.
    fn hold(theme: &str, what: &str, a: Color, b: Color, least: f32) {
        let c = contrast(a, b);
        assert!(
            c >= least,
            "{theme}: {what} is only {c:.2}:1, under {least}"
        );
    }

    #[test]
    fn every_number_reads_on_the_ice_in_every_theme() {
        for t in &THEMES {
            let p = &t.palette;
            for (i, &n) in p.numbers.iter().enumerate() {
                // WCAG's 4.5:1 for body text, though the figures are large and bold.
                hold(t.name, &format!("{} on ice", i + 1), n, p.ice, 4.5);
                hold(t.name, &format!("{} on lit ice", i + 1), n, p.ice_lit, 4.5);
            }
        }
    }

    #[test]
    fn every_safe_number_reads_on_the_ice_in_every_theme() {
        for t in &THEMES {
            let p = &t.palette;
            for (i, &n) in SAFE_NUMBERS.iter().enumerate() {
                hold(t.name, &format!("safe {} on ice", i + 1), n, p.ice, 4.5);
                hold(
                    t.name,
                    &format!("safe {} on lit ice", i + 1),
                    n,
                    p.ice_lit,
                    4.5,
                );
            }
        }
    }

    #[test]
    fn safe_numbers_look_different_to_everyone() {
        // 1 to 4 are nearly all the numbers there are, so they're the furthest apart.
        let (few, who) = closest(&SAFE_NUMBERS[..4]);
        assert!(few > 30.0, "{few} to {who}");
        let (all, who) = closest(&SAFE_NUMBERS);
        assert!(all > 19.0, "{all} to {who}");
        // The themes' own don't do nearly as well, which is what these are for.
        for t in &THEMES {
            let (own, _) = closest(&t.palette.numbers[..4]);
            assert!(own < 15.0, "{}: {own}", t.name);
        }
    }

    #[test]
    fn safe_numbers_take_the_place_of_any_themes() {
        use_safe_numbers(true);
        set(THEMES[3].palette);
        assert_eq!(current().numbers, SAFE_NUMBERS);
        assert_eq!(current().ice, THEMES[3].palette.ice);
        use_safe_numbers(false);
        set(THEMES[3].palette);
        assert_eq!(current(), THEMES[3].palette);
    }

    #[test]
    fn the_numbers_keep_their_hues_across_themes() {
        // 1 is always the bluest, 2 the greenest, 3 the reddest: learned once.
        for t in &THEMES {
            let n = &t.palette.numbers;
            assert!(n[0].b > n[0].r && n[0].b >= n[0].g, "{}: 1", t.name);
            assert!(n[1].g > n[1].r && n[1].g > n[1].b, "{}: 2", t.name);
            assert!(n[2].r > n[2].g && n[2].r > n[2].b, "{}: 3", t.name);
            assert!(n[4].r > n[4].b && n[4].g > n[4].b, "{}: 5", t.name);
        }
    }

    #[test]
    fn snow_stands_out_from_ice() {
        for t in &THEMES {
            let p = &t.palette;
            hold(t.name, "snow on ice", p.snow, p.ice, 3.0);
            hold(t.name, "snow on lit ice", p.snow, p.ice_lit, 3.0);
            // Even its shadowed side is lighter than the ice.
            hold(
                t.name,
                "snow shade on lit ice",
                p.snow_shade,
                p.ice_lit,
                2.0,
            );
        }
    }

    #[test]
    fn marks_read_on_snow() {
        for t in &THEMES {
            let p = &t.palette;
            hold(t.name, "sprig on snow", p.sprig, p.snow, 4.5);
            hold(t.name, "question mark on snow", p.trace, p.snow, 4.5);
            hold(t.name, "ribbon on snow", p.ribbon, p.snow, 3.0);
        }
    }

    #[test]
    fn text_reads_on_its_ground() {
        for t in &THEMES {
            let p = &t.palette;
            hold(t.name, "ink on sky", p.ink, p.sky, 7.0);
            hold(t.name, "ink on shore", p.ink, p.shore, 7.0);
            hold(t.name, "ink on the trees", p.ink, p.trees, 4.5);
            hold(t.name, "frost on ice", p.frost, p.ice, 7.0);
            hold(t.name, "frost on lit ice", p.frost, p.ice_lit, 7.0);
            hold(t.name, "a snow button's label", p.trace, p.snow, 4.5);
            hold(t.name, "the main button's label", p.on_lamp, p.lamp, 4.5);
            hold(t.name, "the lamp on ice", p.lamp, p.ice, 3.0);
        }
    }

    #[test]
    fn a_blend_runs_from_one_palette_to_the_other() {
        let (a, b) = (&THEMES[0].palette, &THEMES[4].palette);
        assert_eq!(a.blend(b, 0.0), *a);
        assert_eq!(a.blend(b, 1.0), *b);
        let mid = a.blend(b, 0.5).snow;
        assert!(mid.b < a.snow.b && mid.b > b.snow.b);
    }
}
