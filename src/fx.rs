//! Motion: what's on its way from one state of the lake to the next. The rules in `core`
//! change the board at once; this follows a moment behind for the eye, and the renderer
//! asks it how far along each thing is. With reduced motion everything is where it's going
//! at once: nothing here ever holds back a move, only how it's shown.
//!
//! - Snow leaves a swept cell a moment after its neighbour nearer the sweep, so an opening
//!   spreads like a wave: the whole of it within [`WAVE_TIME`] however large.
//! - A sprig springs up when planted.
//! - The count of sprigs left rolls to its new value.
//! - On thin ice, the hole opens and cracks run from it, then the other holes open,
//!   nearest first.
//! - On a cleared lake, the sprigs still owed are planted in turn and a skater's line is
//!   drawn across the ice.
//! - A new theme washes in.

use std::collections::HashMap;

use crate::core::{Cell, Event, Game};
use crate::theme::{Palette, THEMES};

/// How long a cell's snow takes to go.
pub const SWEEP_TIME: f32 = 0.16;
/// The longest an opening takes to start its last cell.
pub const WAVE_TIME: f32 = 0.34;
/// The pause between one ring of an opening and the next, when there's time for it.
pub const WAVE_STEP: f32 = 0.035;
/// How long a sprig takes to spring up.
pub const PLANT_TIME: f32 = 0.24;
/// How long the hole underfoot takes to open, and the cracks to run.
pub const BREAK_TIME: f32 = 0.22;
pub const CRACK_TIME: f32 = 0.5;
/// When the last of the other holes starts to open, at the latest.
pub const HOLES_TIME: f32 = 1.0;
// Every hole is open before the results card comes up.
const _: () = assert!(HOLES_TIME + BREAK_TIME < crate::render::RESULTS_DELAY);

/// How long the skater takes to cross a cleared lake.
pub const SKATE_TIME: f32 = 1.3;
/// How long a number refusing to be swept round flashes its neighbours.
pub const FLASH_TIME: f32 = 0.3;
/// How long the lake takes to wash into a new theme.
const THEME_FADE: f32 = 0.9;

/// 0..1 → 0..1, fast then slow.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// 0..1 → 0..1, overshooting a little before it settles: something springing up.
pub fn spring(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let k = 1.9;
    (1.0 + (k + 1.0) * (t - 1.0).powi(3) + k * (t - 1.0).powi(2)).max(0.0)
}

/// Something that starts after a wait and then takes a while.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Timed {
    /// Seconds since it was set off; it starts at `wait`.
    age: f32,
    wait: f32,
}

impl Timed {
    fn after(wait: f32) -> Self {
        Self { age: 0.0, wait }
    }

    /// How far along it is over `time` seconds, 0 to 1.
    fn progress(&self, time: f32) -> f32 {
        ((self.age - self.wait) / time).clamp(0.0, 1.0)
    }
}

pub struct Fx {
    pub reduced: bool,
    /// Open cells with snow still on them.
    sweeping: HashMap<usize, Timed>,
    /// Sprigs springing up.
    planting: HashMap<usize, Timed>,
    /// Holes yet to open, and the one underfoot.
    holes: HashMap<usize, Timed>,
    /// Seconds since the ice gave way, or the lake was cleared.
    lost: Option<f32>,
    won: Option<f32>,
    /// Covered cells flashing because a number couldn't be swept round.
    flashing: HashMap<usize, f32>,
    /// The count of sprigs left, as shown.
    shown: f32,
    /// The theme, the one it's washing in from, and how far along, 0 to 1.
    theme: usize,
    from_theme: usize,
    theme_fade: f32,
}

impl Fx {
    pub fn new(reduced: bool, theme: usize) -> Self {
        Self {
            reduced,
            sweeping: HashMap::new(),
            planting: HashMap::new(),
            holes: HashMap::new(),
            lost: None,
            won: None,
            flashing: HashMap::new(),
            shown: 0.0,
            theme,
            from_theme: theme,
            theme_fade: 1.0,
        }
    }

    pub fn set_reduced(&mut self, reduced: bool) {
        self.reduced = reduced;
        if reduced {
            self.settle();
        }
    }

    /// Everything arrives at once.
    fn settle(&mut self) {
        self.sweeping.clear();
        self.planting.clear();
        self.flashing.clear();
        for t in self.holes.values_mut() {
            t.age = t.wait + 10.0;
        }
        self.lost = self.lost.map(|_| 10.0);
        self.won = self.won.map(|_| 10.0);
        self.theme_fade = 1.0;
    }

