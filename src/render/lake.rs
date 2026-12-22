//! The lake: the board, cell by cell. Snow on what's covered, scored ice with its number on
//! what's swept, sprigs on what's marked, and holes where the ice gave way.

use macroquad::prelude::*;

use super::{bank, cut_corners, fan, hash, pal, sprig, Renderer, View, Weight};
use crate::camera::Camera;
use crate::core::field::neighbours;
use crate::core::{Cell, Game, Phase};
use crate::fx::Fx;
use crate::layout::Layout;
use crate::theme::{alpha, mix};

/// Limits drawing to `r`, or lifts the limit.
fn clip(r: Option<Rect>) {
    let k = screen_dpi_scale();
    let px = |v: f32| (v * k).round() as i32;
    // SAFETY: called on the render thread between frames' draws, as macroquad requires; the
    // context is only used for this one call.
    unsafe {
        get_internal_gl()
            .quad_gl
            .scissor(r.map(|r| (px(r.x), px(r.y), px(r.w), px(r.h))));
    }
}

/// How thick the bank of snow round the lake is, in pixels.
pub fn bank_width(l: &Layout) -> f32 {
    l.unit * 0.6
}

/// The cell's own seed for its small irregularities.
fn seed(cols: usize, i: usize) -> (i32, i32) {
    ((i % cols) as i32, (i / cols) as i32)
}

/// A pad of snow on a covered cell: its shadowed side showing along the right and the
/// bottom, its corners softened each a little differently.
pub fn snow_pad(p: Vec2, s: f32, seed: (i32, i32), tint: Option<(Color, f32)>) {
    snow_left(p, s, seed, tint, 1.0);
}

/// A pad of snow with only `left` of it still there, 1 to 0: it thins and draws in as the
/// broom takes it.
fn snow_left(p: Vec2, s: f32, seed: (i32, i32), tint: Option<(Color, f32)>, left: f32) {
    let pl = pal();
    let whole = left >= 1.0;
    // Swept from the edges in: what's left sits in the middle of the cell.
    let (p, s0, s) = (
        p + Vec2::splat(s * (1.0 - left) * 0.3),
        s,
        s * (0.4 + 0.6 * left),
    );
    if whole {
        draw_rectangle(p.x, p.y, s, s, pl.snow_shade);
    }
    let (near, far) = (s0 * 0.025, s0 * 0.1 * left);
    let top = Rect::new(p.x + near, p.y + near, s - near - far, s - near - far);
    let cut = |k: u32| s * (0.1 + 0.1 * hash(seed.0, seed.1, k));
    let mut face = pl.snow;
    if let Some((c, t)) = tint {
        face = mix(face, c, t);
    }
    fan(
        top.center(),
        &cut_corners(top, [cut(1), cut(2), cut(3), cut(4)]),
        alpha(face, left.min(1.0).powf(0.6)),
    );
    // A dimple or two, so a field of snow isn't a grid of blanks.
    if whole && s > 14.0 {
        let at = p + vec2(
            0.25 + 0.4 * hash(seed.0, seed.1, 6),
            0.3 + 0.35 * hash(seed.0, seed.1, 7),
        ) * s;
        draw_circle(at.x, at.y, s * 0.035, alpha(pl.snow_shade, 0.55));
    }
}

/// Swept ice under an open cell: a lighter patch here and there, on bare ice a bubble or a
/// hairline crack, scored lines to count by, and the shadow of any snow above or to the left.
fn ice(p: Vec2, s: f32, seed: (i32, i32), bare: bool, shade_top: bool, shade_left: bool) {
    let pl = pal();
    let lit = hash(seed.0, seed.1, 8);
    if lit > 0.55 {
        draw_rectangle(p.x, p.y, s, s, alpha(pl.ice_lit, (lit - 0.55) * 2.0));
    }
    let line = (s * 0.03).max(1.0);
    let scored = alpha(pl.score, 0.45);
    draw_rectangle(p.x + s - line, p.y, line, s, scored);
    draw_rectangle(p.x, p.y + s - line, s, line, scored);
    // Only where there's no number to read.
    if bare && s > 18.0 {
        let k = hash(seed.0, seed.1, 9);
        if k > 0.86 {
            // A hairline crack across a corner.
            let a = p + vec2(hash(seed.0, seed.1, 10), 0.08) * s;
            let b = p + vec2(0.45, 0.5 + 0.3 * hash(seed.0, seed.1, 11)) * s;
            let c = p + vec2(0.92, 0.4 + 0.5 * hash(seed.0, seed.1, 12)) * s;
            let w = (s * 0.02).max(1.0);
            draw_line(a.x, a.y, b.x, b.y, w, alpha(pl.score, 0.7));
            draw_line(b.x, b.y, c.x, c.y, w, alpha(pl.score, 0.7));
        } else if k < 0.16 {
            // Bubbles frozen in on their way up.
            for j in 0..2 {
                let at = p + vec2(
                    0.2 + 0.6 * hash(seed.0, seed.1, 13 + j),
                    0.2 + 0.6 * hash(seed.0, seed.1, 15 + j),
                ) * s;
                draw_circle_lines(
                    at.x,
                    at.y,
                    s * (0.03 + 0.02 * j as f32),
                    1.0,
                    alpha(pl.frost, 0.22),
                );
            }
        }
    }
    // Snow stands above the ice and the light is from the upper left.
    let dark = Color::new(0.0, 0.0, 0.0, 0.2);
    if shade_top {
        draw_rectangle(p.x, p.y, s, s * 0.16, dark);
        draw_rectangle(p.x, p.y, s, s * 0.07, dark);
    }
    if shade_left {
        draw_rectangle(p.x, p.y, s * 0.12, s, dark);
        draw_rectangle(p.x, p.y, s * 0.05, s, dark);
    }
}

