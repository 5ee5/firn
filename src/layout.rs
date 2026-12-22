//! Where everything goes on screen, from the screen's size alone. Pure, so it's tested without
//! a window.
//!
//! - **Tall** (a phone held upright, or a tall window): a bar on top with the sprigs left, the
//!   time and the pause button; the lake under it; and at the foot, on touch screens, the
//!   Sweep / Mark switch where a thumb reaches.
//! - **Wide** (a desktop window): a column on the left with the name, the counters and the
//!   pause button, and the lake taking the rest.
//!
//! Sizes are in units of `unit`, which follows the screen, so text and buttons scale with it.

use macroquad::math::Rect;

use crate::core::Difficulty;

/// Taller than wide by this much switches to the tall layout.
const TALL_RATIO: f32 = 1.15;

/// The pause screen's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Resume,
    Restart,
    Sound,
    Music,
    Motion,
    /// Question marks as a third mark after a flag.
    Questions,
    /// The line that sets this game against the best one.
    Race,
    /// Numbers in colours that colour-blind eyes can tell apart.
    SafeColours,
    LargeNumbers,
    /// The buttons on the other side.
    LeftHanded,
    /// Touch screens only.
    Vibrate,
    Title,
}

/// The title screen's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleItem {
    Beginner,
    Intermediate,
    Expert,
    Custom,
    HardIntermediate,
    HardExpert,
    Daily,
    Code,
    Gallery,
    Themes,
    Stats,
}

/// What the stats page shows, a tab for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsTab {
    Lakes,
    Hard,
    Daily,
}

impl StatsTab {
    pub const ALL: [StatsTab; 3] = [StatsTab::Lakes, StatsTab::Hard, StatsTab::Daily];

    pub fn name(self) -> &'static str {
        match self {
            StatsTab::Lakes => "Lakes",
            StatsTab::Hard => "Hard",
            StatsTab::Daily => "Daily",
        }
    }

    /// The kinds of board on it, a row each.
    pub fn kinds(self) -> &'static [Difficulty] {
        match self {
            StatsTab::Lakes => &[
                Difficulty::Beginner,
                Difficulty::Intermediate,
                Difficulty::Expert,
                Difficulty::Custom,
            ],
            StatsTab::Hard => &[Difficulty::HardIntermediate, Difficulty::HardExpert],
            StatsTab::Daily => &[Difficulty::Daily],
        }
    }

    /// The tab `by` places along, stopping at the ends.
    pub fn step(self, by: i32) -> Self {
        let last = Self::ALL.len() as i32 - 1;
        Self::ALL[(self as i32 + by).clamp(0, last) as usize]
    }
}

/// The results card's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultItem {
    Again,
    /// Copies the board's code.
    Copy,
    /// Puts the card aside to look at the lake.
    Look,
    Title,
}

/// The custom screen's controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomItem {
    /// Less or more of row 0 (width), 1 (height) or 2 (mines).
    Less(usize),
    More(usize),
    Play,
    Back,
}

/// Where the stats page's calendar goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calendar {
    /// The buttons to the month before and the month after, with the month's name between.
    pub earlier: Rect,
    pub later: Rect,
    /// The days of the week, Monday first.
    pub names: [Rect; 7],
    /// Six weeks of days, Monday first.
    pub days: [Rect; 42],
}

/// The code screen's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeItem {
    Key(char),
    Erase,
    Back,
    Paste,
    Play,
}

/// The code screen's keys, laid out as a phone's own are.
const KEYS: [&str; 4] = ["1234567890", "QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub tall: bool,
    /// The size everything is measured in: about the height of a line of text.
    pub unit: f32,
    /// The smallest a button may be, in pixels: 48 dp on a phone.
    pub tap: f32,
    /// The counters, and in the wide layout the name.
    pub hud: Rect,
    /// The part of the screen the board may use.
    pub lake: Rect,
    /// The pause button.
    pub pause: Rect,
    /// The Show me button, for a hint.
    pub hint: Rect,
    /// The Sweep / Mark switch, on touch screens.
    pub mode: Option<Rect>,
    /// Everything is the other way round, for the left hand.
    pub left_handed: bool,
}

impl Layout {
    /// The layout for a `width` × `height` screen. `touch` adds the Sweep / Mark switch, and
    /// `px_per_dp` sizes buttons for a finger.
    pub fn new(width: f32, height: f32, touch: bool, px_per_dp: f32) -> Self {
        let (w, h) = (width.max(1.0), height.max(1.0));
        let tap = if touch { 48.0 * px_per_dp } else { 0.0 };
        if h > w * TALL_RATIO {
            Self::tall(w, h, touch, tap)
        } else {
            Self::wide(w, h, touch, tap)
        }
    }