    /// A new board: nothing is in motion, and the count shows `mines` at once.
    pub fn reset(&mut self, mines: i32) {
        self.sweeping.clear();
        self.planting.clear();
        self.holes.clear();
        self.flashing.clear();
        self.lost = None;
        self.won = None;
        self.shown = mines as f32;
    }

    /// Takes in something that happened on the board. `game` is the board after it.
    pub fn handle(&mut self, event: &Event, game: &Game) {
        let cols = game.spec.width;
        match event {
            Event::Opened { cells, .. } => {
                let furthest = cells.iter().map(|c| c.1).max().unwrap_or(0);
                // A big opening hurries, so it's done in the same time as a small one.
                let step = WAVE_STEP.min(WAVE_TIME / f32::from(furthest.max(1)));
                for &(cell, distance) in cells {
                    self.sweeping
                        .insert(cell, Timed::after(f32::from(distance) * step));
                    self.planting.remove(&cell);
                }
            }
            Event::Marked { cell, to } => {
                if *to == Cell::Flagged {
                    self.planting.insert(*cell, Timed::after(0.0));
                } else {
                    self.planting.remove(cell);
                }
            }
            Event::Unsatisfied { cell } => {
                for j in crate::core::field::neighbours(cols, game.spec.height, *cell) {
                    if matches!(game.cell(j), Cell::Hidden | Cell::Questioned) {
                        self.flashing.insert(j, 0.0);
                    }
                }
            }
            Event::Refused { cell } => {
                self.flashing.insert(*cell, 0.0);
            }
            Event::Lost { hit } => {
                self.lost = Some(0.0);
                let Some(field) = game.revealed() else {
                    return;
                };
                let at = |i: usize| ((i % cols) as f32, (i / cols) as f32);
                let from = hit.first().map(|&h| at(h)).unwrap_or((0.0, 0.0));
                let others: Vec<(usize, f32)> = (0..field.len())
                    .filter(|&i| field.is_mine(i) && game.cell(i) != Cell::Flagged)
                    .filter(|i| !hit.contains(i))
                    .map(|i| {
                        let (x, y) = at(i);
                        (i, ((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt())
                    })
                    .collect();
                let furthest = others.iter().map(|o| o.1).fold(1.0f32, f32::max);
                for &h in hit {
                    self.holes.insert(h, Timed::after(0.0));
                }
                for (i, distance) in others {
                    let wait = BREAK_TIME + (HOLES_TIME - BREAK_TIME) * distance / furthest;
                    self.holes.insert(i, Timed::after(wait));
                }
            }
            Event::Won { planted } => {
                self.won = Some(0.0);
                let gap = 0.05f32.min(0.6 / planted.len().max(1) as f32);
                for (n, &cell) in planted.iter().enumerate() {
                    self.planting.insert(cell, Timed::after(n as f32 * gap));
                }
            }
            Event::Hinted { .. } | Event::Paused(_) => {}
        }
        if self.reduced {
            self.settle();
        }
    }

    /// Moves everything on by `dt`. `mines_left` is the count the game has now.
    pub fn update(&mut self, dt: f32, mines_left: i32) {
        let target = mines_left as f32;
        if self.reduced {
            self.shown = target;
            self.settle();
            return;
        }
        for t in self.sweeping.values_mut() {
            t.age += dt;
        }
        self.sweeping.retain(|_, t| t.progress(SWEEP_TIME) < 1.0);
        for t in self.planting.values_mut() {
            t.age += dt;
        }
        self.planting.retain(|_, t| t.progress(PLANT_TIME) < 1.0);
        for t in self.holes.values_mut() {
            t.age += dt;
        }
        for age in self.flashing.values_mut() {
            *age += dt;
        }
        self.flashing.retain(|_, age| *age < FLASH_TIME);
        self.lost = self.lost.map(|t| t + dt);
        self.won = self.won.map(|t| t + dt);
        // The count rolls: faster the further it has to go, and never slower than a
        // handful a second, so one sprig is one quick step.
        let gap = target - self.shown;
        let step = (gap.abs() * 9.0).max(12.0) * dt;
        self.shown = if gap.abs() <= step {
            target
        } else {
            self.shown + step * gap.signum()
        };
        self.theme_fade = (self.theme_fade + dt / THEME_FADE).min(1.0);
    }

    /// How much snow is still on open cell `i`: 1 when the sweep hasn't reached it, 0 when
    /// it's bare.
    pub fn cover(&self, i: usize) -> f32 {
        self.sweeping
            .get(&i)
            .map_or(0.0, |t| 1.0 - ease_out(t.progress(SWEEP_TIME)))
    }

    /// How tall the sprig on cell `i` stands, as a share of full height: past 1 for a
    /// moment as it springs up, 0 if it's still waiting its turn.
    pub fn sprig(&self, i: usize) -> f32 {
        self.planting
            .get(&i)
            .map_or(1.0, |t| spring(t.progress(PLANT_TIME)))
    }

    /// How far open the hole at mine `i` is, 0 to 1. 1 for anything not waiting.
    pub fn hole(&self, i: usize) -> f32 {
        self.holes
            .get(&i)
            .map_or(1.0, |t| ease_out(t.progress(BREAK_TIME)))
    }

    /// How far the cracks have run from the hole underfoot, 0 to 1.
    pub fn cracks(&self) -> f32 {
        self.lost.map_or(1.0, |t| ease_out(t / CRACK_TIME))
    }

    /// How far the skater has got across a cleared lake, 0 to 1. `None` if it isn't cleared.
    pub fn skate(&self) -> Option<f32> {
        self.won.map(|t| {
            let t = (t / SKATE_TIME).clamp(0.0, 1.0);
            // Ease in and out: pushing off, gliding, slowing.
            t * t * (3.0 - 2.0 * t)
        })
    }

    /// How strongly covered cell `i` is flashing, 1 to 0.
    pub fn flash(&self, i: usize) -> f32 {
        self.flashing
            .get(&i)
            .map_or(0.0, |age| 1.0 - (age / FLASH_TIME).clamp(0.0, 1.0))
    }

    /// The count of sprigs left, as shown.
    pub fn mines_left(&self) -> i32 {
        self.shown.round() as i32
    }

    /// Whether anything on the lake is still moving.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        !self.sweeping.is_empty() || !self.planting.is_empty() || !self.flashing.is_empty()
    }

    /// Changes the theme, washing in from the old one.
    pub fn set_theme(&mut self, theme: usize) {
        let theme = theme.min(THEMES.len() - 1);
        if theme != self.theme {
            self.from_theme = self.theme;
            self.theme = theme;
            self.theme_fade = if self.reduced { 1.0 } else { 0.0 };
        }
    }

    pub fn theme(&self) -> usize {
        self.theme
    }

    /// The colours to draw with now.
    pub fn palette(&self) -> Palette {
        let to = THEMES[self.theme].palette;
        if self.theme_fade >= 1.0 {
            return to;
        }
        THEMES[self.from_theme]
            .palette
            .blend(&to, ease_out(self.theme_fade))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::solver::{Know, View};
    use crate::core::{Difficulty, Spec};

    const DT: f32 = 1.0 / 60.0;

    fn game() -> Game {
        Game::new(Difficulty::Beginner, Spec::new(9, 9, 10), 7)
    }

    /// Sweeps the middle and hands the events to a fresh `Fx`.
    fn opened(reduced: bool) -> (Game, Fx, Vec<(usize, u16)>) {
        let mut g = game();
        let mut fx = Fx::new(reduced, 0);
        fx.reset(g.mines_left());
        g.sweep(40);
        let events = g.take_events();
        let cells = events
            .iter()
            .find_map(|e| match e {
                Event::Opened { cells, .. } => Some(cells.clone()),
                _ => None,
            })
            .unwrap();
        for e in &events {
            fx.handle(e, &g);
        }
        (g, fx, cells)
    }

    fn run(fx: &mut Fx, seconds: f32, mines: i32) {
        for _ in 0..(seconds / DT).round() as usize {
            fx.update(DT, mines);
        }
    }

    #[test]
    fn easing_runs_from_nought_to_one() {
        for f in [ease_out, spring] {
            assert_eq!(f(0.0), 0.0);
            assert!((f(1.0) - 1.0).abs() < 1e-6);
            assert_eq!(f(-3.0), 0.0);
            assert!((f(7.0) - 1.0).abs() < 1e-6);
        }
        // The spring goes past its mark on the way, but not far.
        let peak = (0..=100)
            .map(|i| spring(i as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!(peak > 1.05 && peak < 1.25, "{peak}");
    }

    #[test]
    fn an_opening_spreads_from_where_it_was_swept() {
        let (_, mut fx, cells) = opened(false);
        assert!(cells.len() > 8);
        let far = cells.iter().max_by_key(|c| c.1).unwrap();
        // At first every cell still has its snow.
        assert!(cells.iter().all(|c| fx.cover(c.0) == 1.0));
        // A moment later the swept cell is clearing and the far edge hasn't begun.
        run(&mut fx, 0.06, 10);
        assert!(fx.cover(40) < 0.6);
        assert_eq!(fx.cover(far.0), 1.0);
        // Nearer cells are never behind further ones.
        for a in &cells {
            for b in &cells {
                if a.1 < b.1 {
                    assert!(fx.cover(a.0) <= fx.cover(b.0));
                }
            }
        }
        // And it's all done within the wave and one cell's sweep.
        run(&mut fx, WAVE_TIME + SWEEP_TIME, 10);
        assert!(cells.iter().all(|c| fx.cover(c.0) == 0.0));
        assert!(!fx.busy());
    }

    #[test]
    fn the_biggest_opening_takes_no_longer() {
        // An empty Expert-sized board opens all at once: 480 cells, 29 steps across.
        let field = crate::core::field::Field::new(30, 16, &[0]);
        let mut g = Game::on_field(Difficulty::Custom, 0, field);
        let mut fx = Fx::new(false, 0);
        g.sweep(479);
        for e in g.take_events() {
            fx.handle(&e, &g);
        }
        run(&mut fx, WAVE_TIME + SWEEP_TIME + 0.02, 0);
        assert!((0..480).all(|i| fx.cover(i) == 0.0));
    }

    #[test]
    fn a_sprig_springs_up_and_a_removed_one_is_just_gone() {
        let (mut g, mut fx, _) = opened(false);
        let hidden = (0..81).find(|&i| g.cell(i) == Cell::Hidden).unwrap();
        g.mark(hidden, false);
        for e in g.take_events() {
            fx.handle(&e, &g);
        }
        assert_eq!(fx.sprig(hidden), 0.0);
        run(&mut fx, PLANT_TIME * 0.6, 9);
        assert!(fx.sprig(hidden) > 1.0);
        run(&mut fx, PLANT_TIME, 9);
        assert_eq!(fx.sprig(hidden), 1.0);
        // One that isn't moving stands at full height.
        assert_eq!(fx.sprig(0), 1.0);
    }

    #[test]
    fn the_count_rolls_to_its_new_value() {
        let mut fx = Fx::new(false, 0);
        fx.reset(99);
        assert_eq!(fx.mines_left(), 99);
        // One sprig: there within a tenth of a second.
        run(&mut fx, 0.1, 98);
        assert_eq!(fx.mines_left(), 98);
        // A cleared lake plants the rest: it rolls down, passing through the middle.
        fx.update(DT, 0);
        let on_the_way = fx.mines_left();
        assert!(on_the_way < 98 && on_the_way > 50, "{on_the_way}");
        run(&mut fx, 1.0, 0);
        assert_eq!(fx.mines_left(), 0);
        // It can go below nought, as the count can.
        run(&mut fx, 0.3, -2);
        assert_eq!(fx.mines_left(), -2);
    }

    #[test]
    fn on_thin_ice_the_hole_opens_then_the_others_nearest_first() {
        let (mut g, mut fx, _) = opened(false);
        let mine = View::of(&g).deduce().cells(Know::Mine).next().unwrap();
        g.sweep(mine);
        for e in g.take_events() {
            fx.handle(&e, &g);
        }
        let field = g.revealed().unwrap();
        let others: Vec<usize> = (0..81).filter(|&i| field.is_mine(i) && i != mine).collect();
        assert_eq!(others.len(), 9);
        assert_eq!(fx.hole(mine), 0.0);
        assert_eq!(fx.cracks(), 0.0);
        run(&mut fx, BREAK_TIME, 9);
        assert!(fx.hole(mine) > 0.99);
        assert!(fx.cracks() > 0.5 && fx.cracks() < 1.0);
        // None of the others is fully open yet, and nearer ones are never behind.
        assert!(others.iter().all(|&i| fx.hole(i) < 1.0));
        let d = |i: usize| {
            let (dx, dy) = (
                (i % 9) as f32 - (mine % 9) as f32,
                (i / 9) as f32 - (mine / 9) as f32,
            );
            dx * dx + dy * dy
        };
        run(&mut fx, 0.4, 9);
        for &a in &others {
            for &b in &others {
                if d(a) < d(b) {
                    assert!(fx.hole(a) >= fx.hole(b));
                }
            }
        }
        // All there before the results card comes up.
        run(&mut fx, HOLES_TIME + BREAK_TIME - 0.6, 9);
        assert!(others.iter().all(|&i| fx.hole(i) == 1.0));
        assert_eq!(fx.cracks(), 1.0);
    }

    #[test]
    fn a_cleared_lake_plants_its_sprigs_in_turn_and_is_skated_across() {
        let mut g = game();
        let mut fx = Fx::new(false, 0);
        assert_eq!(fx.skate(), None);
        while crate::dev::step(&mut g) {}
        assert!(g.is_won());
        let events = g.take_events();
        let planted = events
            .iter()
            .find_map(|e| match e {
                Event::Won { planted } => Some(planted.clone()),
                _ => None,
            })
            .unwrap();
        for e in &events {
            fx.handle(e, &g);
        }
        assert_eq!(fx.skate(), Some(0.0));
        run(&mut fx, SKATE_TIME / 2.0, 0);
        assert!((fx.skate().unwrap() - 0.5).abs() < 0.05);
        run(&mut fx, SKATE_TIME, 0);
        assert_eq!(fx.skate(), Some(1.0));
        assert!(planted.iter().all(|&i| fx.sprig(i) == 1.0));
    }

    #[test]
    fn a_number_that_cant_be_swept_round_flashes_its_covered_neighbours() {
        let (mut g, mut fx, _) = opened(false);
        // A number with covered neighbours and no flags.
        let number = (0..81)
            .find(|&i| g.number(i).is_some_and(|n| n > 0))
            .unwrap();
        g.sweep(number);
        let events = g.take_events();
        assert_eq!(events, [Event::Unsatisfied { cell: number }]);
        fx.handle(&events[0], &g);
        let flashing: Vec<usize> = (0..81).filter(|&i| fx.flash(i) > 0.0).collect();
        assert!(!flashing.is_empty());
        assert!(flashing.iter().all(|&i| g.cell(i) == Cell::Hidden));
        run(&mut fx, FLASH_TIME + 0.02, 10);
        assert!((0..81).all(|i| fx.flash(i) == 0.0));
    }

    #[test]
    fn reduced_motion_shows_everything_where_it_ends_up() {
        let (mut g, mut fx, cells) = opened(true);
        assert!(cells.iter().all(|c| fx.cover(c.0) == 0.0));
        let hidden = (0..81).find(|&i| g.cell(i) == Cell::Hidden).unwrap();
        g.mark(hidden, false);
        for e in g.take_events() {
            fx.handle(&e, &g);
        }
        assert_eq!(fx.sprig(hidden), 1.0);
        fx.update(DT, 4);
        assert_eq!(fx.mines_left(), 4);
        let mine = View::of(&g)
            .deduce()
            .cells(Know::Mine)
            .find(|&i| i != hidden)
            .unwrap();
        g.sweep(mine);
        for e in g.take_events() {
            fx.handle(&e, &g);
        }
        let field = g.revealed().unwrap();
        assert!((0..81)
            .filter(|&i| field.is_mine(i))
            .all(|i| fx.hole(i) == 1.0));
        assert_eq!(fx.cracks(), 1.0);
        fx.set_theme(3);
        assert_eq!(fx.palette(), THEMES[3].palette);
        // Switching it on mid-flight settles what was moving.
        let (_, mut fx, cells) = opened(false);
        fx.set_reduced(true);
        assert!(cells.iter().all(|c| fx.cover(c.0) == 0.0));
    }

    #[test]
    fn a_new_theme_washes_in() {
        let mut fx = Fx::new(false, 0);
        assert_eq!(fx.palette(), THEMES[0].palette);
        fx.set_theme(2);
        assert_eq!(fx.theme(), 2);
        assert_eq!(fx.palette(), THEMES[0].palette);
        run(&mut fx, 0.3, 0);
        let mid = fx.palette();
        assert!(mid != THEMES[0].palette && mid != THEMES[2].palette);
        run(&mut fx, THEME_FADE, 0);
        assert_eq!(fx.palette(), THEMES[2].palette);
        // Out of range is the last theme, not a crash.
        fx.set_theme(99);
        assert_eq!(fx.theme(), THEMES.len() - 1);
    }

    #[test]
    fn a_new_board_starts_still() {
        let (g, mut fx, cells) = opened(false);
        assert!(fx.busy());
        fx.reset(g.mines_left());
        assert!(!fx.busy());
        assert!(cells.iter().all(|c| fx.cover(c.0) == 0.0));
    }
}
