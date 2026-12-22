//! All drawing, in the frozen-lake design described in docs/DESIGN.md. Everything is drawn in
//! code; where things go comes from `layout.rs` and `camera.rs`, worked out afresh every
//! frame.
//!
//! - `mod.rs`: text, the shapes everything is built from, the background and the buttons.
//! - `lake.rs`: the board, cell by cell.
//! - `screens.rs`: the counters and the cards for the title, pause and results.
//! - `pages.rs`: the themes, the stats and the gallery.

mod lake;
mod pages;
mod screens;

use macroquad::prelude::*;

use crate::camera::Camera;
use crate::core::code::{Code, Fault};
use crate::core::{Difficulty, Game, Spec};
use crate::fx::Fx;
use crate::layout::{Layout, StatsTab};
use crate::progress::{Keeper, News};
use crate::records::Offer;
use crate::theme::{self, alpha, mix, Palette};

pub use screens::RESULTS_DELAY;

/// The palette to draw with: the theme, or a blend while it changes.
fn pal() -> Palette {
    theme::current()
}

/// A fixed pseudo-random number in 0..1 for a spot, so every cell keeps its own small
/// irregularities from frame to frame.
pub fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ salt.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// `m:ss`, as the clock shows it.
pub fn format_time(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// `m:ss.t`, for a finished time.
pub fn format_time_exact(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0).floor() as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

// ---------- text ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Bold,
}

/// The bundled faces. macroquad's built-in font stands in for any that failed to load.
pub struct Fonts {
    pub bold: Option<Font>,
    pub regular: Option<Font>,
}

/// The sizes glyphs are rasterised at. Text of any size is drawn from the nearest of these,
/// scaled, so zooming the board smoothly doesn't fill the glyph cache with a new set of
/// figures for every size on the way.
const RASTER_SIZES: [u16; 12] = [12, 16, 20, 24, 30, 36, 44, 54, 66, 80, 100, 128];

/// The raster size to draw `size` from, and how much to scale it.
pub fn raster(size: f32) -> (u16, f32) {
    let size = size.max(1.0);
    // The smallest raster at least as big, so text is scaled down, never blown up.
    let r = RASTER_SIZES
        .iter()
        .copied()
        .find(|&r| f32::from(r) >= size)
        .unwrap_or(RASTER_SIZES[RASTER_SIZES.len() - 1]);
    (r, size / f32::from(r))
}

// ---------- the view ----------

/// Which screen is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Custom,
    /// Typing in a board's code.
    Code,
    Themes,
    Stats,
    Gallery,
    Play,
}

/// What the screens need to know besides the game.
pub struct View {
    pub screen: Screen,
    /// Seconds into the title screen.
    pub title_time: f32,
    /// The tab the stats page is on.
    pub stats_tab: StatsTab,
    /// How many months back its calendar shows.
    pub months_back: u32,
    /// Days in a row with the daily lake cleared, the most there have been, and whether
    /// today's is.
    pub daily_streak: u32,
    pub longest_daily: u32,
    pub daily_done: bool,
    pub muted: bool,
    pub music: bool,
    pub reduced: bool,
    pub vibrate: bool,
    pub questions: bool,
    pub racing: bool,
    pub safe_colours: bool,
    pub large_numbers: bool,
    pub left_handed: bool,
    /// How much of the lake the best game had swept by now, 0 to 1, if it's being raced.
    pub rival: Option<f32>,
    /// Playing with a finger: no key hints, taps instead of clicks.
    pub touch: bool,
    /// The Sweep / Mark switch is on Mark.
    pub marking: bool,
    /// The keyboard's cursor, when the keyboard is in use.
    pub cursor: Option<usize>,
    /// The cell the mouse is over, and the cell being pressed.
    pub hover: Option<usize>,
    pub pressed: Option<usize>,
    /// The results card is put aside to look at the lake.
    pub looking: bool,
    /// The difficulty Enter starts, lit on the title screen.
    pub last: Difficulty,
    /// The custom board being set up.
    pub custom: Spec,
    /// The code typed so far, as [`tidy`](crate::core::code::tidy) leaves it, and what it
    /// comes to.
    pub code: String,
    pub read: Result<Code, Fault>,
    /// Play was pressed on a code that isn't one.
    pub refused: bool,
    /// Updates was pressed, and there was no browser to open the page.
    pub no_browser: bool,
    /// The board's code was just copied.
    pub copied: bool,
    /// The old app's records, to bring over from the stats page.
    pub offer: Offer,
    /// How many games came from it since the stats page was last open.
    pub brought: u32,
    /// Today, in days since 1970 UTC, for the daily board's date.
    pub today: u64,
    /// Where the pointer is pressing, to show buttons pressed.
    pub pressing: Option<Vec2>,
    /// How far along a resting finger is to marking the cell under it, 0 to 1.
    pub hold: Option<f32>,
    /// The time to beat on this kind of board, if there is one.
    pub best: Option<f32>,
    /// What the game just over changed: a best time, themes unlocked.
    pub news: Option<News>,
    /// A kept game is being played back, not a new one played.
    pub watching: bool,
}