    fn tall(w: f32, h: f32, touch: bool, tap: f32) -> Self {
        let unit = (w / 26.0).min(h / 40.0);
        let m = unit * 0.8;
        let top = unit * 0.7;
        let hud_h = (unit * 4.2).max(tap);
        let hud = Rect::new(m, top, w - 2.0 * m, hud_h);
        let p = hud_h.min((unit * 3.4).max(tap));
        let pause = Rect::new(hud.right() - p, hud.y + (hud_h - p) / 2.0, p, p);
        let gap = unit * 0.7;
        let mut bottom = h - m;
        // Under the thumb, the switch with Show me beside it. Without a touch screen there's no
        // switch, and Show me goes beside the pause button.
        let hint_w = (unit * 5.6).max(tap);
        let mut hint = Rect::new(pause.x - unit * 0.7 - hint_w, pause.y, hint_w, p);
        let mode = touch.then(|| {
            let mh = (unit * 3.6).max(tap);
            let row = (w - 2.0 * m).min(unit * 25.0);
            let r = Rect::new((w - row) / 2.0, h - unit * 1.2 - mh, row, mh);
            bottom = r.y - gap;
            hint = Rect::new(r.right() - hint_w, r.y, hint_w, mh);
            Rect::new(r.x, r.y, row - hint_w - unit * 0.7, mh)
        });
        let lake_top = hud.bottom() + gap;
        let lake = Rect::new(m, lake_top, w - 2.0 * m, (bottom - lake_top).max(1.0));
        Self {
            width: w,
            height: h,
            tall: true,
            unit,
            tap,
            hud,
            lake,
            pause,
            hint,
            mode,
            left_handed: false,
        }
    }

    fn wide(w: f32, h: f32, touch: bool, tap: f32) -> Self {
        let unit = (h / 44.0).min(w / 58.0);
        let m = unit * 1.4;
        let col = (w * 0.2).clamp(unit * 11.0, unit * 15.0);
        let hud = Rect::new(m, m, col, h - 2.0 * m);
        let p = (unit * 3.4).max(tap);
        let pause = Rect::new(hud.x, hud.bottom() - p, p, p);
        let beside = pause.right() + unit * 0.7;
        let hint = Rect::new(beside, pause.y, hud.right() - beside, p);
        let mode = touch.then(|| {
            let mh = (unit * 3.4).max(tap);
            Rect::new(hud.x, pause.y - unit - mh, col, mh)
        });
        let x = hud.right() + m;
        let lake = Rect::new(x, m, (w - m - x).max(1.0), h - 2.0 * m);
        Self {
            width: w,
            height: h,
            tall: false,
            unit,
            tap,
            hud,
            lake,
            pause,
            hint,
            mode,
            left_handed: false,
        }
    }

    /// The same for the left hand, if `on`: left and right change places, so the switch, Show me
    /// and the pause button are under the other thumb, and a wide window has its column on
    /// the right.
    pub fn left_handed(self, on: bool) -> Self {
        if !on {
            return self;
        }
        let turned = |r: Rect| Rect::new(self.width - r.right(), r.y, r.w, r.h);
        Self {
            hud: turned(self.hud),
            lake: turned(self.lake),
            pause: turned(self.pause),
            hint: turned(self.hint),
            mode: self.mode.map(turned),
            left_handed: true,
            ..self
        }
    }

    /// The largest a cell is drawn when the whole board fits, so Beginner isn't blown up to
    /// fill a big window.
    pub fn largest_cell(&self) -> f32 {
        self.unit * 3.4
    }

    /// The largest a cell can be zoomed to.
    pub fn closest_cell(&self) -> f32 {
        self.unit * 4.2
    }

    /// The cell size the board starts at on a touch screen: big enough to tap surely.
    pub fn comfortable_cell(&self) -> f32 {
        self.tap * 0.7
    }

    /// How tall a button is: a couple of lines, and never under a finger's width.
    pub fn button_h(&self) -> f32 {
        (self.unit * 3.2).max(self.tap)
    }

    /// Where the race line goes in the tall layout: between the counters and the lake.
    pub fn race_line(&self) -> Rect {
        let h = self.unit * 0.24;
        let y = (self.hud.bottom() + self.lake.y) / 2.0 - h / 2.0;
        Rect::new(self.hud.x, y, self.hud.w, h)
    }

    /// The title screen's Updates button, off its card: where the pause button is in a game.
    pub fn updates(&self) -> Rect {
        if !self.tall {
            // The foot of the column, which Show me shares in a game.
            let x = self.pause.x.min(self.hint.x);
            let right = self.pause.right().max(self.hint.right());
            return Rect::new(x, self.pause.y, right - x, self.pause.h);
        }
        let w = (self.unit * 8.0).max(self.pause.w);
        let x = if self.left_handed {
            self.pause.x
        } else {
            self.pause.right() - w
        };
        Rect::new(x, self.pause.y, w, self.pause.h)
    }