/// Where the ice gave way: a jagged pale rim round black water. The one that was stepped
/// on is larger, with a lamp-coloured rim.
pub fn hole(p: Vec2, s: f32, seed: (i32, i32), hit: bool, opacity: f32) {
    let pl = pal();
    let c = p + Vec2::splat(s / 2.0);
    let reach = s * if hit { 0.43 } else { 0.35 };
    const POINTS: usize = 9;
    let edge = |scale: f32| -> [Vec2; POINTS] {
        std::array::from_fn(|k| {
            let a =
                k as f32 / POINTS as f32 * std::f32::consts::TAU + hash(seed.0, seed.1, 20) * 3.0;
            let r = reach * (0.78 + 0.3 * hash(seed.0, seed.1, 21 + k as u32)) * scale;
            c + vec2(a.cos(), a.sin()) * r
        })
    };
    let rim = if hit {
        pl.lamp
    } else {
        mix(pl.frost, pl.ice, 0.25)
    };
    fan(c, &edge(1.0), alpha(rim, opacity));
    fan(c, &edge(0.74), alpha(pl.water, opacity));
    // A glint on the water.
    let w = (s * 0.035).max(1.0);
    let (a, b) = (c + vec2(-0.3, -0.2) * reach, c + vec2(0.08, -0.34) * reach);
    draw_line(a.x, a.y, b.x, b.y, w, alpha(pl.frost, 0.5 * opacity));
}

/// Cracks running out from a hole at `c`, as far as `reach` pixels: `grown` of the way, 0 to 1.
pub fn cracks(c: Vec2, s: f32, reach: f32, seed: (i32, i32), grown: f32) {
    let pl = pal();
    const ARMS: usize = 6;
    const JOINTS: usize = 5;
    let w = (s * 0.04).max(1.0);
    for arm in 0..ARMS {
        let mut angle =
            arm as f32 / ARMS as f32 * std::f32::consts::TAU + hash(seed.0, seed.1, 40) * 6.0;
        let mut at = c;
        let length = reach * (0.55 + 0.45 * hash(seed.0, seed.1, 41 + arm as u32)) * grown;
        for j in 0..JOINTS {
            angle += (hash(seed.0 + arm as i32, seed.1 + j as i32, 50) - 0.5) * 0.9;
            let next = at + vec2(angle.cos(), angle.sin()) * length / JOINTS as f32;
            // Fainter and finer towards the tip.
            let k = 1.0 - j as f32 / JOINTS as f32;
            draw_line(
                at.x,
                at.y,
                next.x,
                next.y,
                w * (0.5 + 0.5 * k),
                alpha(pl.frost, 0.2 + 0.45 * k),
            );
            at = next;
        }
    }
}

