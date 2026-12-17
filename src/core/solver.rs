//! A solver that plays the way a careful person does, with two rules and no guessing. A board
//! is only offered if this solver clears it (see `generate.rs` and docs/GENERATION.md).
//!
//! It knows what a player knows: the numbers on open cells. Each open number is a
//! *constraint*: of the covered cells round it, exactly so many are mines.
//!
//! 1. **One number.** If a number already has all its mines, the rest of its neighbours are
//!    safe. If it needs as many mines as it has covered neighbours, they're all mines.
//! 2. **Two numbers.** Two numbers that share covered neighbours limit each other. The shared
//!    cells can hold only so many mines and must hold at least so many, which pins down how
//!    many are left for the cells only one of them touches. When that's none, those are safe;
//!    when it's all of them, they're mines. This covers the subset patterns (1-1, 1-2 and
//!    their kin) and overlaps where neither is inside the other (1-2-1 and the like).
//!
//! It never counts the mines left on the whole board, and never tries a guess to see what
//! follows.

use std::collections::VecDeque;

use super::field::{neighbours, within, Field};
use super::game::Game;

/// What's known about a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Know {
    Unknown,
    /// Worked out to be safe, but still covered: its number hasn't been seen.
    Safe,
    /// Open, showing this number.
    Open(u8),
    /// Worked out to be a mine.
    Mine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// From one number alone.
    Single,
    /// From two numbers together.
    Pair,
}

/// One deduction: these cells are safe and these are mines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub rule: Rule,
    pub safe: Vec<usize>,
    pub mines: Vec<usize>,
}

/// What a player can see and has worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    width: usize,
    height: usize,
    know: Vec<Know>,
}

/// The covered neighbours of a number, and how many of them are mines.
#[derive(Clone, Copy, Debug)]
struct Constraint {
    cells: [usize; 8],
    len: usize,
    mines: usize,
}

impl Constraint {
    fn cells(&self) -> &[usize] {
        &self.cells[..self.len]
    }
}

/// What two numbers say together about the cells only the first one touches: `Some(true)`
/// if they're all mines, `Some(false)` if they're all safe.
fn pair(a: &Constraint, b: &Constraint) -> Option<bool> {
    let shared = a.cells().iter().filter(|c| b.cells().contains(c)).count();
    let (only_a, only_b) = (a.len - shared, b.len - shared);
    if shared == 0 || only_a == 0 {
        return None;
    }
    // The shared cells hold at least what the others can't take, and at most what fits.
    let low = a
        .mines
        .saturating_sub(only_a)
        .max(b.mines.saturating_sub(only_b));
    let high = shared.min(a.mines).min(b.mines);
    if a.mines - low == 0 {
        Some(false)
    } else if a.mines - high == only_a {
        Some(true)
    } else {
        None
    }
}