    /// The two halves of the Sweep / Mark switch, Sweep's first: on the left, or for the left
    /// hand on the right.
    pub fn mode_halves(&self) -> Option<[Rect; 2]> {
        self.mode.map(|r| {
            let left = Rect::new(r.x, r.y, r.w / 2.0, r.h);
            let right = Rect::new(r.x + r.w / 2.0, r.y, r.w / 2.0, r.h);
            if self.left_handed {
                [right, left]
            } else {
                [left, right]
            }
        })
    }

    /// A card for a screen, over the lake: `rows` buttons high plus `extra` units, and as
    /// wide as suits it. Shrunk to the lake if the lake is smaller.
    fn card(&self, rows: f32, extra: f32) -> (Rect, f32) {
        let pad = self.unit * 1.4;
        let w = self.lake.w.min(self.unit * 30.0);
        let room = self.lake.h - 2.0 * pad - extra * self.unit;
        // Buttons shrink before the card overflows.
        let gaps = 0.22;
        let bh = self
            .button_h()
            .min(room / (rows + (rows - 1.0).max(0.0) * gaps))
            .max(1.0);
        let h = (rows * bh + (rows - 1.0).max(0.0) * bh * gaps + extra * self.unit + 2.0 * pad)
            .min(self.lake.h);
        let c = self.lake.center();
        (Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h), bh)
    }

    /// Rows of buttons stacked up from the foot of `card`: each row is a list of items that
    /// share it equally. Returns each item's rectangle.
    fn rows_from_foot<T: Copy>(&self, card: Rect, bh: f32, rows: &[&[T]]) -> Vec<(T, Rect)> {
        let pad = self.unit * 1.4;
        let gap = bh * 0.22;
        let n = rows.len() as f32;
        let top = card.bottom() - pad - n * bh - (n - 1.0) * gap;
        let (x, w) = (card.x + pad, card.w - 2.0 * pad);
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let y = top + i as f32 * (bh + gap);
            let each = (w - gap * (row.len() - 1) as f32) / row.len() as f32;
            for (k, &item) in row.iter().enumerate() {
                out.push((item, Rect::new(x + k as f32 * (each + gap), y, each, bh)));
            }
        }
        out
    }

    /// The title screen's card: the name on top and the buttons under it.
    pub fn title_card(&self) -> Rect {
        self.card(5.0, self.title_art_h() + 1.2).0
    }

    /// How tall the title's name is, in units: it's drawn 18 cells wide and 7 high.
    fn title_art_h(&self) -> f32 {
        let w = self.lake.w.min(self.unit * 30.0) - self.unit * 2.8;
        (w * 7.0 / 18.0 / self.unit).min(self.lake.h / self.unit * 0.26)
    }

    /// Where the title's name is drawn, at the head of its card.
    pub fn title_art(&self) -> Rect {
        let card = self.title_card();
        let pad = self.unit * 1.4;
        let h = self.title_art_h() * self.unit;
        let w = (h * 18.0 / 7.0).min(card.w - 2.0 * pad);
        Rect::new(card.center().x - w / 2.0, card.y + pad, w, w * 7.0 / 18.0)
    }

    pub fn title_buttons(&self) -> Vec<(TitleItem, Rect)> {
        use TitleItem::*;
        let (card, bh) = self.card(5.0, self.title_art_h() + 1.2);
        self.rows_from_foot(
            card,
            bh,
            &[
                &[Beginner, Intermediate],
                &[Expert, Custom],
                &[HardIntermediate, HardExpert],
                &[Daily, Code],
                &[Gallery, Themes, Stats],
            ],
        )
    }

    /// The pause screen's rows: carry on, a new lake or the title, then the settings, two by
    /// two or three. `vibrate` (touch screens) adds a switch.
    fn pause_rows(vibrate: bool) -> &'static [&'static [Button]] {
        use Button::*;
        if vibrate {
            &[
                &[Resume],
                &[Restart, Title],
                &[Sound, Music, Vibrate],
                &[Motion, Questions],
                &[Race, LargeNumbers],
                &[SafeColours, LeftHanded],
            ]
        } else {
            &[
                &[Resume],
                &[Restart, Title],
                &[Sound, Music],
                &[Motion, Questions],
                &[Race, LargeNumbers],
                &[SafeColours, LeftHanded],
            ]
        }
    }

    /// The room the pause screen has for its heading, in units.
    const PAUSE_HEAD: f32 = 4.0;

    /// The pause screen's card.
    pub fn pause_card(&self, vibrate: bool) -> Rect {
        let rows = Self::pause_rows(vibrate).len() as f32;
        self.card(rows, Self::PAUSE_HEAD).0
    }

    /// The pause screen's buttons, under its heading.
    pub fn pause_buttons(&self, vibrate: bool) -> Vec<(Button, Rect)> {
        let rows = Self::pause_rows(vibrate);
        let (card, bh) = self.card(rows.len() as f32, Self::PAUSE_HEAD);
        self.rows_from_foot(card, bh, rows)
    }

    /// How many lines the results card has room for above its buttons.
    pub const RESULT_LINES: usize = 8;

    /// The room the results card has above its buttons, in units: the heading and the lines.
    const RESULTS_HEAD: f32 = 5.4 + Self::RESULT_LINES as f32 * 1.75;

    /// The results card.
    pub fn results_card(&self) -> Rect {
        self.card(3.0, Self::RESULTS_HEAD).0
    }

    pub fn results_buttons(&self) -> Vec<(ResultItem, Rect)> {
        use ResultItem::*;
        let (card, bh) = self.card(3.0, Self::RESULTS_HEAD);
        self.rows_from_foot(card, bh, &[&[Again], &[Copy, Look], &[Title]])
    }

    /// The code screen: the code above, with room for a line on what's wrong with it, and the
    /// buttons at the foot. On a touch screen there are keys between them.
    pub fn code_card(&self) -> Rect {
        self.card(self.code_rows(), Self::CODE_HEAD).0
    }

    const CODE_HEAD: f32 = 9.6;

    /// How many buttons high the code screen is, the keys' rows being a little lower.
    fn code_rows(&self) -> f32 {
        if self.mode.is_some() {
            4.65
        } else {
            1.0
        }
    }

    /// Where the code being typed shows.
    pub fn code_field(&self) -> Rect {
        let card = self.code_card();
        let pad = self.unit * 1.4;
        let y = self.heading_y(card) + self.unit * 1.4;
        Rect::new(card.x + pad, y, card.w - 2.0 * pad, self.unit * 3.0)
    }

    pub fn code_buttons(&self) -> Vec<(CodeItem, Rect)> {
        use CodeItem::*;
        let (card, bh) = self.card(self.code_rows(), Self::CODE_HEAD);
        let mut out = self.rows_from_foot(card, bh, &[&[Back, Paste, Play]]);
        if self.mode.is_none() {
            return out;
        }
        // The keys go nearly to the card's edges: a small phone needs all the width there is.
        let (kh, gap) = (bh * 0.9, bh * 0.14);
        let side = self.unit * 0.4;
        let foot = out[0].1.y - bh * 0.3;
        let step = (card.w - 2.0 * side + self.unit * 0.3) / 10.0;
        let kw = step - self.unit * 0.3;
        for (i, row) in KEYS.iter().enumerate() {
            let y = foot - (KEYS.len() - i) as f32 * (kh + gap) + gap;
            // The last row has the rubber at its end, as wide as two keys.
            let last = i == KEYS.len() - 1;
            let across = row.len() as f32 + if last { 2.0 } else { 0.0 };
            let x0 = card.center().x - (across * step - (step - kw)) / 2.0;
            for (k, c) in row.chars().enumerate() {
                out.push((Key(c), Rect::new(x0 + k as f32 * step, y, kw, kh)));
            }
            if last {
                let x = x0 + row.len() as f32 * step;
                out.push((Erase, Rect::new(x, y, step + kw, kh)));
            }
        }
        out
    }

    /// The custom screen's card.
    pub fn custom_card(&self) -> Rect {
        self.card(5.0, 5.6).0
    }

    /// The custom screen: three rows of less / value / more, then Play and Back. The value
    /// sits between each row's two buttons.
    pub fn custom_buttons(&self) -> Vec<(CustomItem, Rect)> {
        use CustomItem::*;
        let (card, bh) = self.card(5.0, 5.6);
        let foot = self.rows_from_foot(card, bh, &[&[0usize], &[1], &[2], &[3], &[4]]);
        let mut out = Vec::new();
        for (row, r) in foot {
            match row {
                3 => out.push((Play, r)),
                4 => out.push((Back, r)),
                _ => {
                    // The row's right half: less, the value, more.
                    let side = r.h.max(self.unit * 3.2);
                    out.push((Less(row), Rect::new(r.right() - 3.4 * side, r.y, side, r.h)));
                    out.push((More(row), Rect::new(r.right() - side, r.y, side, r.h)));
                }
            }
        }
        out
    }

    // ---------- pages: themes, stats, the gallery ----------

    /// A page's card: over the whole lake, with a heading, a body, and Back at the foot.
    pub fn page(&self) -> Rect {
        let w = self.lake.w.min(self.unit * 46.0);
        let c = self.lake.center();
        Rect::new(c.x - w / 2.0, self.lake.y, w, self.lake.h)
    }

    /// A page's Back button.
    pub fn page_back(&self) -> Rect {
        let card = self.page();
        let pad = self.unit * 1.4;
        let bh = self.button_h().min(card.h * 0.14);
        let w = (card.w - 2.0 * pad).min(self.unit * 16.0);
        Rect::new(card.center().x - w / 2.0, card.bottom() - pad - bh, w, bh)
    }

    /// The foot of the stats page while there are records to bring over: Back, and a wider
    /// button that brings them.
    pub fn stats_foot(&self) -> (Rect, Rect) {
        let (card, back) = (self.page(), self.page_back());
        let gap = self.unit * 0.7;
        let w = (card.w - 2.0 * self.unit * 1.4).min(self.unit * 28.0);
        let x = card.center().x - w / 2.0;
        let left = (w - gap) * 0.36;
        (
            Rect::new(x, back.y, left, back.h),
            Rect::new(x + left + gap, back.y, w - gap - left, back.h),
        )
    }

    /// What's left of a page between its heading and its Back button.
    pub fn page_body(&self) -> Rect {
        let card = self.page();
        let pad = self.unit * 1.4;
        let top = self.heading_y(card) + self.unit * 2.6;
        let bottom = self.page_back().y - self.unit * 0.9;
        Rect::new(
            card.x + pad,
            top,
            card.w - 2.0 * pad,
            (bottom - top).max(1.0),
        )
    }

    /// `r` cut into `cols` × `rows` equal cells with a gap between, row by row.
    fn grid(&self, r: Rect, cols: usize, rows: usize) -> Vec<Rect> {
        let gap = self.unit * 0.7;
        let w = (r.w - gap * (cols - 1) as f32) / cols as f32;
        let h = (r.h - gap * (rows - 1) as f32) / rows as f32;
        (0..cols * rows)
            .map(|i| {
                let (x, y) = ((i % cols) as f32, (i / cols) as f32);
                Rect::new(r.x + x * (w + gap), r.y + y * (h + gap), w, h)
            })
            .collect()
    }

    /// The eight themes' tiles, in order.
    pub fn theme_tiles(&self) -> Vec<Rect> {
        let (cols, rows) = if self.tall { (2, 4) } else { (4, 2) };
        self.grid(self.page_body(), cols, rows)
    }

    /// The gallery's six frames, best first.
    pub fn gallery_frames(&self) -> Vec<Rect> {
        let (cols, rows) = if self.tall { (2, 3) } else { (3, 2) };
        self.grid(self.page_body(), cols, rows)
    }

    /// The stats page's tabs, in the order of [`StatsTab::ALL`].
    pub fn stats_tabs(&self) -> Vec<Rect> {
        let body = self.page_body();
        // A little lower than other pages begin, clear of the line under the heading.
        let top = body.y + self.unit * 0.4;
        let row = Rect::new(body.x, top, body.w, self.button_h().min(body.h * 0.18));
        self.grid(row, StatsTab::ALL.len(), 1)
    }

    /// The stats page under its tabs: up to four rows, each a kind of board, and at the end of
    /// each a button to watch its best game.
    pub fn stats_rows(&self) -> Vec<(Rect, Rect)> {
        let body = self.page_body();
        let top = self.stats_tabs()[0].bottom() + self.unit * 0.7;
        let under = Rect::new(body.x, top, body.w, body.bottom() - top);
        self.grid(under, 1, 4)
            .into_iter()
            .map(|row| {
                let w = (self.unit * 6.5).max(self.tap);
                let h = row.h.min(self.button_h());
                let watch = Rect::new(row.right() - w, row.y + (row.h - h) / 2.0, w, h);
                (row, watch)
            })
            .collect()
    }

    /// The calendar on the stats page's Daily tab, under that tab's one row.
    pub fn calendar(&self) -> Calendar {
        let body = self.page_body();
        let top = self.stats_rows()[0].0.bottom() + self.unit * 0.4;
        let w = body.w.min(self.unit * 24.0);
        let x = body.center().x - w / 2.0;
        let room = body.bottom() - top;
        // The month between its two buttons, then the days' names and up to six weeks.
        let head = (self.unit * 2.4).max(self.tap).min(room * 0.3);
        let side = head.max(self.unit * 3.4);
        let line = (room - head) / 7.0;
        let day = |week: usize, weekday: usize| {
            Rect::new(
                x + weekday as f32 * w / 7.0,
                top + head + week as f32 * line,
                w / 7.0,
                line,
            )
        };
        Calendar {
            earlier: Rect::new(x, top, side, head),
            later: Rect::new(x + w - side, top, side, head),
            names: std::array::from_fn(|d| day(0, d)),
            days: std::array::from_fn(|i| day(1 + i / 7, i % 7)),
        }
    }

    /// The baseline for a card's heading.
    pub fn heading_y(&self, card: Rect) -> f32 {
        card.y + self.unit * 3.6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(outer: Rect, r: Rect) -> bool {
        let e = 0.01;
        r.x >= outer.x - e
            && r.y >= outer.y - e
            && r.right() <= outer.right() + e
            && r.bottom() <= outer.bottom() + e
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.intersect(b).is_some_and(|i| i.w > 0.01 && i.h > 0.01)
    }

    /// Windows and phones, as `(width, height, touch, px per dp)`.
    const SCREENS: [(f32, f32, bool, f32); 10] = [
        (1000.0, 760.0, false, 1.0),
        (1920.0, 1080.0, false, 1.0),
        (640.0, 480.0, false, 1.0),
        (2560.0, 1080.0, false, 1.0),
        (540.0, 1100.0, false, 1.0),
        (1080.0, 2400.0, true, 2.625),
        (720.0, 1280.0, true, 2.0),
        (1440.0, 3120.0, true, 3.5),
        (1080.0, 1920.0, true, 3.0),
        (1280.0, 800.0, true, 1.5),
    ];

    fn layouts() -> impl Iterator<Item = Layout> {
        SCREENS
            .into_iter()
            .map(|(w, h, touch, dp)| Layout::new(w, h, touch, dp))
            .flat_map(|l| [l, l.left_handed(true)])
    }

    #[test]
    fn tall_screens_get_the_tall_layout() {
        assert!(!Layout::new(1000.0, 760.0, false, 1.0).tall);
        assert!(!Layout::new(800.0, 800.0, false, 1.0).tall);
        assert!(Layout::new(540.0, 1100.0, false, 1.0).tall);
        assert!(Layout::new(1080.0, 2400.0, true, 2.625).tall);
    }

    #[test]
    fn everything_is_on_screen_and_nothing_overlaps() {
        for l in layouts() {
            let screen = Rect::new(0.0, 0.0, l.width, l.height);
            let mut parts = vec![l.hud, l.lake];
            parts.extend(l.mode);
            for p in &parts {
                assert!(inside(screen, *p), "{l:?}");
                assert!(p.w > 0.0 && p.h > 0.0);
            }
            assert!(!overlap(l.hud, l.lake), "{l:?}");
            assert!(inside(l.hud, l.pause), "{l:?}");
            if let Some(m) = l.mode {
                assert!(!overlap(m, l.lake) && !overlap(m, l.pause), "{l:?}");
                assert!(!overlap(m, l.hint), "{l:?}");
            }
            assert!(inside(screen, l.hint), "{l:?}");
            assert!(
                !overlap(l.hint, l.lake) && !overlap(l.hint, l.pause),
                "{l:?}"
            );
        }
    }

    #[test]
    fn the_race_line_is_between_the_counters_and_the_lake() {
        for l in layouts().filter(|l| l.tall) {
            let r = l.race_line();
            assert!(r.y > l.hud.bottom() && r.bottom() < l.lake.y, "{l:?}");
            assert!(!overlap(r, l.pause) && r.w > l.unit * 20.0);
        }
    }

    #[test]
    fn the_left_hand_gets_the_same_the_other_way_round() {
        for l in layouts().filter(|l| !l.left_handed) {
            let m = l.left_handed(true);
            assert_eq!(l.left_handed(false), l);
            // What was near one edge is as near the other.
            for (a, b) in [(l.pause, m.pause), (l.hint, m.hint), (l.lake, m.lake)] {
                assert!((a.x - (l.width - b.right())).abs() < 0.01);
                assert_eq!((a.y, a.w, a.h), (b.y, b.w, b.h));
            }
            if let (Some([s, k]), Some([ms, mk])) = (l.mode_halves(), m.mode_halves()) {
                assert!(s.x < k.x && ms.x > mk.x);
                assert!(!l.tall || l.hint.x > k.x && m.hint.x < mk.x);
            }
            assert_eq!(l.tall, l.pause.x > l.width / 2.0);
            assert_eq!(l.tall, m.pause.right() < l.width / 2.0);
        }
    }

    #[test]
    fn the_lake_gets_most_of_the_screen() {
        for l in layouts() {
            let share = l.lake.w * l.lake.h / (l.width * l.height);
            assert!(share > 0.55, "{share} of {}x{}", l.width, l.height);
        }
    }

    #[test]
    fn the_switch_is_only_on_touch_screens_and_under_the_thumb() {
        assert_eq!(Layout::new(540.0, 1100.0, false, 1.0).mode, None);
        let l = Layout::new(1080.0, 2400.0, true, 2.625);
        let m = l.mode.unwrap();
        assert!(m.y > l.lake.bottom());
        assert!(m.bottom() > l.height * 0.9);
        let [sweep, mark] = l.mode_halves().unwrap();
        assert!(!overlap(sweep, mark));
        assert!(sweep.w >= l.tap && sweep.h >= l.tap);
    }

    #[test]
    fn touch_targets_are_at_least_48_dp() {
        for (w, h, touch, dp) in SCREENS {
            if !touch {
                continue;
            }
            let l = Layout::new(w, h, touch, dp);
            let least = 48.0 * dp - 0.01;
            assert!(l.pause.w >= least && l.pause.h >= least, "{w}x{h}");
            assert!(l.hint.w >= least && l.hint.h >= least, "{w}x{h}");
            let mut all: Vec<Rect> = l.title_buttons().into_iter().map(|b| b.1).collect();
            all.extend(l.pause_buttons(true).into_iter().map(|b| b.1));
            all.extend(l.results_buttons().into_iter().map(|b| b.1));
            all.extend(l.custom_buttons().into_iter().map(|b| b.1));
            for r in all {
                assert!(r.h >= least && r.w >= least, "{w}x{h}: {r:?}");
            }
        }
    }

    /// A card's buttons are inside it, apart from each other, and the card is on the lake.
    fn check_card<T: std::fmt::Debug>(l: &Layout, card: Rect, buttons: &[(T, Rect)]) {
        assert!(inside(l.lake, card), "{l:?} {card:?}");
        for (i, (item, r)) in buttons.iter().enumerate() {
            assert!(
                inside(card, *r),
                "{item:?} {r:?} outside {card:?} at {}x{}",
                l.width,
                l.height
            );
            assert!(r.w > l.unit && r.h > l.unit * 0.9, "{item:?} too small");
            for (other, o) in &buttons[i + 1..] {
                assert!(!overlap(*r, *o), "{item:?} over {other:?}");
            }
        }
    }

    #[test]
    fn the_updates_button_is_beside_the_titles_card_and_big_enough() {
        for l in layouts() {
            let r = l.updates();
            let at = format!("{}x{}: {r:?}", l.width, l.height);
            assert!(inside(l.hud, r), "{at}");
            assert!(!overlap(r, l.title_card()), "{at}");
            assert!(r.w >= l.unit * 8.0 - 0.01 && r.h >= l.unit * 3.0, "{at}");
            assert!(r.w >= l.tap && r.h >= l.tap - 0.01, "{at}");
        }
    }

    #[test]
    fn every_cards_buttons_fit_inside_it() {
        for l in layouts() {
            check_card(&l, l.title_card(), &l.title_buttons());
            for vibrate in [false, true] {
                check_card(&l, l.pause_card(vibrate), &l.pause_buttons(vibrate));
            }
            check_card(&l, l.results_card(), &l.results_buttons());
            check_card(&l, l.custom_card(), &l.custom_buttons());
            check_card(&l, l.code_card(), &l.code_buttons());
        }
    }

    #[test]
    fn the_code_screen_has_keys_for_a_finger_and_room_for_the_code() {
        for l in layouts() {
            let buttons = l.code_buttons();
            let at = format!("{}x{}", l.width, l.height);
            let field = l.code_field();
            assert!(inside(l.code_card(), field), "{at}");
            assert!(l.heading_y(l.code_card()) < field.y, "{at}");
            // A line of type fits between the code and whatever is under it.
            let next = buttons.iter().map(|b| b.1.y).fold(f32::MAX, f32::min);
            assert!(next - field.bottom() > l.unit * 1.8, "{at}");
            let keys: String = buttons
                .iter()
                .filter_map(|b| match b.0 {
                    CodeItem::Key(c) => Some(c),
                    _ => None,
                })
                .collect();
            if l.mode.is_none() {
                assert_eq!((keys.as_str(), buttons.len()), ("", 3), "{at}");
                continue;
            }
            assert_eq!(keys.len(), 36);
            assert!(('A'..='Z').chain('0'..='9').all(|c| keys.contains(c)));
            for (item, r) in buttons {
                // As big as the keys of a phone's own keyboard; the others as big as ever.
                let (w, h) = match item {
                    CodeItem::Key(_) | CodeItem::Erase => (0.6, 0.85),
                    _ => (1.0, 1.0),
                };
                assert!(
                    r.w >= l.tap * w && r.h >= l.tap * h * 0.99,
                    "{at}: {item:?} {r:?}"
                );
            }
        }
    }

    #[test]
    fn pages_hold_their_tiles_rows_and_back_button() {
        for l in layouts() {
            let (page, body, back) = (l.page(), l.page_body(), l.page_back());
            let at = format!("{}x{}", l.width, l.height);
            assert!(inside(l.lake, page), "{at}");
            assert!(inside(page, body) && inside(page, back), "{at}");
            assert!(
                l.heading_y(page) < body.y && body.bottom() <= back.y,
                "{at}"
            );
            assert!(body.h > l.unit * 12.0, "{at}: body {}", body.h);
            let tiles = l.theme_tiles();
            let frames = l.gallery_frames();
            let rows = l.stats_rows();
            assert_eq!((tiles.len(), frames.len(), rows.len()), (8, 6, 4));
            let (left, bring) = l.stats_foot();
            for r in [left, bring] {
                assert!(inside(page, r) && r.y >= body.bottom(), "{at}: {r:?}");
                assert!(r.w >= l.tap && r.h >= l.tap * 0.99, "{at}: {r:?}");
            }
            assert!(!overlap(left, bring), "{at}");
            for tab in l.stats_tabs() {
                assert!(inside(body, tab) && tab.bottom() <= rows[0].0.y, "{at}");
                assert!(tab.w >= l.tap && tab.h >= l.tap * 0.99, "{at}: {tab:?}");
            }
            for set in [&tiles, &frames] {
                for (i, r) in set.iter().enumerate() {
                    assert!(inside(body, *r), "{at}");
                    // Big enough to show a lake in, and to tap.
                    assert!(r.w > l.unit * 5.0 && r.h > l.unit * 4.0, "{at}: {r:?}");
                    assert!(r.w >= l.tap && r.h >= l.tap, "{at}");
                    assert!(set[i + 1..].iter().all(|o| !overlap(*r, *o)), "{at}");
                }
            }
            for (i, (row, watch)) in rows.iter().enumerate() {
                assert!(inside(body, *row) && inside(*row, *watch), "{at}");
                // Two lines of small type fit a row, and the button leaves them room.
                assert!(row.h > l.unit * 2.4, "{at}: row {}", row.h);
                assert!(watch.w < row.w * 0.4, "{at}");
                assert!(rows[i + 1..].iter().all(|o| !overlap(*row, o.0)), "{at}");
            }
            // A finger can press Back and Watch.
            if l.tap > 0.0 {
                assert!(
                    back.h >= l.tap * 0.99 && back.w >= l.tap,
                    "{at}: back {back:?}"
                );
                assert!(
                    rows.iter().all(|r| r.1.w >= l.tap && r.1.h >= l.tap * 0.99),
                    "{at}"
                );
            }
        }
    }

    #[test]
    fn the_calendar_fits_under_the_daily_lakes_row() {
        for l in layouts() {
            let (body, c) = (l.page_body(), l.calendar());
            let at = format!("{}x{}", l.width, l.height);
            assert!(c.earlier.y >= l.stats_rows()[0].0.bottom(), "{at}");
            assert!(!overlap(c.earlier, c.later) && c.names[0].y >= c.earlier.bottom() - 0.01);
            for r in [c.earlier, c.later].iter().chain(&c.names).chain(&c.days) {
                assert!(inside(body, *r), "{at}: {r:?}");
            }
            for (i, r) in c.days.iter().enumerate() {
                assert!(r.h > l.unit * 0.95 && r.w > l.unit * 1.8, "{at}: {r:?}");
                assert!(c.days[i + 1..].iter().all(|o| !overlap(*r, *o)), "{at}");
            }
            if l.tap > 0.0 {
                assert!(c.earlier.w >= l.tap && c.earlier.h >= l.tap * 0.8, "{at}");
            }
        }
    }

    #[test]
    fn every_kind_of_board_is_on_one_stats_tab() {
        let l = Layout::new(1000.0, 760.0, false, 1.0);
        for d in Difficulty::ALL {
            let on = StatsTab::ALL.iter().filter(|t| t.kinds().contains(&d));
            assert_eq!(on.count(), 1, "{d:?}");
        }
        for t in StatsTab::ALL {
            assert!(t.kinds().len() <= l.stats_rows().len());
        }
        assert_eq!(StatsTab::Lakes.step(-1), StatsTab::Lakes);
        assert_eq!(StatsTab::Lakes.step(1), StatsTab::Hard);
        assert_eq!(StatsTab::Hard.step(9), StatsTab::Daily);
    }

    #[test]
    fn headings_and_the_name_clear_the_buttons() {
        for l in layouts() {
            let art = l.title_art();
            assert!(inside(l.title_card(), art), "{l:?}");
            let first = l.title_buttons()[0].1;
            assert!(art.bottom() <= first.y, "{}x{}", l.width, l.height);
            for (card, top) in [
                (l.pause_card(true), l.pause_buttons(true)[0].1),
                (l.results_card(), l.results_buttons()[0].1),
                (l.custom_card(), l.custom_buttons()[0].1),
            ] {
                assert!(l.heading_y(card) < top.y, "{}x{}", l.width, l.height);
            }
        }
    }

    #[test]
    fn the_pause_screen_has_each_button_once() {
        let l = Layout::new(1000.0, 760.0, false, 1.0);
        let names = |v: bool| {
            l.pause_buttons(v)
                .into_iter()
                .map(|b| b.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(false).len(), 11);
        assert!(!names(false).contains(&Button::Vibrate));
        assert_eq!(names(true).len(), 12);
        assert!(names(true).contains(&Button::Vibrate));
    }

    #[test]
    fn the_custom_screen_has_less_and_more_for_each_row() {
        let l = Layout::new(1000.0, 760.0, false, 1.0);
        let b = l.custom_buttons();
        for row in 0..3 {
            let less = b.iter().find(|x| x.0 == CustomItem::Less(row)).unwrap().1;
            let more = b.iter().find(|x| x.0 == CustomItem::More(row)).unwrap().1;
            assert!(less.right() < more.x, "room for the value between");
            assert_eq!(less.y, more.y);
        }
        assert_eq!(b.len(), 8);
    }

    #[test]
    fn cells_have_sensible_limits() {
        for l in layouts() {
            assert!(l.largest_cell() <= l.closest_cell());
            if l.tap > 0.0 {
                assert!(l.comfortable_cell() >= l.tap * 0.6);
                assert!(l.closest_cell() >= l.comfortable_cell(), "{l:?}");
            }
        }
    }
}