/// The line a skater leaves across a cleared lake: one long easy curve with a loop in it,
/// drawn as far as `t` (0 to 1) of the way. Each lake's is its own.
fn skate_line(board: Rect, s: f32, seed: u64, t: f32) {
    let pl = pal();
    let k = (seed % 997) as i32;
    let (phase, lean) = (hash(k, 1, 60) * 6.0, 0.6 + 0.8 * hash(k, 2, 61));
    let at = |u: f32| {
        // Across the lake, swinging up and down, with one loop two-thirds of the way.
        let x = board.x + board.w * (0.04 + 0.92 * u);
        let swing = (u * std::f32::consts::TAU * lean + phase).sin() * 0.3;
        let turn = ((u - 0.66) / 0.09).clamp(-1.0, 1.0) * std::f32::consts::PI;
        let r = board.h.min(board.w) * 0.09 * (1.0 - (turn / std::f32::consts::PI).abs());
        vec2(
            x + r * turn.sin(),
            board.y + board.h * (0.5 + swing) - r * (1.0 + turn.cos()) * 0.5,
        )
    };
    let steps = 120;
    let w = (s * 0.05).max(1.5);
    let upto = (t.clamp(0.0, 1.0) * steps as f32) as usize;
    for i in 0..upto {
        let (a, b) = (
            at(i as f32 / steps as f32),
            at((i + 1) as f32 / steps as f32),
        );
        // The blade bites and lifts: the line is a little uneven.
        let bite = 0.35 + 0.25 * hash(i as i32, k, 62);
        draw_line(a.x, a.y, b.x, b.y, w, alpha(pl.frost, bite));
    }
}

/// A cross through a sprig that marked sound ice.
fn cross(p: Vec2, s: f32) {
    let pl = pal();
    let (a, b) = (s * 0.18, s * 0.82);
    let w = (s * 0.1).max(2.0);
    // A snow-coloured edge under the cross keeps it clear of the sprig behind it.
    for (width, c) in [(w * 1.7, pl.snow), (w, pl.ribbon)] {
        draw_line(p.x + a, p.y + a, p.x + b, p.y + b, width, c);
        draw_line(p.x + b, p.y + a, p.x + a, p.y + b, width, c);
    }
}

impl Renderer {
    /// A number scored into the ice at `p`.
    pub(super) fn number(&self, n: u8, p: Vec2, s: f32) {
        if n == 0 {
            return;
        }
        let size = s * if self.large_numbers { 0.98 } else { 0.68 };
        let c = pal().numbers[usize::from(n - 1).min(7)];
        let mut buf = [0u8; 4];
        let glyph = char::from(b'0' + n).encode_utf8(&mut buf);
        let w = self.measure(glyph, size, Weight::Bold);
        self.text(
            glyph,
            p.x + (s - w) / 2.0,
            p.y + s / 2.0 + size * 0.345,
            size,
            Weight::Bold,
            c,
        );
    }

    /// A question mark drawn in the snow.
    fn question(&self, p: Vec2, s: f32) {
        let size = s * 0.62;
        let w = self.measure("?", size, Weight::Bold);
        self.text(
            "?",
            p.x + (s - w) / 2.0 - s * 0.03,
            p.y + s / 2.0 + size * 0.33,
            size,
            Weight::Bold,
            pal().trace,
        );
    }