impl View {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            know: vec![Know::Unknown; width * height],
        }
    }

    /// What a player of `game` can see: its open numbers and nothing else. Flags are the
    /// player's own guesses, so they don't count as known.
    pub fn of(game: &Game) -> Self {
        let mut v = Self::new(game.spec.width, game.spec.height);
        for (i, k) in v.know.iter_mut().enumerate() {
            if let Some(n) = game.number(i) {
                *k = Know::Open(n);
            }
        }
        v
    }

    /// Everything the two rules can work out from here without opening anything more: the
    /// same view with the mines they find marked [`Know::Mine`] and the cells they find safe
    /// marked [`Know::Safe`].
    pub fn deduce(self) -> View {
        let n = self.know.len();
        let mut run = Run::new(self, None);
        for i in 0..n {
            run.touch(i);
        }
        run.run();
        run.view
    }

    /// The cells with this knowledge.
    pub fn cells(&self, know: Know) -> impl Iterator<Item = usize> + '_ {
        (0..self.know.len()).filter(move |&i| self.know[i] == know)
    }

    pub fn know(&self, i: usize) -> Know {
        self.know[i]
    }

    #[cfg(test)]
    pub fn set(&mut self, i: usize, k: Know) {
        self.know[i] = k;
    }

    fn around(&self, i: usize) -> impl Iterator<Item = usize> {
        neighbours(self.width, self.height, i)
    }

    /// The constraint an open number makes, if it still has covered neighbours.
    fn constraint(&self, i: usize) -> Option<Constraint> {
        let Know::Open(n) = self.know[i] else {
            return None;
        };
        let mut c = Constraint {
            cells: [0; 8],
            len: 0,
            mines: usize::from(n),
        };
        for j in self.around(i) {
            match self.know[j] {
                Know::Unknown => {
                    c.cells[c.len] = j;
                    c.len += 1;
                }
                // More known mines than the number says can't happen on a real board.
                Know::Mine => c.mines = c.mines.saturating_sub(1),
                Know::Open(_) | Know::Safe => {}
            }
        }
        (c.len > 0).then_some(c)
    }

    /// What number `i` says on its own.
    fn single(&self, i: usize) -> Option<Step> {
        let c = self.constraint(i)?;
        let (safe, mines) = if c.mines == 0 {
            (c.cells().to_vec(), Vec::new())
        } else if c.mines == c.len {
            (Vec::new(), c.cells().to_vec())
        } else {
            return None;
        };
        Some(Step {
            rule: Rule::Single,
            safe,
            mines,
        })
    }

    /// What number `i` and each number near it say together: the first thing found.
    fn paired(&self, i: usize) -> Option<Step> {
        let a = self.constraint(i)?;
        // Two numbers can share a neighbour only if they're within two cells of each other.
        for j in within(self.width, self.height, i, 2) {
            let Some(b) = self.constraint(j) else {
                continue;
            };
            for (x, y) in [(&a, &b), (&b, &a)] {
                let Some(mined) = pair(x, y) else { continue };
                let only: Vec<usize> = x
                    .cells()
                    .iter()
                    .copied()
                    .filter(|c| !y.cells().contains(c))
                    .collect();
                let (safe, mines) = if mined {
                    (Vec::new(), only)
                } else {
                    (only, Vec::new())
                };
                return Some(Step {
                    rule: Rule::Pair,
                    safe,
                    mines,
                });
            }
        }
        None
    }

    /// The next deduction, looking over the whole board: the first number that says something
    /// on its own, or failing that the first pair that does. `None` when the two rules have
    /// nothing more to give.
    ///
    /// This is the plain way to run the rules. [`solve`] reaches the same end faster by only
    /// looking again where something changed.
    #[cfg(test)]
    pub fn step(&self) -> Option<Step> {
        let cells = 0..self.know.len();
        cells
            .clone()
            .find_map(|i| self.single(i))
            .or_else(|| cells.clone().find_map(|i| self.paired(i)))
    }
}

/// How a solve went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Solution {
    pub view: View,
    /// Whether every safe cell was opened.
    pub solved: bool,
    /// Deductions made with each rule.
    pub singles: u32,
    pub pairs: u32,
}

/// Follows what changed, so each number is looked at again only when something round it has.
struct Run<'a> {
    /// What's under the covered cells, when the solver may open them as it goes. Without
    /// it, a cell found safe is only marked so.
    field: Option<&'a Field>,
    view: View,
    /// Numbers to look at again, alone and in pairs.
    alone: VecDeque<usize>,
    paired: VecDeque<usize>,
    queued_alone: Vec<bool>,
    queued_paired: Vec<bool>,
    singles: u32,
    pairs: u32,
}

impl<'a> Run<'a> {
    fn new(view: View, field: Option<&'a Field>) -> Self {
        let n = view.know.len();
        Self {
            field,
            view,
            alone: VecDeque::new(),
            paired: VecDeque::new(),
            queued_alone: vec![false; n],
            queued_paired: vec![false; n],
            singles: 0,
            pairs: 0,
        }
    }

