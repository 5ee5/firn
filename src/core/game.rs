//! The rules: sweeping, marking and chording on a board, the clock, and how a game ends.
//!
//! The mines are laid when the first cell is swept, so that it's always safe and always opens
//! an area (see `generate.rs`). Every move is recorded, so a game replays exactly from its
//! board, its seed and its moves.

use std::collections::VecDeque;

use super::code::short_seed;
use super::difficulty::{Difficulty, Spec};
use super::field::{neighbours, Field};
use super::generate::generate;
use super::hint::{hint, Hint};
use super::rng::Rng;
use super::score;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Hidden,
    Flagged,
    Questioned,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Nothing swept yet: the clock hasn't started and there's no telling where the mines are.
    Ready,
    Playing,
    /// Over, with the seconds since.
    Won(f32),
    Lost(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sweeps a covered cell, or chords an open number.
    Sweep(usize),
    /// Flags a covered cell, or takes its mark off. With `questions`, a flag becomes a
    /// question mark first.
    Mark {
        cell: usize,
        questions: bool,
    },
    TogglePause,
    /// Shows a cell that can be known to be safe, and why. The game counts as assisted after.
    Hint,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Cells came open, each with its distance in steps from where the sweep began, nearest
    /// first.
    Opened {
        cells: Vec<(usize, u16)>,
        chord: bool,
    },
    /// A cell's mark changed to this.
    Marked {
        cell: usize,
        to: Cell,
    },
    /// A number was tapped with covered neighbours but the wrong number of flags round it.
    Unsatisfied {
        cell: usize,
    },
    /// A flag was swept (it stays), or a daily board was begun somewhere else than its marked
    /// cell.
    Refused {
        cell: usize,
    },
    /// The sweep hit these mines.
    Lost {
        hit: Vec<usize>,
    },
    /// Every safe cell is open. These mines had no flag yet and get one.
    Won {
        planted: Vec<usize>,
    },
    Paused(bool),
    /// This cell is being shown, with the numbers that prove it.
    Hinted {
        cell: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Sweep,
    Chord,
    Flag,
    Question,
    Unmark,
}

/// One move that changed something, as recorded for a replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub kind: MoveKind,
    pub cell: usize,
}

/// Mixed into a daily board's seed to choose its first cell.
const START_SALT: u64 = 0x57A2_7CE1_1F12_4E5B;

pub struct Game {
    pub difficulty: Difficulty,
    pub spec: Spec,
    /// The seed this board came from: with the same moves it replays exactly.
    pub seed: u64,
    pub phase: Phase,
    paused: bool,
    /// Seconds played, not counting pauses.
    pub time: f32,
    /// Every move so far, in order.
    pub moves: Vec<Move>,
    /// When each was made, by the game's clock.
    pub times: Vec<f32>,
    /// Whether a hint was ever shown: such a game gets no best time, gallery place or replay.
    pub assisted: bool,
    /// The hint being shown, until the next move.
    hint: Option<Hint>,
    /// The mines, once they're laid.
    field: Option<Field>,
    cells: Vec<Cell>,
    flags: usize,
    open: usize,
    /// The mines the losing sweep hit.
    hit: Vec<usize>,
    /// The cell this board has to be begun at: the daily board's and one's from a code, so
    /// they're the same for everyone.
    start: Option<usize>,
    events: Vec<Event>,
}

impl Game {
    pub fn new(difficulty: Difficulty, spec: Spec, seed: u64) -> Self {
        let start = (difficulty == Difficulty::Daily).then(|| Self::daily_start(spec, seed));
        Self {
            difficulty,
            spec,
            seed,
            phase: Phase::Ready,
            paused: false,
            time: 0.0,
            moves: Vec::new(),
            times: Vec::new(),
            assisted: false,
            hint: None,
            field: None,
            cells: vec![Cell::Hidden; spec.cells()],
            flags: 0,
            open: 0,
            hit: Vec::new(),
            start,
            events: Vec::new(),
        }
    }

    /// The first cell of a daily board.
    pub fn daily_start(spec: Spec, seed: u64) -> usize {
        // Off the edge, so the opening has room.
        let mut rng = Rng::new(seed ^ START_SALT);
        let x = 2 + rng.below(spec.width - 4);
        let y = 2 + rng.below(spec.height - 4);
        y * spec.width + x
    }

