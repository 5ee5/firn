//! Racing your best: how far the best game of a kind had got at any moment, to set against
//! the one being played.

use crate::progress::Replay;

/// A kept game as how much of the lake was swept when.
#[derive(Clone, Debug, PartialEq)]
pub struct Race {
    /// After each move that opened anything: the seconds gone by, and the share swept, 0 to 1.
    steps: Vec<(f32, f32)>,
}

impl Race {
    pub fn against(replay: &Replay) -> Self {
        let mut game = replay.game();
        let mut steps: Vec<(f32, f32)> = Vec::new();
        for (&m, &t) in replay.moves.iter().zip(&replay.times) {
            game.play(m);
            let swept = game.swept();
            if steps.last().map_or(0.0, |s| s.1) < swept {
                steps.push((t, swept));
            }
        }
        Self { steps }
    }

    /// The share of the lake the best game had swept after `time` seconds.
    pub fn at(&self, time: f32) -> f32 {
        let done = self.steps.partition_point(|s| s.0 <= time);
        done.checked_sub(1).map_or(0.0, |i| self.steps[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Difficulty, Game, Spec};
    use crate::dev::step;

    #[test]
    fn the_best_game_is_as_far_along_as_it_was() {
        let mut g = Game::new(Difficulty::Beginner, Spec::new(9, 9, 10), 11);
        let mut seen = vec![(0.0, 0.0)];
        while !g.is_over() {
            step(&mut g);
            seen.push((g.time, g.swept()));
            g.update(2.5);
        }
        assert!(g.is_won());
        let replay = Replay::of(&g).unwrap();
        // It's the same from the file.
        let replay = Replay::parse(&replay.format()).unwrap();
        let race = Race::against(&replay);
        for &(t, swept) in &seen[1..] {
            assert_eq!(race.at(t + 0.1), swept, "after {t} s");
        }
        assert!(race.at(0.0) > 0.0, "the first sweep is at once");
        assert_eq!(race.at(9999.0), 1.0);
        let mut last = 0.0;
        for i in 0..400 {
            let now = race.at(i as f32 * 0.25);
            assert!(now >= last);
            last = now;
        }
    }
}