    /// Queues an open number to be looked at again.
    fn touch(&mut self, i: usize) {
        if !matches!(self.view.know[i], Know::Open(_)) {
            return;
        }
        if !std::mem::replace(&mut self.queued_alone[i], true) {
            self.alone.push_back(i);
        }
        if !std::mem::replace(&mut self.queued_paired[i], true) {
            self.paired.push_back(i);
        }
    }

    /// Records that `i` is open or a mine, and queues the numbers that changes.
    fn learn(&mut self, i: usize, mine: bool) {
        if self.view.know[i] != Know::Unknown {
            return;
        }
        self.view.know[i] = match (mine, self.field) {
            (true, _) => Know::Mine,
            (false, Some(f)) => Know::Open(f.count(i)),
            (false, None) => Know::Safe,
        };
        if let Some(f) = self.field {
            // A solver that opens a mine has a broken rule: a rule only says what must be so.
            assert_eq!(mine, f.is_mine(i), "the solver got cell {i} wrong");
        }
        self.touch(i);
        for j in neighbours(self.view.width, self.view.height, i) {
            self.touch(j);
        }
    }

    fn apply(&mut self, step: Step) {
        match step.rule {
            Rule::Single => self.singles += 1,
            Rule::Pair => self.pairs += 1,
        }
        for i in step.safe {
            self.learn(i, false);
        }
        for i in step.mines {
            self.learn(i, true);
        }
    }

    fn run(&mut self) {
        loop {
            if let Some(i) = self.alone.pop_front() {
                self.queued_alone[i] = false;
                if let Some(step) = self.view.single(i) {
                    self.apply(step);
                }
            } else if let Some(i) = self.paired.pop_front() {
                self.queued_paired[i] = false;
                if let Some(step) = self.view.paired(i) {
                    self.apply(step);
                    // There may be more to find round this number.
                    self.touch(i);
                }
            } else {
                return;
            }
        }
    }
}

/// Plays `field` from a first sweep at `start`, which must not be a mine, as far as the two
/// rules go.
pub fn solve(field: &Field, start: usize) -> Solution {
    let n = field.len();
    let mut run = Run::new(View::new(field.width(), field.height()), Some(field));
    run.learn(start, false);
    run.run();
    let solved = (0..n).all(|i| field.is_mine(i) || run.view.know[i] != Know::Unknown);
    Solution {
        view: run.view,
        solved,
        singles: run.singles,
        pairs: run.pairs,
    }
}