    /// The same board, to be begun at `cell` and nowhere else.
    pub fn begin_at(mut self, cell: usize) -> Self {
        self.start = Some(cell);
        self
    }

    pub fn cell(&self, i: usize) -> Cell {
        self.cells[i]
    }

    /// The number on an open cell; `None` while it's covered.
    pub fn number(&self, i: usize) -> Option<u8> {
        match (&self.field, self.cells[i]) {
            (Some(f), Cell::Open) => Some(f.count(i)),
            _ => None,
        }
    }

    /// What's under the snow, for showing once the game is over. `None` until then, so nothing
    /// that draws or plays can peek.
    pub fn revealed(&self) -> Option<&Field> {
        self.field.as_ref().filter(|_| self.is_over())
    }

    /// Where the mines are, once they're laid, for keeping a game to pick up later. Only the
    /// saves ask; nothing that draws or plays may.
    pub fn laid(&self) -> Option<&Field> {
        self.field.as_ref()
    }

    /// Whether the losing sweep hit the mine at `i`.
    pub fn was_hit(&self, i: usize) -> bool {
        self.hit.contains(&i)
    }

    /// The cell the board has to be begun at, while it hasn't been.
    pub fn start(&self) -> Option<usize> {
        self.start.filter(|_| self.phase == Phase::Ready)
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Won(_) | Phase::Lost(_))
    }

    pub fn is_won(&self) -> bool {
        matches!(self.phase, Phase::Won(_))
    }

    /// Seconds since the game ended.
    pub fn over_for(&self) -> Option<f32> {
        match self.phase {
            Phase::Won(t) | Phase::Lost(t) => Some(t),
            _ => None,
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Mines not yet flagged. Below zero when there are too many flags.
    pub fn mines_left(&self) -> i32 {
        self.spec.mines as i32 - self.flags as i32
    }

    /// How much of the safe ground is open, 0 to 1.
    pub fn swept(&self) -> f32 {
        self.open as f32 / (self.spec.cells() - self.spec.mines) as f32
    }

    /// The board's 3BV; 0 until it's laid.
    pub fn three_bv(&self) -> u32 {
        self.field.as_ref().map_or(0, score::three_bv)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Sweep(i) => self.sweep(i),
            Action::Mark { cell, questions } => self.mark(cell, questions),
            Action::TogglePause => self.toggle_pause(),
            Action::Hint => self.ask(),
        }
    }

    /// Looks for a hint to show. Before the first sweep there's nothing to know, and nothing
    /// is held against the player for asking.
    fn ask(&mut self) {
        if !self.live() || self.phase == Phase::Ready {
            return;
        }
        self.hint = hint(self);
        if let Some(h) = &self.hint {
            self.assisted = true;
            self.events.push(Event::Hinted { cell: h.cell });
        }
    }

    /// The hint being shown, if there is one.
    pub fn hint(&self) -> Option<&Hint> {
        self.hint.as_ref()
    }

    /// The seed of the board that follows this one: its own again for the daily lake, which is
    /// the same all day, and otherwise one drawn from this seed, so a whole session replays
    /// from its first.
    pub fn next_seed(&self) -> u64 {
        match self.difficulty {
            Difficulty::Daily => self.seed,
            _ => short_seed(Rng::new(self.seed).next_u64()),
        }
    }

    /// Pauses or resumes. Does nothing once the game is over.
    pub fn toggle_pause(&mut self) {
        if !self.is_over() {
            self.paused = !self.paused;
            self.events.push(Event::Paused(self.paused));
        }
    }

    /// Advances the clocks.
    pub fn update(&mut self, dt: f32) {
        match &mut self.phase {
            Phase::Playing if !self.paused => self.time += dt,
            Phase::Won(t) | Phase::Lost(t) => *t += dt,
            _ => {}
        }
    }

    fn live(&self) -> bool {
        !self.paused && !self.is_over()
    }

    fn around(&self, i: usize) -> impl Iterator<Item = usize> {
        neighbours(self.spec.width, self.spec.height, i)
    }

    /// Sweeps a covered cell; on an open number, chords.
    pub fn sweep(&mut self, i: usize) {
        if !self.live() || i >= self.cells.len() {
            return;
        }
        match self.cells[i] {
            Cell::Open => self.chord(i),
            Cell::Flagged => self.events.push(Event::Refused { cell: i }),
            Cell::Hidden | Cell::Questioned => {
                if self.phase == Phase::Ready {
                    if self.start.is_some_and(|s| s != i) {
                        self.events.push(Event::Refused { cell: i });
                        return;
                    }
                    if self.field.is_none() {
                        self.field =
                            Some(generate(self.difficulty.level(), self.spec, i, self.seed));
                    }
                    self.phase = Phase::Playing;
                }
                self.record(MoveKind::Sweep, i);
                self.uncover(&[i], false);
            }
        }
    }

    /// On an open number with as many flags round it as it says: sweeps its other covered
    /// neighbours all at once.
    fn chord(&mut self, i: usize) {
        let covered: Vec<usize> = self
            .around(i)
            .filter(|&j| matches!(self.cells[j], Cell::Hidden | Cell::Questioned))
            .collect();
        if covered.is_empty() {
            return;
        }
        let flags = self
            .around(i)
            .filter(|&j| self.cells[j] == Cell::Flagged)
            .count();
        if self.number(i).map(usize::from) != Some(flags) {
            self.events.push(Event::Unsatisfied { cell: i });
            return;
        }
        self.record(MoveKind::Chord, i);
        self.uncover(&covered, true);
    }

    /// Opens `from`, and the whole area round any of them that touches no mine. Flagged cells
    /// in the way stay covered. Then settles whether the game is won or lost.
    fn uncover(&mut self, from: &[usize], chord: bool) {
        let Some(field) = self.field.as_ref() else {
            return;
        };
        let (w, h) = (self.spec.width, self.spec.height);
        let mut opened = Vec::new();
        let mut queue = VecDeque::new();
        for &i in from {
            if field.is_mine(i) {
                self.hit.push(i);
            } else {
                self.cells[i] = Cell::Open;
                queue.push_back((i, u16::from(chord)));
            }
        }
        while let Some((i, d)) = queue.pop_front() {
            opened.push((i, d));
            if field.count(i) > 0 {
                continue;
            }
            for j in neighbours(w, h, i) {
                if matches!(self.cells[j], Cell::Hidden | Cell::Questioned) {
                    self.cells[j] = Cell::Open;
                    queue.push_back((j, d + 1));
                }
            }
        }
        self.open += opened.len();
        if !opened.is_empty() {
            self.events.push(Event::Opened {
                cells: opened,
                chord,
            });
        }
        if !self.hit.is_empty() {
            self.phase = Phase::Lost(0.0);
            self.events.push(Event::Lost {
                hit: self.hit.clone(),
            });
        } else if self.open == self.spec.cells() - self.spec.mines {
            let planted: Vec<usize> = (0..self.cells.len())
                .filter(|&i| matches!(self.cells[i], Cell::Hidden | Cell::Questioned))
                .collect();
            for &i in &planted {
                self.cells[i] = Cell::Flagged;
            }
            self.flags = self.spec.mines;
            self.phase = Phase::Won(0.0);
            self.events.push(Event::Won { planted });
        }
    }

    /// Flags a covered cell, or takes its mark off; with `questions`, a flag turns into a
    /// question mark first.
    pub fn mark(&mut self, i: usize, questions: bool) {
        if !self.live() || i >= self.cells.len() {
            return;
        }
        let to = match self.cells[i] {
            Cell::Open => return,
            Cell::Hidden => Cell::Flagged,
            Cell::Flagged if questions => Cell::Questioned,
            Cell::Flagged | Cell::Questioned => Cell::Hidden,
        };
        self.set_mark(i, to);
    }

    fn set_mark(&mut self, i: usize, to: Cell) {
        self.flags -= usize::from(self.cells[i] == Cell::Flagged);
        self.flags += usize::from(to == Cell::Flagged);
        self.cells[i] = to;
        let kind = match to {
            Cell::Flagged => MoveKind::Flag,
            Cell::Questioned => MoveKind::Question,
            _ => MoveKind::Unmark,
        };
        self.record(kind, i);
        self.events.push(Event::Marked { cell: i, to });
    }

    fn record(&mut self, kind: MoveKind, cell: usize) {
        self.moves.push(Move { kind, cell });
        self.times.push(self.time);
        // The board is about to be another one.
        self.hint = None;
    }

    /// Plays a recorded move. Returns whether it did what the record says it did.
    pub fn play(&mut self, m: Move) -> bool {
        if !self.live() || m.cell >= self.cells.len() {
            return false;
        }
        let before = self.moves.len();
        match (m.kind, self.cells[m.cell]) {
            (MoveKind::Sweep, Cell::Hidden | Cell::Questioned) | (MoveKind::Chord, Cell::Open) => {
                self.sweep(m.cell)
            }
            (MoveKind::Flag, Cell::Hidden | Cell::Questioned) => {
                self.set_mark(m.cell, Cell::Flagged)
            }
            (MoveKind::Question, Cell::Hidden | Cell::Flagged) => {
                self.set_mark(m.cell, Cell::Questioned)
            }
            (MoveKind::Unmark, Cell::Flagged | Cell::Questioned) => {
                self.set_mark(m.cell, Cell::Hidden)
            }
            _ => return false,
        }
        self.moves.len() > before
    }

    /// A game on mines already laid, as a replay or a kept board has them: the first sweep
    /// lays nothing, and may be anywhere.
    pub fn on_field(difficulty: Difficulty, seed: u64, field: Field) -> Self {
        let spec = Spec::new(field.width(), field.height(), field.mine_count());
        let mut g = Self::new(difficulty, spec, seed);
        g.field = Some(field);
        g.start = None;
        g
    }

    /// A game on a field of the test's own making, begun but with nothing open.
    #[cfg(test)]
    pub fn on(field: Field) -> Self {
        let spec = Spec::new(field.width(), field.height(), field.mine_count());
        let mut g = Self::new(Difficulty::Custom, spec, 0);
        g.field = Some(field);
        g.phase = Phase::Playing;
        g
    }

    /// The mines, for tests that need to know.
    #[cfg(test)]
    pub fn field(&self) -> &Field {
        self.field.as_ref().expect("nothing swept yet")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::solver::{Know, Level, View};

    /// Two mines on the left, an opening on the right:
    /// ```text
    /// * 1 . .
    /// 2 2 . .
    /// * 1 . .
    /// ```
    fn small() -> Game {
        Game::on(Field::parse(&["*...", "....", "*..."]))
    }

    fn flag(g: &mut Game, i: usize) {
        g.mark(i, false);
    }

    fn beginner(seed: u64) -> Game {
        Game::new(Difficulty::Beginner, Spec::new(9, 9, 10), seed)
    }

    #[test]
    fn the_first_sweep_is_safe_and_opens_an_area() {
        for seed in 0..200 {
            for start in [0, 4, 40, 80] {
                let mut g = beginner(seed);
                g.sweep(start);
                assert_ne!(g.phase, Phase::Ready);
                assert!(!matches!(g.phase, Phase::Lost(_)));
                assert_eq!(g.number(start), Some(0));
                assert_eq!(g.field().mine_count(), 10);
                assert!(g.open >= 4);
            }
        }
    }

    /// Plays `g` from `start` to the end the way the solver does, through the game's own
    /// moves and seeing only what a player sees. Returns how many moves it took.
    fn play_by_logic(g: &mut Game, start: usize) -> usize {
        play_at(g, start, g.difficulty.level())
    }

    fn play_at(g: &mut Game, start: usize, level: Level) -> usize {
        g.sweep(start);
        let mut moves = 1;
        while !g.is_over() {
            let view = View::of(g).deduce_at(level, g.spec.mines);
            let safe: Vec<usize> = view.cells(Know::Safe).collect();
            let mines: Vec<usize> = view
                .cells(Know::Mine)
                .filter(|&i| g.cell(i) != Cell::Flagged)
                .collect();
            if safe.is_empty() {
                break;
            }
            for i in mines {
                g.mark(i, false);
                moves += 1;
            }
            for i in safe {
                // An earlier sweep's flood may have opened it already.
                if g.cell(i) == Cell::Hidden {
                    g.sweep(i);
                    moves += 1;
                }
            }
        }
        moves
    }

    #[test]
    fn every_board_can_be_won_by_logic_alone_through_the_game_itself() {
        let any = Spec::new(12, 10, 28);
        let mut rng = Rng::new(0xB07);
        for (difficulty, seeds) in [
            (Difficulty::Beginner, 120),
            (Difficulty::Intermediate, 40),
            (Difficulty::Expert, 12),
            (Difficulty::Custom, 60),
            (Difficulty::Daily, 40),
            (Difficulty::HardIntermediate, 40),
            (Difficulty::HardExpert, 20),
        ] {
            for seed in 0..seeds {
                for tall in [false, true] {
                    let spec = difficulty.spec(any, tall);
                    let mut g = Game::new(difficulty, spec, seed);
                    let start = g.start().unwrap_or_else(|| rng.below(spec.cells()));
                    play_by_logic(&mut g, start);
                    assert!(g.is_won(), "{difficulty:?} seed {seed}");
                    assert_eq!(g.mines_left(), 0);
                    // And the record of it plays back to the same end.
                    let mut again = Game::new(difficulty, spec, seed);
                    assert!(g.moves.iter().all(|&m| again.play(m)));
                    assert!(again.is_won());
                }
            }
        }
    }

    #[test]
    fn the_basic_rules_get_stuck_part_way_through_every_hard_board() {
        // The same bot with only the two basic rules: it never steps on a mine, and never
        // gets to the end.
        for (difficulty, seeds) in [
            (Difficulty::HardIntermediate, 40),
            (Difficulty::HardExpert, 15),
        ] {
            for seed in 0..seeds {
                let spec = difficulty.spec(Spec::new(9, 9, 10), false);
                let mut g = Game::new(difficulty, spec, seed);
                play_at(&mut g, spec.cells() / 2, Level::Basic);
                assert_eq!(g.phase, Phase::Playing, "{difficulty:?} seed {seed}");
                assert!(g.swept() < 1.0);
                // The hard rules carry on from right there to the end.
                let from = spec.cells() / 2;
                play_at(&mut g, from, Level::Hard);
                assert!(g.is_won(), "{difficulty:?} seed {seed}");
            }
        }
    }

    #[test]
    fn the_daily_board_is_the_same_for_everyone() {
        let spec = Difficulty::Daily.spec(Spec::new(9, 9, 10), false);
        let seed = crate::core::daily::seed(20_805);
        let (mut a, mut b) = (
            Game::new(Difficulty::Daily, spec, seed),
            Game::new(Difficulty::Daily, spec, seed),
        );
        let start = a.start().unwrap();
        // One of them tries somewhere else first and plants a flag.
        b.sweep(0);
        b.mark(3, false);
        a.sweep(start);
        b.sweep(start);
        assert_eq!(a.field(), b.field());
        let other = Game::new(Difficulty::Daily, spec, crate::core::daily::seed(20_806));
        assert_ne!(other.seed, a.seed);
    }

    #[test]
    fn sweeping_a_number_opens_only_it() {
        let mut g = small();
        g.sweep(1);
        assert_eq!(g.open, 1);
        assert_eq!(g.number(1), Some(1));
        assert_eq!(g.number(0), None);
        assert_eq!(
            g.take_events(),
            [Event::Opened {
                cells: vec![(1, 0)],
                chord: false
            }]
        );
    }

    #[test]
    fn sweeping_open_ice_floods_to_the_numbers_round_it() {
        let mut g = small();
        g.sweep(3);
        // The two right columns are zeros; the second column borders them.
        assert_eq!(g.open, 9);
        assert_eq!(g.number(5), Some(2));
        assert_eq!(g.cell(4), Cell::Hidden);
        let Event::Opened { cells, .. } = &g.take_events()[0] else {
            panic!("no opening");
        };
        // Nearest first, so the wave can spread out from the broom.
        assert_eq!(cells[0], (3, 0));
        assert!(cells.windows(2).all(|w| w[0].1 <= w[1].1));
        assert_eq!(cells.last().unwrap().1, 2);
    }

    #[test]
    fn a_flood_goes_round_flags_and_through_question_marks() {
        let mut g = small();
        flag(&mut g, 2);
        g.mark(6, true);
        g.mark(6, true);
        assert_eq!(g.cell(6), Cell::Questioned);
        g.sweep(3);
        assert_eq!(g.cell(2), Cell::Flagged);
        assert_eq!(g.cell(6), Cell::Open);
        assert_eq!(g.open, 8);
    }

    #[test]
    fn a_flag_cant_be_swept() {
        let mut g = small();
        flag(&mut g, 0);
        g.take_events();
        g.sweep(0);
        assert_eq!(g.phase, Phase::Playing);
        assert_eq!(g.take_events(), [Event::Refused { cell: 0 }]);
        // Nor is the try recorded as a move.
        assert_eq!(g.moves.len(), 1);
    }

    #[test]
    fn marks_cycle_with_and_without_questions() {
        let mut g = small();
        for to in [Cell::Flagged, Cell::Hidden, Cell::Flagged] {
            g.mark(0, false);
            assert_eq!(g.cell(0), to);
        }
        assert_eq!(g.mines_left(), 1);
        for to in [Cell::Questioned, Cell::Hidden, Cell::Flagged] {
            g.mark(0, true);
            assert_eq!(g.cell(0), to);
        }
        // Turning questions off leaves one behind as it was; it clears like a flag.
        g.mark(0, true);
        g.mark(0, false);
        assert_eq!(g.cell(0), Cell::Hidden);
        assert_eq!(g.mines_left(), 2);
        // An open cell takes no mark.
        g.sweep(1);
        g.mark(1, false);
        assert_eq!(g.cell(1), Cell::Open);
    }

    #[test]
    fn the_counter_can_go_below_zero() {
        let mut g = small();
        for i in 0..3 {
            flag(&mut g, i);
        }
        assert_eq!(g.mines_left(), -1);
    }

    #[test]
    fn chording_a_satisfied_number_opens_the_rest() {
        let mut g = small();
        g.sweep(1);
        flag(&mut g, 0);
        g.take_events();
        g.sweep(1);
        assert!(matches!(
            &g.take_events()[0],
            Event::Opened { chord: true, .. }
        ));
        assert!(g.is_won() || g.phase == Phase::Playing);
        assert_eq!(g.cell(4), Cell::Open);
        assert_eq!(g.cell(3), Cell::Open);
        assert_eq!(g.moves.last().unwrap().kind, MoveKind::Chord);
    }

    #[test]
    fn chording_needs_exactly_the_right_flags() {
        let mut g = small();
        g.sweep(1);
        g.take_events();
        g.sweep(1);
        assert_eq!(g.take_events(), [Event::Unsatisfied { cell: 1 }]);
        flag(&mut g, 0);
        flag(&mut g, 4);
        g.take_events();
        g.sweep(1);
        assert_eq!(g.take_events(), [Event::Unsatisfied { cell: 1 }]);
        assert_eq!(g.open, 1);
        assert_eq!(g.moves.len(), 3);
    }

    #[test]
    fn chording_with_nothing_left_to_open_does_nothing() {
        let mut g = Game::on(Field::parse(&["*...*", "....."]));
        g.sweep(2);
        flag(&mut g, 0);
        flag(&mut g, 4);
        g.take_events();
        let opened = g.open;
        g.sweep(2);
        assert_eq!((g.take_events(), g.open), (vec![], opened));
    }

    #[test]
    fn chording_on_a_wrong_flag_loses() {
        let mut g = small();
        g.sweep(1);
        flag(&mut g, 4);
        g.take_events();
        g.sweep(1);
        assert!(matches!(g.phase, Phase::Lost(_)));
        assert!(g.was_hit(0) && !g.was_hit(8));
        // The safe neighbours opened too.
        assert_eq!(g.cell(2), Cell::Open);
        assert!(g.take_events().contains(&Event::Lost { hit: vec![0] }));
    }

    #[test]
    fn sweeping_a_mine_loses_and_then_nothing_moves() {
        let mut g = small();
        assert!(g.revealed().is_none());
        g.sweep(8);
        assert_eq!(g.phase, Phase::Lost(0.0));
        assert_eq!(g.take_events(), [Event::Lost { hit: vec![8] }]);
        assert!(g.revealed().unwrap().is_mine(0));
        g.sweep(3);
        flag(&mut g, 0);
        g.toggle_pause();
        assert!(g.take_events().is_empty());
        assert_eq!(g.open, 0);
        assert!(!g.is_paused());
    }

    #[test]
    fn opening_every_safe_cell_wins_and_flags_the_rest() {
        let mut g = small();
        flag(&mut g, 0);
        g.sweep(3);
        assert_eq!(g.phase, Phase::Playing);
        assert!((g.swept() - 0.9).abs() < 1e-6);
        g.take_events();
        g.sweep(4);
        assert!(g.is_won());
        assert_eq!(g.swept(), 1.0);
        assert_eq!(g.mines_left(), 0);
        assert_eq!(g.cell(8), Cell::Flagged);
        assert!(g.take_events().contains(&Event::Won { planted: vec![8] }));
    }

    #[test]
    fn the_clock_runs_from_the_first_sweep_to_the_end_but_not_while_paused() {
        let mut g = beginner(1);
        g.update(1.0);
        flag(&mut g, 0);
        g.update(1.0);
        assert_eq!(g.time, 0.0);
        g.sweep(40);
        g.update(1.5);
        g.toggle_pause();
        g.update(5.0);
        let swept = g.open;
        g.sweep(1);
        flag(&mut g, 1);
        assert_eq!(g.open, swept, "paused games take no moves");
        g.toggle_pause();
        g.update(0.5);
        assert_eq!(g.time, 2.0);
        let mine = (0..81)
            .find(|&i| g.field().is_mine(i) && g.cell(i) == Cell::Hidden)
            .unwrap();
        g.sweep(mine);
        g.update(3.0);
        assert_eq!((g.time, g.over_for()), (2.0, Some(3.0)));
    }

    #[test]
    fn a_hint_shows_a_safe_cell_without_opening_it_and_marks_the_game() {
        let mut g = beginner(3);
        // Nothing to show yet, and no harm in asking.
        g.apply(Action::Hint);
        assert!(g.hint().is_none() && !g.assisted && g.take_events().is_empty());
        g.sweep(40);
        assert!(!g.assisted);
        g.take_events();
        let (open, moves) = (g.open, g.moves.len());
        g.apply(Action::Hint);
        let h = g.hint().cloned().unwrap();
        assert_eq!(g.take_events(), [Event::Hinted { cell: h.cell }]);
        assert!(g.assisted && !g.field().is_mine(h.cell));
        assert_eq!((g.open, g.moves.len()), (open, moves));
        assert_eq!(g.cell(h.cell), Cell::Hidden);
        // It stays until the next move, and the mark for good.
        g.toggle_pause();
        g.apply(Action::Hint);
        g.toggle_pause();
        assert_eq!(g.hint(), Some(&h));
        g.sweep(h.cell);
        assert!(g.hint().is_none() && g.assisted);
    }

    #[test]
    fn the_same_seed_and_moves_play_the_same_game() {
        let mut a = beginner(77);
        a.mark(3, true);
        a.mark(3, true);
        a.sweep(40);
        for i in 0..81 {
            if a.field().is_mine(i) {
                if a.cell(i) == Cell::Hidden {
                    flag(&mut a, i);
                }
            } else {
                a.sweep(i);
            }
        }
        assert!(a.is_won());
        let mut b = beginner(77);
        for &m in &a.moves {
            assert!(b.play(m), "{m:?}");
        }
        assert!(b.is_won());
        assert_eq!(
            (b.field(), &b.cells, &b.moves),
            (a.field(), &a.cells, &a.moves)
        );
        // A move that no longer fits is refused.
        assert!(!b.play(a.moves[0]));
        let mut c = beginner(77);
        c.sweep(40);
        assert!(!c.play(Move {
            kind: MoveKind::Sweep,
            cell: 40
        }));
        assert!(!c.play(Move {
            kind: MoveKind::Sweep,
            cell: 999
        }));
    }

    #[test]
    fn the_next_board_is_a_new_one_but_the_daily_comes_back() {
        let g = beginner(5);
        assert_ne!(g.next_seed(), 5);
        // The same every time, so a session replays from its first seed.
        assert_eq!(g.next_seed(), beginner(5).next_seed());
        assert_ne!(g.next_seed(), beginner(6).next_seed());
        let d = Game::new(Difficulty::Daily, Spec::new(16, 16, 40), 5);
        assert_eq!(d.next_seed(), 5);
    }

    #[test]
    fn the_daily_board_begins_at_its_marked_cell() {
        let mut g = Game::new(Difficulty::Daily, Spec::new(16, 16, 40), 99);
        let start = g.start().unwrap();
        g.sweep(if start == 0 { 1 } else { 0 });
        assert_eq!(g.phase, Phase::Ready);
        assert!(matches!(g.take_events()[..], [Event::Refused { .. }]));
        g.sweep(start);
        assert_ne!(g.phase, Phase::Ready);
        assert_eq!(g.start(), None);
        assert_eq!(beginner(1).start(), None);
    }
}
