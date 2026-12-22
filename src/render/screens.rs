//! The counters round the lake, and the cards laid over it: the title, a custom board, the
//! pause screen and the results.

use macroquad::prelude::*;

use super::lake::snow_pad;
use super::{
    bank, format_time, format_time_exact, pal, slab, sprig, Face, Renderer, Type, View, Weight,
};
use crate::camera::Camera;
use crate::core::code::{spaced, Code};
use crate::core::daily::format_day;
use crate::core::hint::Hint;
use crate::core::{score, Difficulty, Game, Phase, Spec};
use crate::fx::Fx;
use crate::layout::{Button, CodeItem, CustomItem, Layout, ResultItem, TitleItem};
use crate::theme::alpha;

/// Seconds after the end before the results card comes in: time to see what happened.
pub const RESULTS_DELAY: f32 = 1.4;

/// The name, in cells: each letter five rows high, swept out of the snow.
const NAME: [&str; 5] = [
    "### ### ##  #  #",
    "#    #  # # ## #",
    "##   #  ##  # ##",
    "#    #  # # #  #",
    "#   ### # # #  #",
];

/// `9 × 9, 10 mines`.
fn describe(spec: Spec) -> String {
    format!("{} × {}, {} mines", spec.width, spec.height, spec.mines)
}

/// The line on the title's daily button: the day, and the run of days cleared.
pub fn daily_line(today: u64, streak: u32, done: bool) -> String {
    let day = format_day(today);
    let days = |n: u32| if n == 1 { "day" } else { "days" };
    match (streak, done) {
        (0, _) => format!("{day}, one for everyone"),
        (n, true) => format!("Cleared, {n} {} in a row", days(n)),
        (n, false) => format!("{day}, {n} {} in a row", days(n)),
    }
}

/// What a hint says under the lit cells.
pub fn hint_line(h: &Hint) -> String {
    let n = h.numbers.len();
    let mines = |n: usize| match n {
        1 => "the last mine".to_owned(),
        n => format!("the last {n} mines"),
    };
    match (h.left, n) {
        (Some(0), _) => "Safe: every mine is accounted for".to_owned(),
        (Some(left), 0) => format!("Safe: {} can only be elsewhere", mines(left)),
        (Some(left), 1) => format!("Safe: the lit number leaves no room for {}", mines(left)),
        (Some(left), _) => format!("Safe: the lit numbers take up {}", mines(left)),
        (None, 1) => "Safe: the lit number has all its mines".to_owned(),
        (None, 2) => "Safe: the two lit numbers prove it".to_owned(),
        (None, n) => format!("Safe: the {n} lit numbers prove it together"),
    }
}

/// How far this game is, as a line filling up, and how far the best one was at the same time,
/// as a post on it with a ribbon's colour.
fn race_line(r: Rect, swept: f32, rival: f32, l: &Layout) {
    let p = pal();
    draw_rectangle(r.x, r.y, r.w, r.h, alpha(p.ink, 0.22));
    draw_rectangle(r.x, r.y, r.w * swept.clamp(0.0, 1.0), r.h, p.ink);
    let (w, h) = (l.unit * 0.3, r.h * 2.8);
    let x = r.x + (r.w - w) * rival.clamp(0.0, 1.0);
    let edge = (l.unit * 0.07).max(1.0);
    let post = Rect::new(x, r.center().y - h / 2.0, w, h);
    // An edge of shore keeps it apart from the line it stands on.
    draw_rectangle(
        post.x - edge,
        post.y - edge,
        post.w + 2.0 * edge,
        post.h + 2.0 * edge,
        p.shore,
    );
    draw_rectangle(post.x, post.y, post.w, post.h, p.ribbon);
}

impl Renderer {
    /// A card over the lake: bare ice in a bank of snow.
    pub(super) fn card(&self, r: Rect, l: &Layout) {
        bank(r, l.unit * 0.6);
    }

    /// A card's heading, centred, with an optional smaller line under it.
    pub(super) fn heading(&self, card: Rect, text: &str, sub: Option<&str>, l: &Layout) {
        let ty = Type::of(l);
        let p = pal();
        let cx = card.center().x;
        let y = l.heading_y(card);
        self.text_centered(text, cx, y, ty.huge, card.w * 0.86, Weight::Bold, p.frost);
        if let Some(sub) = sub {
            let soft = alpha(p.frost, 0.8);
            self.text_centered(
                sub,
                cx,
                y + ty.body * 1.5,
                ty.body,
                card.w * 0.86,
                Weight::Regular,
                soft,
            );
        }
    }