// ---------- the renderer ----------

pub struct Renderer {
    fonts: Fonts,
    /// Numbers that nearly fill their cells.
    pub large_numbers: bool,
}

/// Type sizes, in pixels, from the layout's unit.
#[derive(Clone, Copy)]
pub struct Type {
    pub small: f32,
    pub body: f32,
    pub large: f32,
    pub huge: f32,
}

impl Type {
    pub fn of(l: &Layout) -> Self {
        let u = l.unit;
        Self {
            small: u * 0.95,
            body: u * 1.2,
            large: u * 1.6,
            huge: u * 2.4,
        }
    }
}

impl Renderer {
    pub fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            large_numbers: false,
        }
    }

    fn font(&self, w: Weight) -> Option<&Font> {
        match w {
            Weight::Regular => self.fonts.regular.as_ref(),
            Weight::Bold => self.fonts.bold.as_ref(),
        }
    }

    pub fn measure(&self, s: &str, size: f32, w: Weight) -> f32 {
        let (r, k) = raster(size);
        measure_text(s, self.font(w), r, k).width
    }

    /// Draws `s` with its baseline at `y`. Returns its width.
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, w: Weight, color: Color) -> f32 {
        let (r, k) = raster(size);
        draw_text_ex(
            s,
            x.round(),
            y.round(),
            TextParams {
                font: self.font(w),
                font_size: r,
                font_scale: k,
                color,
                ..Default::default()
            },
        );
        self.measure(s, size, w)
    }

    /// Like `text`, but shrunk if need be to fit `max_w`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_fitted(
        &self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        max_w: f32,
        w: Weight,
        color: Color,
    ) -> f32 {
        let width = self.measure(s, size, w);
        let size = if width > max_w {
            size * max_w / width
        } else {
            size
        };
        self.text(s, x, y, size, w, color)
    }

    /// Centred on `cx`, shrunk if need be to fit `max_w`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_centered(
        &self,
        s: &str,
        cx: f32,
        y: f32,
        size: f32,
        max_w: f32,
        w: Weight,
        color: Color,
    ) {
        let width = self.measure(s, size, w);
        let (size, width) = if width > max_w {
            (size * max_w / width, max_w)
        } else {
            (size, width)
        };
        self.text(s, cx - width / 2.0, y, size, w, color);
    }

    /// Figures that don't jiggle as they change: each digit takes the width of a 0. Drawn
    /// from `x` rightwards; returns the width.
    pub fn figures(&self, s: &str, x: f32, y: f32, size: f32, color: Color) -> f32 {
        let zero = self.measure("0", size, Weight::Bold);
        let mut at = x;
        for ch in s.chars() {
            let mut buf = [0u8; 4];
            let glyph = ch.encode_utf8(&mut buf);
            let w = self.measure(glyph, size, Weight::Bold);
            let slot = if ch.is_ascii_digit() { zero } else { w };
            self.text(glyph, at + (slot - w) / 2.0, y, size, Weight::Bold, color);
            at += slot;
        }
        at - x
    }

    /// The width `figures` would take.
    pub fn figures_width(&self, s: &str, size: f32) -> f32 {
        let zero = self.measure("0", size, Weight::Bold);
        s.chars()
            .map(|ch| {
                if ch.is_ascii_digit() {
                    zero
                } else {
                    let mut buf = [0u8; 4];
                    self.measure(ch.encode_utf8(&mut buf), size, Weight::Bold)
                }
            })
            .sum()
    }

    /// One frame.
    pub fn draw(
        &self,
        game: &Game,
        l: &Layout,
        cam: &Camera,
        view: &View,
        fx: &Fx,
        keeper: &Keeper,
    ) {
        backdrop(l);
        match view.screen {
            Screen::Title => self.draw_title(l, view),
            Screen::Custom => self.draw_custom(l, view),
            Screen::Code => self.draw_code(l, view),
            Screen::Themes => self.draw_themes(l, view, fx, keeper),
            Screen::Stats => self.draw_stats(l, view, keeper),
            Screen::Gallery => self.draw_gallery(l, view, keeper),
            Screen::Play => {
                self.draw_lake(game, l, cam, view, fx);
                self.draw_hud(game, l, view, fx);
                if view.watching {
                    self.draw_watching_hint(game, l, view);
                } else if game.is_paused() {
                    self.draw_pause(l, view);
                } else if game.hint().is_some() {
                    self.draw_hint_line(game, l, cam);
                } else if let Some(t) = game.over_for() {
                    if !view.looking {
                        self.draw_results(game, l, t, view);
                    } else {
                        self.draw_looking_hint(l, view);
                    }
                }
            }
        }
    }
}