    pub(super) fn draw_lake(&self, game: &Game, l: &Layout, cam: &Camera, view: &View, fx: &Fx) {
        let pl = pal();
        // The bank frames what shows of the lake, and nothing on the ice reaches past it: not
        // a crack, not half a cell when zoomed in.
        let shown = cam.shown();
        bank(shown, bank_width(l));
        clip(Some(shown));
        let (cols, s) = (cam.cols, cam.cell);
        let (x0, y0, x1, y1) = cam.visible();
        let lost = matches!(game.phase, Phase::Lost(_));
        let under = game.revealed();
        // Paused, the whole lake is under snow: no studying it with the clock stopped.
        let paused = game.is_paused();
        // A mine nobody marked shows as a hole once the game is lost.
        // It stays under its snow until its turn comes to open.
        let holed = |i: usize| {
            lost && game.cell(i) != Cell::Flagged
                && under.is_some_and(|f| f.is_mine(i))
                && fx.hole(i) > 0.0
        };
        let snowy = |i: usize| paused || (game.cell(i) != Cell::Open && !holed(i));
        // For the shadow snow throws on the ice beside it: a cell half swept still throws one.
        let stands = |i: usize| snowy(i) || fx.cover(i) > 0.5;
        // The cells a press on a number would sweep: shown pressed, as the classic game does.
        let chord_of = view.pressed.filter(|&i| game.cell(i) == Cell::Open);
        let in_chord =
            |i: usize| chord_of.is_some_and(|c| neighbours(cam.cols, cam.rows, c).any(|j| j == i));
        let mut holes = Vec::new();
        let mut numbers = Vec::new();
        let mut sweeping = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * cols + x;
                let p = cam.pos(x as f32, y as f32);
                let sd = seed(cols, i);
                if snowy(i) {
                    let pressed = !paused
                        && !game.is_over()
                        && game.cell(i) != Cell::Flagged
                        && (view.pressed == Some(i) || in_chord(i));
                    let flash = fx.flash(i);
                    let tint = if pressed {
                        Some((pl.snow_shade, 0.75))
                    } else if flash > 0.0 && !paused {
                        // A number that can't be swept round yet points at what's in the way.
                        Some((pl.ribbon, 0.4 * flash))
                    } else if view.hover == Some(i) && !paused && !game.is_over() {
                        Some((pl.lamp, 0.22))
                    } else {
                        None
                    };
                    snow_pad(p, s, sd, tint);
                    if let Some(h) = view.hold.filter(|_| pressed && view.pressed == Some(i)) {
                        // A resting finger: a ring closes round the cell as the sprig nears.
                        // It starts late, so a plain tap never shows it.
                        let h = ((h - 0.3) / 0.7).clamp(0.0, 1.0);
                        let c = p + Vec2::splat(s / 2.0);
                        let w = (s * 0.09).max(2.0);
                        draw_arc(c.x, c.y, 24, s * 0.36, -90.0, w, 360.0 * h, pl.sprig);
                    }
                    if paused {
                        continue;
                    }
                    match game.cell(i) {
                        Cell::Flagged => {
                            // It springs up from where it stands in the snow.
                            let k = fx.sprig(i);
                            if k > 0.0 {
                                let foot = p + vec2(s * (1.0 - k) / 2.0, s * (1.0 - k) * 0.9);
                                sprig(foot, s * k, sd, 1.0);
                            }
                            if lost && under.is_some_and(|f| !f.is_mine(i)) && fx.cracks() >= 1.0 {
                                cross(p, s);
                            }
                        }
                        Cell::Questioned => self.question(p, s),
                        _ => {}
                    }
                    if game.start() == Some(i) {
                        // Where the daily lake is begun: a ring of lamplight on the snow.
                        let c = p + Vec2::splat(s / 2.0);
                        draw_circle_lines(c.x, c.y, s * 0.3, (s * 0.09).max(2.0), pl.lamp);
                        draw_circle(c.x, c.y, s * 0.09, pl.lamp);
                    }
                } else {
                    let above = y > 0 && stands(i - cols);
                    let left = x > 0 && stands(i - 1);
                    ice(p, s, sd, game.number(i) == Some(0), above, left);
                    if holed(i) {
                        holes.push(i);
                    } else if let Some(n) = game.number(i) {
                        numbers.push((n, p));
                    }
                    let cover = fx.cover(i);
                    if cover > 0.0 {
                        sweeping.push((p, sd, cover));
                    }
                }
            }
        }
        // The cracks and the skater's line run under the numbers, which must stay readable;
        // snow still being swept lies over them; and the holes go over everything else.
        for &i in holes.iter().filter(|&&i| game.was_hit(i)) {
            let c = cam.cell_pos(i) + Vec2::splat(s / 2.0);
            cracks(c, s, s * 3.2, seed(cols, i), fx.cracks());
        }
        if let Some(t) = fx.skate().filter(|_| !paused) {
            skate_line(cam.board(), s, game.seed, t);
        }
        for (n, p) in numbers {
            self.number(n, p, s);
        }
        for (p, sd, cover) in sweeping {
            snow_left(p, s, sd, None, cover);
        }
        for &i in &holes {
            // It opens from its middle.
            let k = fx.hole(i);
            let p = cam.cell_pos(i) + Vec2::splat(s * (1.0 - k) / 2.0);
            hole(p, s * k, seed(cols, i), game.was_hit(i), k.min(1.0));
        }
        if let Some(h) = game.hint().filter(|_| !paused && !game.is_over()) {
            // A hint: lamplight on the numbers that prove it, and a ring on the cell.
            for &i in &h.numbers {
                let r = cam.cell_rect(i);
                // A frame and no tint, which would dim the number itself.
                let w = (s * 0.08).max(2.0);
                draw_rectangle_lines(r.x, r.y, r.w, r.h, w * 2.0, pl.lamp);
            }
            let c = cam.cell_pos(h.cell) + Vec2::splat(s / 2.0);
            // Dark under the lamp's colour, which is faint on snow.
            let w = (s * 0.1).max(2.0);
            draw_circle_lines(c.x, c.y, s * 0.33, w * 1.9, pl.trace);
            draw_circle_lines(c.x, c.y, s * 0.33 + w * 0.45, w, pl.lamp);
        }
        if let Some(i) = view.cursor.filter(|_| !paused) {
            // The keyboard's cursor: a lamp-lit frame.
            let r = cam.cell_rect(i);
            let w = (s * 0.09).max(2.0);
            draw_rectangle_lines(
                r.x + w / 2.0,
                r.y + w / 2.0,
                r.w - w,
                r.h - w,
                w * 2.0,
                pl.lamp,
            );
        }
        clip(None);
    }
}