/// The same, by the plain whole-board [`View::step`]: slower, and simple enough to check by
/// eye. The tests hold [`solve`] to it.
#[cfg(test)]
pub fn solve_plainly(field: &Field, start: usize) -> Solution {
    let mut view = View::new(field.width(), field.height());
    view.set(start, Know::Open(field.count(start)));
    let (mut singles, mut pairs) = (0, 0);
    while let Some(step) = view.step() {
        match step.rule {
            Rule::Single => singles += 1,
            Rule::Pair => pairs += 1,
        }
        for i in step.safe {
            assert!(!field.is_mine(i), "the solver opened the mine at {i}");
            view.set(i, Know::Open(field.count(i)));
        }
        for i in step.mines {
            assert!(field.is_mine(i), "the solver flagged safe cell {i}");
            view.set(i, Know::Mine);
        }
    }
    let solved = (0..field.len()).all(|i| field.is_mine(i) || view.know[i] != Know::Unknown);
    Solution {
        view,
        solved,
        singles,
        pairs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rng::Rng;

    /// A view of a drawing, one string per row: a digit for an open number, `#` for a
    /// covered cell, `*` for a known mine.
    fn view(rows: &[&str]) -> View {
        let mut v = View::new(rows[0].len(), rows.len());
        for (i, b) in rows.iter().flat_map(|r| r.bytes()).enumerate() {
            v.set(
                i,
                match b {
                    b'0'..=b'8' => Know::Open(b - b'0'),
                    b'*' => Know::Mine,
                    _ => Know::Unknown,
                },
            );
        }
        v
    }

    fn sorted(mut v: Vec<usize>) -> Vec<usize> {
        v.sort();
        v
    }

    /// Everything the rules conclude from a drawn view: the cells found safe, the mines
    /// found, and the rule each plain step used along the way.
    fn conclusions(v: View) -> (Vec<usize>, Vec<usize>, Vec<Rule>) {
        let done = v.clone().deduce();
        let found = |k: Know| -> Vec<usize> { done.cells(k).filter(|&i| v.know(i) != k).collect() };
        // The plain stepper, to see which rules it took, and to check it agrees.
        let (mut plain, mut rules) = (v.clone(), Vec::new());
        while let Some(step) = plain.step() {
            rules.push(step.rule);
            for i in step.safe {
                plain.set(i, Know::Safe);
            }
            for i in step.mines {
                plain.set(i, Know::Mine);
            }
        }
        assert_eq!(plain, done);
        (found(Know::Safe), found(Know::Mine), rules)
    }

    #[test]
    fn a_number_with_all_its_mines_clears_its_other_neighbours() {
        let (safe, mines, rules) = conclusions(view(&["*1#", "###"]));
        assert_eq!(
            (safe, mines, rules),
            (vec![2, 3, 4, 5], vec![], vec![Rule::Single])
        );
    }

    #[test]
    fn a_number_with_just_enough_neighbours_mines_them_all() {
        let (safe, mines, rules) = conclusions(view(&["000", "232", "###"]));
        assert_eq!((safe, mines), (vec![], vec![6, 7, 8]));
        assert!(rules.iter().all(|&r| r == Rule::Single));
    }

    #[test]
    fn one_one_at_a_wall_clears_what_only_the_second_one_touches() {
        // The first 1 touches two cells, so its mine is one of them. The second 1 touches
        // those two and two more: its mine is already accounted for, so the two more are safe.
        let (safe, mines, rules) = conclusions(view(&["11##", "####"]));
        assert_eq!((safe, mines, rules), (vec![2, 6], vec![], vec![Rule::Pair]));
    }

    #[test]
    fn one_two_one_puts_mines_under_the_ones() {
        // Each 1 lets the 2 have only one mine among the cells they share, so the 2's other
        // cell must be a mine. With one end mined, its 1 is satisfied and the middle is safe.
        let (safe, mines, rules) = conclusions(view(&["121", "###"]));
        assert_eq!((safe, mines), (vec![4], vec![3, 5]));
        assert_eq!(rules[0], Rule::Pair);
        // Played out on a real board, both ends are found.
        let f = Field::parse(&["...", "...", "*.*"]);
        let s = solve(&f, 1);
        assert!(s.solved && s.pairs > 0);
        assert_eq!(
            [6, 7, 8].map(|i| s.view.know(i)),
            [Know::Mine, Know::Open(2), Know::Mine]
        );
    }

    #[test]
    fn one_two_two_one_puts_mines_under_the_twos() {
        let (safe, mines, rules) = conclusions(view(&["1221", "####"]));
        assert_eq!((safe, mines), (vec![4, 7], vec![5, 6]));
        assert_eq!(rules[0], Rule::Pair);
        let f = Field::parse(&["....", "....", ".**."]);
        let s = solve(&f, 0);
        assert!(s.solved && s.pairs > 0);
    }

    #[test]
    fn two_numbers_that_overlap_without_one_holding_the_other_still_speak() {
        // The 1 and the 4 each touch five covered cells and share two; neither set is inside
        // the other. The 4 can find only three mines outside the shared cells, so one is
        // shared: that's the 1's mine, and the 1's other three cells are safe. And the 1
        // allows only one mine in the shared cells, so the 4's other three are all mines.
        let v = view(&["#1#4#", "#####"]);
        let from_one = v.paired(1).unwrap();
        assert_eq!(
            (sorted(from_one.safe), from_one.mines),
            (vec![0, 5, 6], vec![])
        );
        let from_four = v.paired(3).unwrap();
        assert_eq!(
            (from_four.safe, sorted(from_four.mines)),
            (vec![], vec![4, 8, 9])
        );
    }

    #[test]
    fn a_true_guess_stops_the_solver() {
        // Two cells, one mine, and both numbers touch both cells.
        assert_eq!(view(&["11", "##"]).step(), None);
        let f = Field::parse(&["..", "..", "*."]);
        let s = solve(&f, 0);
        assert!(!s.solved);
        assert_eq!(
            (s.view.know(4), s.view.know(5)),
            (Know::Unknown, Know::Unknown)
        );
        // A corner shut in by mines can't be reached: the solver doesn't count the mines left.
        let f = Field::parse(&["....", "....", "**..", ".*.."]);
        let s = solve(&f, 3);
        assert!(!s.solved);
        assert_eq!(s.view.know(12), Know::Unknown);
        assert_eq!([8, 9, 13].map(|i| s.view.know(i)), [Know::Mine; 3]);
    }

    #[test]
    fn an_easy_board_is_cleared_from_one_sweep() {
        let f = Field::parse(&["*....", ".....", "....*", "....."]);
        let s = solve(&f, 11);
        assert!(s.solved);
        assert_eq!(s.view.know(0), Know::Mine);
        assert_eq!(s.view.know(1), Know::Open(1));
        assert_eq!(s.pairs, 0);
    }

    /// Every way of mining the covered cells of `v` that agrees with all its open numbers,
    /// each as a bitmask over `cells`, the covered cells that touch a number.
    fn consistent(v: &View) -> (Vec<usize>, Vec<u32>) {
        let cells: Vec<usize> = (0..v.know.len())
            .filter(|&i| v.know[i] == Know::Unknown)
            .filter(|&i| v.around(i).any(|j| matches!(v.know[j], Know::Open(_))))
            .collect();
        assert!(cells.len() <= 20, "too many cells to try every way");
        let numbers: Vec<(usize, Constraint)> = (0..v.know.len())
            .filter_map(|i| Some((i, v.constraint(i)?)))
            .collect();
        let ways = (0..1u32 << cells.len())
            .filter(|mask| {
                numbers.iter().all(|(_, c)| {
                    let mines = c
                        .cells()
                        .iter()
                        .filter(|&&j| {
                            let at = cells.iter().position(|&k| k == j).unwrap();
                            mask >> at & 1 == 1
                        })
                        .count();
                    mines == c.mines
                })
            })
            .collect();
        (cells, ways)
    }

    /// A random small field and a start that's safe with nothing round it.
    fn small_field(rng: &mut Rng) -> (Field, usize) {
        let (w, h) = [(4, 4), (5, 4), (4, 5), (6, 3), (5, 5)][rng.below(5)];
        let start = rng.below(w * h);
        let free: Vec<usize> = (0..w * h)
            .filter(|&i| i != start && !neighbours(w, h, start).any(|j| j == i))
            .collect();
        let count = 1 + rng.below(free.len().min(7));
        let mut cells = free;
        rng.shuffle_front(&mut cells, count);
        (Field::new(w, h, &cells[..count]), start)
    }

    #[test]
    fn every_deduction_holds_however_the_mines_could_lie() {
        // On small boards, try every arrangement of mines that fits what's open. Whatever the
        // solver concludes must be true in all of them, not just in the field it's playing.
        let mut rng = Rng::new(0x50_1E);
        let (mut steps, mut pair_steps) = (0, 0);
        for _ in 0..400 {
            let (field, start) = small_field(&mut rng);
            let mut v = View::new(field.width(), field.height());
            v.set(start, Know::Open(field.count(start)));
            while let Some(step) = v.step() {
                let (cells, ways) = consistent(&v);
                assert!(!ways.is_empty());
                let at = |i: usize| cells.iter().position(|&k| k == i).unwrap();
                for &i in &step.safe {
                    assert!(ways.iter().all(|m| m >> at(i) & 1 == 0), "{i} safe? {v:?}");
                }
                for &i in &step.mines {
                    assert!(ways.iter().all(|m| m >> at(i) & 1 == 1), "{i} mine? {v:?}");
                }
                steps += 1;
                pair_steps += u32::from(step.rule == Rule::Pair);
                for i in step.safe {
                    v.set(i, Know::Open(field.count(i)));
                }
                for i in step.mines {
                    v.set(i, Know::Mine);
                }
            }
        }
        assert!(
            steps > 2000 && pair_steps > 50,
            "{steps} steps, {pair_steps} by pairs"
        );
    }

    #[test]
    fn the_pair_rule_finds_all_that_two_numbers_can_say() {
        // Two numbers, each with up to five covered cells of which some are shared, and every
        // count that could be: the rule must say exactly what holds in every arrangement.
        for only_a in 0..=4usize {
            for only_b in 0..=4usize {
                for shared in 1..=4usize {
                    let n = only_a + shared + only_b;
                    let a_cells: Vec<usize> = (0..only_a + shared).collect();
                    let b_cells: Vec<usize> = (only_a..n).collect();
                    let make = |cells: &[usize], mines| {
                        let mut c = Constraint {
                            cells: [0; 8],
                            len: cells.len(),
                            mines,
                        };
                        c.cells[..cells.len()].copy_from_slice(cells);
                        c
                    };
                    for am in 0..=a_cells.len() {
                        for bm in 0..=b_cells.len() {
                            let count = |m: u32, cells: &[usize]| {
                                cells.iter().filter(|&&c| m >> c & 1 == 1).count()
                            };
                            let ways: Vec<u32> = (0..1u32 << n)
                                .filter(|&m| count(m, &a_cells) == am && count(m, &b_cells) == bm)
                                .collect();
                            if ways.is_empty() {
                                continue;
                            }
                            let truth = if only_a == 0 {
                                None
                            } else if ways.iter().all(|&m| count(m, &a_cells[..only_a]) == 0) {
                                Some(false)
                            } else if ways.iter().all(|&m| count(m, &a_cells[..only_a]) == only_a) {
                                Some(true)
                            } else {
                                None
                            };
                            let (a, b) = (make(&a_cells, am), make(&b_cells, bm));
                            assert_eq!(
                                pair(&a, &b),
                                truth,
                                "{only_a}+{shared}+{only_b} cells, {am} and {bm} mines"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_fast_solver_reaches_the_same_end_as_the_plain_one() {
        let mut rng = Rng::new(0xFA57);
        let mut solved = 0;
        for round in 0..300 {
            let (w, h, mines) = [(9, 9, 10), (9, 9, 14), (16, 16, 40), (12, 7, 16)][round % 4];
            let start = rng.below(w * h);
            let mut cells: Vec<usize> = (0..w * h)
                .filter(|&i| i != start && !neighbours(w, h, start).any(|j| j == i))
                .collect();
            rng.shuffle_front(&mut cells, mines);
            let field = Field::new(w, h, &cells[..mines]);
            let (fast, plain) = (solve(&field, start), solve_plainly(&field, start));
            assert_eq!(fast.view, plain.view, "round {round}");
            assert_eq!(fast.solved, plain.solved);
            solved += u32::from(fast.solved);
        }
        // Some random boards need no guess and most do; both kinds were compared.
        assert!((20..280).contains(&solved), "{solved} of 300 solved");
    }

    #[test]
    fn solving_is_the_same_on_a_board_turned_on_its_side() {
        let mut rng = Rng::new(7);
        for _ in 0..100 {
            let (field, start) = small_field(&mut rng);
            let t = field.transposed();
            let t_start = crate::core::field::transpose(field.width(), start, field.height());
            assert_eq!(solve(&field, start).solved, solve(&t, t_start).solved);
        }
    }
}