// ---------- shapes ----------

pub fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

/// A filled shape from points round its edge, fanned out from `centre`.
pub fn fan(centre: Vec2, points: &[Vec2], color: Color) {
    for i in 0..points.len() {
        draw_triangle(centre, points[i], points[(i + 1) % points.len()], color);
    }
}

/// The corners of `r` cut off by `cut` pixels each (top-left, top-right, bottom-right,
/// bottom-left): eight points, clockwise.
pub fn cut_corners(r: Rect, cut: [f32; 4]) -> [Vec2; 8] {
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    [
        vec2(x0 + cut[0], y0),
        vec2(x1 - cut[1], y0),
        vec2(x1, y0 + cut[1]),
        vec2(x1, y1 - cut[2]),
        vec2(x1 - cut[2], y1),
        vec2(x0 + cut[3], y1),
        vec2(x0, y1 - cut[3]),
        vec2(x0, y0 + cut[0]),
    ]
}

/// A slab with soft corners: a pad of snow, a button. `depth` pixels of `side` show under
/// it, its shadowed thickness.
pub fn slab(r: Rect, corner: f32, depth: f32, top: Color, side: Color) {
    let c = corner.min(r.w / 2.0).min(r.h / 2.0);
    if depth > 0.0 {
        let under = Rect::new(r.x, r.y + depth, r.w, r.h);
        fan(under.center(), &cut_corners(under, [c; 4]), side);
    }
    fan(r.center(), &cut_corners(r, [c; 4]), top);
}

/// A bank of snow round `r`: what frames the lake and the cards.
pub fn bank(r: Rect, thick: f32) {
    let p = pal();
    let outer = Rect::new(
        r.x - thick,
        r.y - thick,
        r.w + 2.0 * thick,
        r.h + 2.0 * thick,
    );
    slab(outer, thick * 0.9, thick * 0.35, p.snow, p.snow_shade);
    // The inside edge is in shadow along the top and left, where the bank stands over the ice.
    draw_rectangle(r.x, r.y, r.w, r.h, p.ice);
}

