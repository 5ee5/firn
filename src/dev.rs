//! Development aids, all from the environment, so the look can be checked without a person at
//! the screen:
//!
//! - `FIRN_SCREENSHOT=shot.png` saves the window as a PNG after a moment and quits.
//!   `shot.png:12` first plays 12 moves, the way the solver would, and `shot.png:12:5` takes
//!   the shot 5 frames after the last one (40 by default). Each frame counts as a sixtieth
//!   of a second, so `shot.png:12:6` is a tenth of a second into the last move's motion.
//! - `FIRN_SEED=123` fixes the first board's seed.
//! - `FIRN_WINDOW=540x1100` sets the window's size.
//! - `FIRN_PAUSED=1` pauses before the shot.
//! - `FIRN_DIFFICULTY=expert` starts on that board (see [`Difficulty::key`]), skipping the
//!   title screen.
//! - `FIRN_HINT=1` asks for a hint after the last move.
//! - `FIRN_LOSE=1` makes the last move a step onto thin ice.
//! - `FIRN_MENU=custom` opens that screen at the start (also `code`, `themes`, `stats`,
//!   `stats-hard`, `stats-daily`, `gallery`).
//! - `FIRN_CODE=FIRN-E-7K3Q-X2M9` has that typed on the `code` screen.
//! - `FIRN_THEME=3` shows the game in that theme, unlocked or not.

use macroquad::prelude::get_screen_data;

use crate::core::solver::{Know, View};
use crate::core::{Action, Cell, Difficulty, Game, Phase};

pub struct Shot {
    path: String,
    moves: u32,
    /// Frames to wait after the last move.
    wait: u32,
    frame: u32,
}

/// Frames between the next-to-last move and the last, so the earlier effects are done.
const SETTLE: u32 = 90;

fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v != "0")
}

impl Shot {
    pub fn from_env() -> Option<Self> {
        let v = std::env::var("FIRN_SCREENSHOT").ok()?;
        let mut parts = v.split(':');
        let path = parts.next()?.to_owned();
        let mut num = |d| parts.next().and_then(|n| n.parse().ok()).unwrap_or(d);
        let moves = num(0);
        let wait = num(40);
        Some(Self {
            path,
            moves,
            wait,
            frame: 0,
        })
    }

    pub fn window() -> Option<(i32, i32)> {
        let v = std::env::var("FIRN_WINDOW").ok()?;
        let (w, h) = v.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }

    pub fn seed() -> Option<u64> {
        std::env::var("FIRN_SEED").ok()?.parse().ok()
    }

    pub fn difficulty() -> Option<Difficulty> {
        Difficulty::from_key(&std::env::var("FIRN_DIFFICULTY").ok()?)
    }

    /// `FIRN_MENU`: a screen to open at the start.
    pub fn menu() -> Option<String> {
        std::env::var("FIRN_MENU").ok()
    }

    /// `FIRN_CODE`: what to have typed on the code screen.
    pub fn code() -> Option<String> {
        std::env::var("FIRN_CODE").ok()
    }

    /// `FIRN_THEME`: a theme to show the game in.
    pub fn theme() -> Option<usize> {
        std::env::var("FIRN_THEME").ok()?.parse().ok()
    }

    /// Whether there are moves to show, so the title screen should be skipped.
    pub fn plays(&self) -> bool {
        self.moves > 0
    }

    /// Counts a frame. Call once a frame, before `play`.
    pub fn tick(&mut self) {
        self.frame += 1;
    }

    /// Plays all but the last move at once, then the last on its own.
    pub fn play(&mut self, game: &mut Game) {
        if self.frame == 1 {
            for _ in 1..self.moves {
                // A second or so a move, so the clock and the records look lived in.
                if step(game) {
                    game.update(1.3);
                }
            }
        } else if self.frame == SETTLE && self.moves > 0 {
            if flag("FIRN_LOSE") {
                step_on_a_mine(game);
            } else {
                step(game);
            }
            if flag("FIRN_HINT") {
                game.apply(Action::Hint);
            }
        }
        if flag("FIRN_PAUSED") && self.frame == 2 {
            game.toggle_pause();
        }
    }

    /// Call after drawing. Returns true once the shot is saved and the game should quit.
    pub fn after_frame(&mut self) -> bool {
        let last = if self.moves > 0 { SETTLE } else { 0 };
        if self.frame < last + self.wait {
            return false;
        }
        get_screen_data().export_png(&self.path);
        true
    }
}

/// One sweep, as the solver would make it: the first cell it knows is safe. Every mine it
/// knows of is marked on the way. Returns whether there was a sweep to make.
pub fn step(game: &mut Game) -> bool {
    if game.phase == Phase::Ready {
        let (w, h) = (game.spec.width, game.spec.height);
        let first = game.start().unwrap_or((h / 2) * w + w / 2);
        game.sweep(first);
        return true;
    }
    let view = View::of(game).deduce_at(game.difficulty.level(), game.spec.mines);
    let mines: Vec<usize> = view
        .cells(Know::Mine)
        .filter(|&i| game.cell(i) != Cell::Flagged)
        .collect();
    for i in mines {
        game.mark(i, false);
    }
    let safe = view
        .cells(Know::Safe)
        .find(|&i| game.cell(i) != Cell::Flagged);
    safe.is_some_and(|i| {
        game.sweep(i);
        true
    })
}

/// Sweeps a cell the solver knows is a mine.
fn step_on_a_mine(game: &mut Game) {
    let view = View::of(game).deduce();
    let mine = view.cells(Know::Mine).next();
    if let Some(i) = mine {
        if game.cell(i) == Cell::Flagged {
            game.mark(i, false);
        }
        game.sweep(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Spec;

    #[test]
    fn stepping_plays_a_board_to_a_win() {
        for d in [Difficulty::Beginner, Difficulty::HardExpert] {
            let mut g = Game::new(d, d.spec(Spec::new(9, 9, 10), false), 7);
            let mut steps = 0;
            while step(&mut g) {
                steps += 1;
                assert!(steps < 500);
            }
            assert!(g.is_won());
        }
    }

    #[test]
    fn the_daily_board_is_begun_at_its_cell() {
        let mut g = Game::new(Difficulty::Daily, Spec::new(16, 16, 40), 3);
        let start = g.start().unwrap();
        assert!(step(&mut g));
        assert_eq!(g.number(start), Some(0));
    }

    #[test]
    fn stepping_on_a_mine_loses() {
        let mut g = Game::new(Difficulty::Beginner, Spec::new(9, 9, 10), 7);
        step(&mut g);
        step_on_a_mine(&mut g);
        assert!(matches!(g.phase, Phase::Lost(_)));
    }
}