    /// Rows of `label   value` down a card, the value at the right, a scored line under each.
    fn rows(&self, card: Rect, top: f32, rows: &[(&str, String)], l: &Layout) {
        let ty = Type::of(l);
        let p = pal();
        let pad = l.unit * 2.2;
        let (x0, x1) = (card.x + pad, card.right() - pad);
        let step = l.unit * 1.75;
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = top + (i as f32 + 0.7) * step;
            // The first row is the one that matters most.
            let (size, weight) = if i == 0 {
                (ty.large, Weight::Bold)
            } else {
                (ty.body, Weight::Regular)
            };
            self.text(label, x0, y, size, weight, p.frost);
            let w = self.measure(value, size, weight);
            self.text(value, x1 - w, y, size, weight, p.frost);
            draw_rectangle(x0, y + step * 0.26, x1 - x0, 1.0, alpha(p.score, 0.7));
        }
    }

    // ---------- the counters ----------

    pub(super) fn draw_hud(&self, game: &Game, l: &Layout, view: &View, fx: &Fx) {
        let ty = Type::of(l);
        let p = pal();
        let h = l.hud;
        let left = fx.mines_left().to_string();
        let time = format_time(game.time);
        let big = l.unit * 2.5;
        if l.tall {
            // A bar: sprigs left, the time in the middle, the pause button at the end.
            let base = h.y + h.h / 2.0 + big * 0.34;
            let icon = big * 1.05;
            // At the end away from the pause button, whichever that is.
            let x = if l.left_handed {
                h.right() - icon * 1.05 - self.figures_width(&left, big)
            } else {
                h.x
            };
            sprig(vec2(x, h.y + (h.h - icon) / 2.0), icon, (3, 1), 1.0);
            self.figures(&left, x + icon * 1.05, base, big, p.ink);
            let w = self.figures_width(&time, big);
            // Centred between the counter and the pause button when there's room.
            let counter = icon * 1.05 + self.figures_width("99", big);
            let cx = match (l.mode.is_some(), l.left_handed) {
                (true, false) => (h.x + l.pause.x) / 2.0,
                (true, true) => (l.pause.right() + h.right()) / 2.0,
                // Show me is up here too, so there's less room: between the two of them.
                (false, false) => (h.x + counter + l.hint.x) / 2.0,
                (false, true) => (l.hint.right() + h.right() - counter) / 2.0,
            };
            self.figures(&time, cx - w / 2.0, base, big, p.ink);
            let label = match view.best {
                _ if game.assisted => Some("assisted".to_owned()),
                best => best.map(|b| format!("best {}", format_time_exact(b))),
            };
            if let Some(rival) = view.rival {
                race_line(l.race_line(), game.swept(), rival, l);
            }
            if let Some(label) = label {
                let soft = alpha(p.ink, 0.75);
                let y = base + ty.small * 1.15;
                self.text_centered(&label, cx, y, ty.small, w * 1.6, Weight::Regular, soft);
            }
        } else {
            let fit = |text: &str, y: f32, size: f32, w: Weight, c: Color| {
                self.text_fitted(text, h.x, y, size, h.w, w, c);
            };
            let soft = alpha(p.ink, 0.75);
            let mut y = h.y + ty.huge;
            fit("Firn", y, ty.huge * 1.15, Weight::Bold, p.ink);
            y += ty.body * 1.7;
            fit(game.difficulty.name(), y, ty.body, Weight::Bold, p.ink);
            y += ty.small * 1.4;
            fit(&describe(game.spec), y, ty.small, Weight::Regular, soft);
            if game.difficulty == Difficulty::Daily {
                y += ty.small * 1.4;
                fit(&format_day(view.today), y, ty.small, Weight::Regular, soft);
            }

            y += l.unit * 4.2;
            let icon = big * 1.05;
            sprig(vec2(h.x - icon * 0.1, y - icon * 0.86), icon, (3, 1), 1.0);
            self.figures(&left, h.x + icon * 0.95, y, big, p.ink);
            y += ty.small * 1.5;
            fit("sprigs left", y, ty.small, Weight::Regular, soft);

            y += l.unit * 3.6;
            self.figures(&time, h.x, y, big, p.ink);
            y += ty.small * 1.5;
            let label = match view.best {
                _ if game.assisted => "time · assisted".to_owned(),
                Some(best) => format!("time · best {}", format_time_exact(best)),
                None => "time".to_owned(),
            };
            fit(&label, y, ty.small, Weight::Regular, soft);
            if let Some(rival) = view.rival {
                y += l.unit * 1.3;
                race_line(
                    Rect::new(h.x, y, h.w, l.unit * 0.24),
                    game.swept(),
                    rival,
                    l,
                );
                y += ty.small * 1.7;
                let percent = |v: f32| (v * 100.0).floor();
                let text = format!(
                    "you {:.0} % · your best {:.0} %",
                    percent(game.swept()),
                    percent(rival)
                );
                fit(&text, y, ty.small, Weight::Regular, soft);
            }

            let lines: &[&str] = if view.watching {
                &[]
            } else if game.start().is_some() && game.difficulty == Difficulty::Daily {
                &[
                    "Begin at the lit patch:",
                    "it's the same lake for",
                    "everyone today.",
                ]
            } else if game.start().is_some() {
                &[
                    "Begin at the lit patch:",
                    "it's the lake the code",
                    "was made on.",
                ]
            } else if view.touch {
                &[
                    "Tap to sweep",
                    "Hold to mark",
                    "Tap a number to",
                    "sweep round it",
                ]
            } else {
                &[
                    "Click  Sweep",
                    "Right click  Mark",
                    "Click a number  Sweep round it",
                    "Arrows, Space, F  The same",
                    "Wheel  Zoom",
                    "H  Show me",
                    "Esc  Pause",
                ]
            };
            let top = l.mode.map_or(l.pause.y, |m| m.y);
            let mut y = top - l.unit * 1.2 - lines.len().saturating_sub(1) as f32 * ty.small * 1.35;
            for line in lines {
                fit(line, y, ty.small, Weight::Regular, soft);
                y += ty.small * 1.35;
            }
        }
        if view.watching {
            return;
        }
        if !game.is_over() {
            self.pause_button(l, game.is_paused(), view);
            // There's nothing to show before the first sweep.
            let ready = game.phase == Phase::Ready || game.is_paused();
            let face = if ready { Face::Bare } else { Face::Snow };
            self.button(l.hint, "Show me", face, 1.0, l, view);
        }
        if let Some([sweep, mark]) = l.mode_halves() {
            self.mode_switch(l, sweep, mark, view);
        }
    }

    /// Why the lit cell is safe, across the top or the bottom of the lake, whichever hides less
    /// of the proof.
    pub(super) fn draw_hint_line(&self, game: &Game, l: &Layout, cam: &Camera) {
        let Some(h) = game.hint() else {
            return;
        };
        let p = pal();
        let text = hint_line(h);
        let size = Type::of(l).body;
        let shown = cam.shown();
        let w = (self.measure(&text, size, Weight::Bold) + l.unit * 2.0).min(l.lake.w);
        let high = size * 2.0;
        let at = |y: f32| Rect::new(shown.center().x - w / 2.0, y, w, high);
        let (top, foot) = (
            at(shown.y + l.unit * 0.4),
            at(shown.bottom() - high - l.unit * 0.4),
        );
        // Where it hides less of what it's about; else away from the cell.
        let hides = |r: Rect| {
            let lit = h.numbers.iter().chain([&h.cell]);
            lit.filter(|&&i| cam.cell_rect(i).overlaps(&r)).count()
        };
        let low = cam.cell_rect(h.cell).center().y > shown.center().y;
        let r = match hides(top).cmp(&hides(foot)) {
            std::cmp::Ordering::Less => top,
            std::cmp::Ordering::Greater => foot,
            std::cmp::Ordering::Equal if low => top,
            std::cmp::Ordering::Equal => foot,
        };
        // Kept on the screen when the lake is narrower than the words.
        let x = r.x.clamp(
            l.unit * 0.4,
            (l.width - r.w - l.unit * 0.4).max(l.unit * 0.4),
        );
        let r = Rect { x, ..r };
        slab(
            r,
            l.unit * 0.5,
            l.unit * 0.2,
            p.lamp,
            crate::theme::mix(p.lamp, p.on_lamp, 0.45),
        );
        self.text_centered(
            &text,
            r.center().x,
            r.center().y + size * 0.34,
            size,
            r.w - l.unit,
            Weight::Bold,
            p.on_lamp,
        );
    }

    /// A pad of snow with two bars drawn in it, or a play mark while paused.
    fn pause_button(&self, l: &Layout, paused: bool, view: &View) {
        let p = pal();
        let r = l.pause;
        let (top, ink) = self.button_face(r, Face::Snow, 1.0, l, view);
        let c = top.center();
        let s = top.h.min(top.w) * 0.17;
        if paused {
            draw_triangle(
                c + vec2(-s * 0.8, -s * 1.2),
                c + vec2(-s * 0.8, s * 1.2),
                c + vec2(s * 1.3, 0.0),
                ink,
            );
        } else {
            draw_rectangle(c.x - s * 1.15, c.y - s * 1.2, s * 0.8, s * 2.4, ink);
            draw_rectangle(c.x + s * 0.35, c.y - s * 1.2, s * 0.8, s * 2.4, ink);
        }
        let _ = p;
    }

    /// The Sweep / Mark switch: one pad of snow, the half in use lit by the lamp.
    fn mode_switch(&self, l: &Layout, sweep: Rect, mark: Rect, view: &View) {
        let p = pal();
        let whole = Rect::new(sweep.x.min(mark.x), sweep.y, sweep.w + mark.w, sweep.h);
        let depth = l.unit * 0.28;
        let top = Rect::new(whole.x, whole.y, whole.w, whole.h - depth);
        slab(top, l.unit * 0.55, depth, p.snow, p.snow_shade);
        let lit = if view.marking { mark } else { sweep };
        let inset = l.unit * 0.25;
        let on = Rect::new(
            lit.x + inset,
            lit.y + inset,
            lit.w - 2.0 * inset,
            lit.h - depth - 2.0 * inset,
        );
        slab(on, l.unit * 0.4, 0.0, p.lamp, p.lamp);
        let size = (top.h * 0.4).min(Type::of(l).body * 1.1);
        for (r, label, active) in [
            (sweep, "Sweep", !view.marking),
            (mark, "Mark", view.marking),
        ] {
            let ink = if active { p.on_lamp } else { p.trace };
            let weight = if active {
                Weight::Bold
            } else {
                Weight::Regular
            };
            let cy = r.y + (r.h - depth) / 2.0;
            self.text_centered(
                label,
                r.center().x,
                cy + size * 0.34,
                size,
                r.w * 0.8,
                weight,
                ink,
            );
        }
    }

    // ---------- the title ----------

    /// The name, swept out of a field of snow letter by letter.
    fn title_art(&self, r: Rect, t: f32, reduced: bool) {
        let p = pal();
        let (cols, rows) = (18usize, 7usize);
        let s = r.w / cols as f32;
        draw_rectangle(r.x, r.y, r.w, s * rows as f32, p.ice);
        for y in 0..rows {
            for x in 0..cols {
                let at = vec2(r.x + x as f32 * s, r.y + y as f32 * s);
                let letter = (1..=5).contains(&y)
                    && (1..=16).contains(&x)
                    && NAME[y - 1].as_bytes()[x - 1] == b'#';
                // Each column of the name is swept a moment after the one before.
                let swept = letter && (reduced || t > 0.25 + x as f32 * 0.05);
                if swept {
                    let line = (s * 0.04).max(1.0);
                    draw_rectangle(at.x + s - line, at.y, line, s, alpha(p.score, 0.45));
                    draw_rectangle(at.x, at.y + s - line, s, line, alpha(p.score, 0.45));
                } else {
                    snow_pad(at, s, (x as i32 + 60, y as i32 + 60), None);
                }
            }
        }
        // One sprig, where a warden would have stood it.
        sprig(vec2(r.x + 16.0 * s, r.y), s, (7, 7), 1.0);
    }

    pub(super) fn draw_title(&self, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let p = pal();
        let card = l.title_card();
        self.card(card, l);
        self.title_art(l.title_art(), view.title_time, view.reduced);
        let any = Spec::new(9, 9, 10);
        for (item, r) in l.title_buttons() {
            let difficulty = match item {
                TitleItem::Beginner => Some(Difficulty::Beginner),
                TitleItem::Intermediate => Some(Difficulty::Intermediate),
                TitleItem::Expert => Some(Difficulty::Expert),
                TitleItem::Custom => Some(Difficulty::Custom),
                TitleItem::HardIntermediate => Some(Difficulty::HardIntermediate),
                TitleItem::HardExpert => Some(Difficulty::HardExpert),
                TitleItem::Daily => Some(Difficulty::Daily),
                _ => None,
            };
            // The one Enter starts is lit.
            let face = if difficulty == Some(view.last) {
                Face::Main
            } else {
                Face::Snow
            };
            match (item, difficulty) {
                (TitleItem::Custom, _) => {
                    self.button_two(r, "Custom", &describe(view.custom), face, 1.0, l, view)
                }
                (TitleItem::Daily, _) => {
                    let sub = daily_line(view.today, view.daily_streak, view.daily_done);
                    self.button_two(r, "Daily", &sub, face, 1.0, l, view)
                }
                (TitleItem::Code, _) => {
                    let sub = "A lake someone sent you";
                    self.button_two(r, "Play a code", sub, Face::Snow, 1.0, l, view)
                }
                (_, Some(d)) => {
                    let spec = d.spec(any, l.tall);
                    self.button_two(r, d.name(), &describe(spec), face, 1.0, l, view)
                }
                (TitleItem::Gallery, _) => self.button(r, "Gallery", Face::Snow, 1.0, l, view),
                (TitleItem::Themes, _) => self.button(r, "Themes", Face::Snow, 1.0, l, view),
                // The old app's records came by themselves: say so once.
                _ if view.brought > 0 => {
                    let sub = match view.brought {
                        1 => "1 old game added".to_owned(),
                        n => format!("{n} old games added"),
                    };
                    self.button_two(r, "Stats", &sub, Face::Snow, 1.0, l, view)
                }
                _ => self.button(r, "Stats", Face::Snow, 1.0, l, view),
            }
        }
        let version = concat!("This is ", env!("CARGO_PKG_VERSION"));
        let sub = if view.no_browser {
            "No browser to open"
        } else {
            version
        };
        let updates = crate::platform::UPDATES.0;
        self.button_two(l.updates(), updates, sub, Face::Snow, 1.0, l, view);
        if !l.tall {
            // The shore stays quiet: the name, what the game is, and the keys.
            let h = l.hud;
            let soft = alpha(p.ink, 0.75);
            let mut y = h.y + ty.huge;
            self.text_fitted("Firn", h.x, y, ty.huge * 1.15, h.w, Weight::Bold, p.ink);
            y += ty.body * 1.7;
            for line in [
                "Sweep the snow off",
                "the lake. Mark the",
                "thin ice. No guessing,",
                "ever.",
            ] {
                self.text_fitted(line, h.x, y, ty.body, h.w, Weight::Regular, p.ink);
                y += ty.body * 1.3;
            }
            if !view.touch {
                y += ty.body;
                for line in [
                    "1 to 6  Choose a lake",
                    "D  Daily",
                    "C  Play a code",
                    "G T S  Gallery, themes, stats",
                    "U  Updates",
                    "Enter  Play the lit one",
                    "M  Sound",
                    "N  Music",
                    "V  Motion",
                    "Q  Quit",
                ] {
                    self.text_fitted(line, h.x, y, ty.small, h.w, Weight::Regular, soft);
                    y += ty.small * 1.4;
                }
            }
        }
    }

    // ---------- a custom board ----------

    pub(super) fn draw_custom(&self, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let p = pal();
        let card = l.custom_card();
        self.card(card, l);
        let most = Spec::max_mines(view.custom.width, view.custom.height);
        let sub = format!("At most {most} mines on a lake this size");
        self.heading(card, "Custom lake", Some(&sub), l);
        let values = [view.custom.width, view.custom.height, view.custom.mines];
        let labels = ["Width", "Height", "Mines"];
        let buttons = l.custom_buttons();
        for (item, r) in &buttons {
            match *item {
                CustomItem::Less(row) => {
                    self.button(*r, "−", Face::Snow, 1.0, l, view);
                    let more = buttons
                        .iter()
                        .find(|b| b.0 == CustomItem::More(row))
                        .map_or(*r, |b| b.1);
                    // The label at the left of the row, the value between its two buttons.
                    let base = r.center().y + ty.large * 0.3;
                    self.text(
                        labels[row],
                        card.x + l.unit * 2.2,
                        base,
                        ty.large,
                        Weight::Regular,
                        p.frost,
                    );
                    let value = values[row].to_string();
                    let w = self.figures_width(&value, ty.large * 1.15);
                    let cx = (r.right() + more.x) / 2.0;
                    self.figures(&value, cx - w / 2.0, base, ty.large * 1.15, p.frost);
                }
                CustomItem::More(_) => self.button(*r, "+", Face::Snow, 1.0, l, view),
                CustomItem::Play => {
                    let label = if view.touch { "Play" } else { "Play (Enter)" };
                    self.button(*r, label, Face::Main, 1.0, l, view)
                }
                CustomItem::Back => {
                    let label = if view.touch { "Back" } else { "Back (Esc)" };
                    self.button(*r, label, Face::Snow, 1.0, l, view)
                }
            }
        }
    }

    // ---------- a board from its code ----------

    pub(super) fn draw_code(&self, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let p = pal();
        let card = l.code_card();
        self.card(card, l);
        self.heading(card, "Play a code", None, l);
        // The code, on ice swept a little lighter, with a mark where the next letter goes.
        let field = l.code_field();
        slab(field, l.unit * 0.5, 0.0, p.ice_lit, p.ice_lit);
        let text = spaced(&view.code);
        let size = ty.large * 1.15;
        let room = field.w - l.unit * 2.2;
        let wide = self.measure(&text, size, Weight::Bold);
        let size = size * (room / wide).min(1.0);
        let wide = wide.min(room);
        let base = field.center().y + size * 0.34;
        let x = field.center().x - wide / 2.0;
        let ink = if view.code.is_empty() {
            alpha(p.frost, 0.7)
        } else {
            p.frost
        };
        self.text(&text, x, base, size, Weight::Bold, ink);
        let line = l.unit * 0.14;
        draw_rectangle(
            x + wide + l.unit * 0.25,
            base - size * 0.78,
            line,
            size * 0.95,
            p.lamp,
        );
        // What it comes to so far. Only a mistake is lit: not being done isn't one.
        let wrong = |f: crate::core::code::Fault| view.refused || !f.unfinished();
        let (text, weight, ink) = match &view.read {
            Ok(code) => (code.describe(), Weight::Bold, p.frost),
            Err(f) if wrong(*f) => (f.message(), Weight::Bold, p.lamp),
            Err(f) => (f.message(), Weight::Regular, alpha(p.frost, 0.85)),
        };
        let y = field.bottom() + ty.body * 1.35;
        self.text_centered(&text, card.center().x, y, ty.body, field.w, weight, ink);
        for (item, r) in l.code_buttons() {
            match item {
                CodeItem::Key(c) => {
                    self.button(r, &c.to_string(), Face::Snow, 1.0, l, view);
                }
                CodeItem::Erase => self.button(r, "Erase", Face::Snow, 1.0, l, view),
                CodeItem::Paste => self.button(r, "Paste", Face::Snow, 1.0, l, view),
                CodeItem::Back => self.button(r, "Back", Face::Snow, 1.0, l, view),
                CodeItem::Play => {
                    let face = if view.read.is_ok() {
                        Face::Main
                    } else {
                        Face::Bare
                    };
                    self.button(r, "Play", face, 1.0, l, view)
                }
            }
        }
    }

    // ---------- paused ----------

    pub(super) fn draw_pause(&self, l: &Layout, view: &View) {
        let card = l.pause_card(view.touch);
        self.card(card, l);
        self.heading(card, "Paused", None, l);
        let on_off = |name: &str, on: bool| format!("{name} {}", if on { "on" } else { "off" });
        let switch = |on: bool| if on { Face::Snow } else { Face::Bare };
        for (b, r) in l.pause_buttons(view.touch) {
            let (label, face) = match b {
                Button::Resume => ("Carry on".to_owned(), Face::Main),
                Button::Restart => ("New lake".to_owned(), Face::Snow),
                Button::Title => ("Title".to_owned(), Face::Snow),
                Button::Sound => (on_off("Sound", !view.muted), switch(!view.muted)),
                Button::Music => (on_off("Music", view.music), switch(view.music)),
                Button::Motion => (on_off("Motion", !view.reduced), switch(!view.reduced)),
                Button::Vibrate => (on_off("Vibrate", view.vibrate), switch(view.vibrate)),
                Button::SafeColours => (
                    on_off("Safe colours", view.safe_colours),
                    switch(view.safe_colours),
                ),
                Button::LargeNumbers => (
                    on_off("Large numbers", view.large_numbers),
                    switch(view.large_numbers),
                ),
                Button::LeftHanded => (
                    on_off("Left-handed", view.left_handed),
                    switch(view.left_handed),
                ),
                Button::Race => (on_off("Race your best", view.racing), switch(view.racing)),
                Button::Questions => (
                    on_off("Question marks", view.questions),
                    switch(view.questions),
                ),
            };
            self.button(r, &label, face, 1.0, l, view);
        }
    }

    // ---------- the results ----------

    /// The results card: what happened and how it went, laid over the lake after a moment.
    pub(super) fn draw_results(&self, game: &Game, l: &Layout, t: f32, view: &View) {
        if t < RESULTS_DELAY && !view.reduced {
            return;
        }
        let card = l.results_card();
        self.card(card, l);
        let won = game.is_won();
        let heading = if won {
            "The lake is open"
        } else {
            "The ice gave way"
        };
        let mut sub = match game.difficulty {
            Difficulty::Daily => format!("Daily, {}", format_day(view.today)),
            d => format!("{}, {}", d.name(), describe(game.spec)),
        };
        if game.assisted {
            sub += " · assisted";
        }
        self.heading(card, heading, Some(&sub), l);
        let bv = game.three_bv();
        let news = view.news.as_ref();
        let mut rows: Vec<(&str, String)> = if won {
            vec![
                ("Time", format_time_exact(game.time)),
                ("3BV", bv.to_string()),
                (
                    "3BV a second",
                    format!("{:.2}", score::per_second(bv, game.time)),
                ),
                ("Moves", game.moves.len().to_string()),
            ]
        } else {
            vec![
                ("Swept", format!("{:.0} %", (game.swept() * 100.0).floor())),
                ("Time", format_time_exact(game.time)),
                ("Moves", game.moves.len().to_string()),
            ]
        };
        // The time to beat, or that it was beaten.
        let best = if news.is_some_and(|n| n.best) {
            Some(match news.and_then(|n| n.previous) {
                Some(was) => format!("New! It was {}", format_time_exact(was)),
                None => "The first".to_owned(),
            })
        } else {
            view.best.map(format_time_exact)
        };
        if let Some(best) = best {
            rows.insert(1, ("Best", best));
        }
        if game.difficulty == Difficulty::Daily && view.daily_streak > 0 {
            let days = view.daily_streak;
            let text = match view.longest_daily {
                most if most > days => format!("{days} · at most {most}"),
                most if most > 1 => format!("{days}, the most yet"),
                _ => days.to_string(),
            };
            rows.push(("Days in a row", text));
        }
        let code = Code::of(game);
        if let Some(code) = &code {
            rows.push(("Code", code.to_string()));
        }
        if let Some(&theme) = news.and_then(|n| n.unlocked.first()) {
            let more = news.map_or(0, |n| n.unlocked.len() - 1);
            let name = crate::theme::THEMES[theme].name;
            let text = if more > 0 {
                format!("{name} and {more} more")
            } else {
                name.to_owned()
            };
            rows.push(("New theme", text));
        }
        let top = l.heading_y(card) + l.unit * 2.6;
        self.rows(card, top, &rows[..rows.len().min(Layout::RESULT_LINES)], l);
        for (item, r) in l.results_buttons() {
            let (label, face) = match (item, view.touch) {
                (ResultItem::Again, true) => ("New lake", Face::Main),
                (ResultItem::Again, false) => ("New lake (R)", Face::Main),
                (ResultItem::Copy, _) if code.is_none() => ("No code", Face::Bare),
                (ResultItem::Copy, _) if view.copied => ("Copied", Face::Snow),
                (ResultItem::Copy, true) => ("Copy code", Face::Snow),
                (ResultItem::Copy, false) => ("Copy code (C)", Face::Snow),
                (ResultItem::Look, _) => ("See the lake", Face::Snow),
                (ResultItem::Title, _) => ("Title", Face::Snow),
            };
            self.button(r, label, face, 1.0, l, view);
        }
    }

    /// While a kept game plays back: what it is, and how to leave.
    pub(super) fn draw_watching_hint(&self, game: &Game, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let p = pal();
        let what = format!("The best {} lake", game.difficulty.name());
        let leave = if view.touch {
            "Tap to leave"
        } else {
            "Click or Esc to leave"
        };
        if l.tall {
            let r = l.mode.unwrap_or(Rect::new(
                l.hud.x,
                l.lake.bottom() - ty.body * 3.0,
                l.hud.w,
                ty.body * 3.0,
            ));
            let cx = l.width / 2.0;
            let y = r.center().y;
            let ink = if l.mode.is_some() { p.ink } else { p.frost };
            self.text_centered(&what, cx, y, ty.body, l.width * 0.9, Weight::Bold, ink);
            self.text_centered(
                leave,
                cx,
                y + ty.small * 1.4,
                ty.small,
                l.width * 0.9,
                Weight::Regular,
                alpha(ink, 0.8),
            );
        } else {
            let h = l.hud;
            let y = h.bottom() - ty.small * 1.8;
            self.text_fitted(&what, h.x, y, ty.body, h.w, Weight::Bold, p.ink);
            self.text_fitted(
                leave,
                h.x,
                y + ty.small * 1.4,
                ty.small,
                h.w,
                Weight::Regular,
                alpha(p.ink, 0.8),
            );
        }
    }

    /// While the card is put aside: how to bring it back.
    pub(super) fn draw_looking_hint(&self, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let text = if view.touch {
            "Tap for the results"
        } else {
            "Click or Enter for the results"
        };
        let (x, y) = if l.tall {
            (l.hud.x, l.hud.bottom() - ty.small * 0.2)
        } else {
            (l.hud.x, l.hud.bottom() - ty.small * 0.4)
        };
        if !l.tall {
            self.text_fitted(
                text,
                x,
                y,
                ty.small,
                l.hud.w,
                Weight::Regular,
                alpha(pal().ink, 0.8),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_fits_its_grid() {
        assert!(NAME.iter().all(|row| row.len() == 16));
        // Each letter has something in every one of its five rows.
        for row in NAME {
            for letter in [0..3, 4..7, 8..11, 12..16] {
                assert!(row[letter].contains('#'), "{row}");
            }
        }
    }

    #[test]
    fn hints_say_what_proves_them() {
        let h = |numbers: usize, left| {
            hint_line(&Hint {
                cell: 0,
                numbers: (1..=numbers).collect(),
                left,
            })
        };
        assert_eq!(h(1, None), "Safe: the lit number has all its mines");
        assert_eq!(h(2, None), "Safe: the two lit numbers prove it");
        assert_eq!(h(4, None), "Safe: the 4 lit numbers prove it together");
        assert_eq!(h(0, Some(0)), "Safe: every mine is accounted for");
        assert_eq!(
            h(1, Some(1)),
            "Safe: the lit number leaves no room for the last mine"
        );
        assert_eq!(
            h(3, Some(2)),
            "Safe: the lit numbers take up the last 2 mines"
        );
    }

    #[test]
    fn the_daily_button_says_how_many_days_in_a_row() {
        assert_eq!(daily_line(20_809, 0, false), "22 Dec, one for everyone");
        assert_eq!(daily_line(20_809, 3, false), "22 Dec, 3 days in a row");
        assert_eq!(daily_line(20_809, 1, true), "Cleared, 1 day in a row");
    }

    #[test]
    fn boards_are_described_plainly() {
        assert_eq!(describe(Spec::new(30, 16, 99)), "30 × 16, 99 mines");
    }
}