/// The sky falling to the snowy shore, with a far line of spruces.
fn backdrop(l: &Layout) {
    let p = pal();
    let horizon = l.height * 0.2;
    const BANDS: usize = 16;
    let band = horizon / BANDS as f32;
    for i in 0..BANDS {
        let t = i as f32 / (BANDS - 1) as f32;
        draw_rectangle(
            0.0,
            i as f32 * band,
            l.width,
            band + 1.0,
            mix(p.sky, p.shore, t * t),
        );
    }
    draw_rectangle(0.0, horizon, l.width, l.height - horizon, p.shore);
    // Spruces: narrow triangles of uneven height, standing on the horizon.
    let step = l.unit * 0.9;
    let n = (l.width / step) as i32 + 2;
    for i in 0..n {
        let tall = l.unit * (1.4 + 2.6 * hash(i, 0, 31));
        let wide = step * (0.9 + 0.5 * hash(i, 1, 31));
        let x = i as f32 * step + step * 0.4 * hash(i, 2, 31);
        draw_triangle(
            vec2(x - wide / 2.0, horizon),
            vec2(x + wide / 2.0, horizon),
            vec2(x, horizon - tall),
            p.trees,
        );
    }
    // Their ground: a soft band, so they don't stand on a ruled line.
    draw_rectangle(
        0.0,
        horizon - 1.0,
        l.width,
        l.unit * 0.25,
        alpha(p.trees, 0.6),
    );
}

// ---------- the sprig, used on the board and in the counters ----------

/// A spruce sprig with a ribbon, standing in a `size`-pixel square at `p`. `seed` leans it a
/// little its own way; `opacity` fades it.
pub fn sprig(p: Vec2, size: f32, seed: (i32, i32), opacity: f32) {
    let pl = pal();
    let lean = (hash(seed.0, seed.1, 5) - 0.5) * 0.14;
    let base = p + vec2(size * (0.5 - lean * 0.5), size * 0.88);
    let tip = p + vec2(size * (0.5 + lean * 0.5), size * 0.12);
    let up = tip - base;
    let side = vec2(-up.y, up.x).normalize_or_zero();
    let green = alpha(pl.sprig, opacity);
    let w = (size * 0.075).max(1.2);
    draw_line(base.x, base.y, tip.x, tip.y, w, green);
    // Tiers of needles, wider towards the foot, each drooping a little.
    const TIERS: usize = 4;
    for i in 0..TIERS {
        let t = 0.16 + 0.62 * i as f32 / (TIERS - 1) as f32;
        let at = tip - up * t;
        let reach = size * (0.11 + 0.2 * t);
        let droop = -up.normalize_or_zero() * reach * 0.55;
        for s in [-1.0, 1.0] {
            let end = at + side * s * reach + droop;
            draw_line(at.x, at.y, end.x, end.y, w, green);
        }
    }
    // The ribbon: a short pennant tied a third of the way down, flying to the right.
    let knot = tip - up * 0.3;
    let red = alpha(pl.ribbon, opacity);
    let r = size;
    quad(
        knot + vec2(0.0, -r * 0.07),
        knot + vec2(r * 0.34, -r * 0.13),
        knot + vec2(r * 0.25, 0.0),
        knot + vec2(0.0, r * 0.07),
        red,
    );
    draw_triangle(
        knot + vec2(r * 0.25, 0.0),
        knot + vec2(r * 0.36, r * 0.12),
        knot + vec2(0.0, r * 0.07),
        red,
    );
    draw_circle(knot.x, knot.y, (r * 0.055).max(1.0), red);
}

// ---------- buttons ----------

/// How a button looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// The one lit by the lamp: the obvious way on.
    Main,
    /// A pad of snow.
    Snow,
    /// Swept bare: a switch that's off.
    Bare,
}

impl Renderer {
    /// A button's slab, pressed down a little while the pointer holds it. Returns the
    /// rectangle its label sits in and the label's colour.
    fn button_face(&self, r: Rect, face: Face, a: f32, l: &Layout, view: &View) -> (Rect, Color) {
        let p = pal();
        let depth = l.unit * 0.28;
        let held = view.pressing.is_some_and(|at| r.contains(at));
        let top = if held {
            Rect::new(r.x, r.y + depth * 0.7, r.w, r.h - depth)
        } else {
            Rect::new(r.x, r.y, r.w, r.h - depth)
        };
        let room = if held { depth * 0.3 } else { depth };
        let corner = l.unit * 0.55;
        let ink = match face {
            Face::Main => {
                slab(
                    top,
                    corner,
                    room,
                    alpha(p.lamp, a),
                    alpha(mix(p.lamp, p.on_lamp, 0.45), a),
                );
                p.on_lamp
            }
            Face::Snow => {
                slab(top, corner, room, alpha(p.snow, a), alpha(p.snow_shade, a));
                p.trace
            }
            Face::Bare => {
                // Bare ice with a scored edge: the snow's been swept off.
                slab(top, corner, 0.0, alpha(p.score, 0.55 * a), p.score);
                let inner = Rect::new(top.x + 2.0, top.y + 2.0, top.w - 4.0, top.h - 4.0);
                slab(inner, corner, 0.0, alpha(p.ice_lit, a), p.ice_lit);
                p.frost
            }
        };
        (top, alpha(ink, a))
    }

    /// A button with one line.
    pub fn button(&self, r: Rect, label: &str, face: Face, a: f32, l: &Layout, view: &View) {
        let (top, ink) = self.button_face(r, face, a, l, view);
        let size = (top.h * 0.42).min(Type::of(l).body * 1.1);
        let weight = if face == Face::Main {
            Weight::Bold
        } else {
            Weight::Regular
        };
        let y = top.center().y + size * 0.34;
        self.text_centered(label, top.center().x, y, size, top.w * 0.88, weight, ink);
    }

    /// A button with a name and a smaller line under it.
    #[allow(clippy::too_many_arguments)]
    pub fn button_two(
        &self,
        r: Rect,
        label: &str,
        sub: &str,
        face: Face,
        a: f32,
        l: &Layout,
        view: &View,
    ) {
        let (top, ink) = self.button_face(r, face, a, l, view);
        let ty = Type::of(l);
        let size = (top.h * 0.36).min(ty.body * 1.05);
        let small = (top.h * 0.27).min(ty.small);
        let cx = top.center().x;
        let y = top.center().y - top.h * 0.04;
        self.text_centered(label, cx, y, size, top.w * 0.9, Weight::Bold, ink);
        let soft = alpha(ink, 0.85);
        self.text_centered(
            sub,
            cx,
            y + small * 1.25,
            small,
            top.w * 0.9,
            Weight::Regular,
            soft,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_and_in_range() {
        for i in 0..200 {
            let v = hash(i, i * 3 - 7, 5);
            assert!((0.0..=1.0).contains(&v));
            assert_eq!(v, hash(i, i * 3 - 7, 5));
        }
    }

    #[test]
    fn times_read_as_a_clock() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(59.9), "0:59");
        assert_eq!(format_time(754.2), "12:34");
        assert_eq!(format_time(-3.0), "0:00");
        assert_eq!(format_time_exact(42.37), "0:42.3");
        assert_eq!(format_time_exact(60.0), "1:00.0");
        assert_eq!(format_time_exact(599.99), "9:59.9");
    }

    #[test]
    fn text_is_drawn_from_a_few_sizes_scaled_down() {
        let (r, k) = raster(17.3);
        assert_eq!(r, 20);
        assert!((f32::from(r) * k - 17.3).abs() < 1e-4);
        assert_eq!(raster(24.0), (24, 1.0));
        // Every size a zoom passes through shares a handful of rasters.
        let used: std::collections::HashSet<u16> =
            (0..500).map(|i| raster(10.0 + i as f32 * 0.1).0).collect();
        assert!(used.len() <= 9, "{used:?}");
        // Beyond the largest it's scaled up, rather than a new raster made.
        assert_eq!(raster(256.0), (128, 2.0));
        assert_eq!(raster(0.0).0, 12);
    }

    #[test]
    fn cut_corners_go_round_clockwise_inside_the_rect() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        let pts = cut_corners(r, [5.0, 6.0, 7.0, 8.0]);
        assert!(pts
            .iter()
            .all(|p| r.contains(*p) || p.x == r.right() || p.y == r.bottom()));
        assert_eq!(pts[0], vec2(15.0, 20.0));
        assert_eq!(pts[3], vec2(110.0, 63.0));
        assert_eq!(pts[7], vec2(10.0, 25.0));
    }
}
