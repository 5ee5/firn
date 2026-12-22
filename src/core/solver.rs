//! Two solvers that play the way a careful person does, with no guessing. A board is only
//! offered if one of them clears it (see `generate.rs` and docs/GENERATION.md).
//!
//! It knows what a player knows: the numbers on open cells. Each open number is a
//! *constraint*: of the covered cells round it, exactly so many are mines.
//!
//! The basic solver has two rules:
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
//!
//! The hard solver turns to two more when those are stuck (see `groups.rs`):
//!
//! 3. **A whole group.** All the numbers joined by the cells they share, taken together.
//! 4. **The mines left.** All the groups and the untouched cells against the count of mines
//!    left on the board.

use std::collections::VecDeque;

use super::field::{neighbours, within, Field};
use super::game::Game;
use super::groups;

/// How deep the reasoning goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// One number, or two together.
    Basic,
    /// Those, whole groups of numbers, and the mines left.
    Hard,
}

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
    /// From a whole group of numbers: three or more, since any two have had their say.
    Group,
    /// From every number and the mines left on the board.
    Total,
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
pub struct Constraint {
    cells: [usize; 8],
    len: usize,
    pub mines: usize,
}

impl Constraint {
    pub fn cells(&self) -> &[usize] {
        &self.cells[..self.len]
    }

    /// `cells`, at most eight, holding `mines`.
    #[cfg(test)]
    pub fn new(cells: &[usize], mines: usize) -> Self {
        let mut c = Self {
            cells: [0; 8],
            len: cells.len(),
            mines,
        };
        c.cells[..cells.len()].copy_from_slice(cells);
        c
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
        self.follow(Level::Basic, None)
    }

    /// The same with the rules of `level`, on a board with `mines` mines in all.
    pub fn deduce_at(self, level: Level, mines: usize) -> View {
        self.follow(level, Some(mines))
    }

    /// Everything the numbers say, taken all together, without counting the mines left.
    pub fn deduce_by_numbers(self) -> View {
        self.follow(Level::Hard, None)
    }

    fn follow(self, level: Level, mines: Option<usize>) -> View {
        let n = self.know.len();
        let mut run = Run::new(self, None, level, mines);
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

    /// Every open number that still has covered neighbours, with the cell it's on.
    pub fn numbers(&self) -> Vec<(usize, Constraint)> {
        (0..self.know.len())
            .filter_map(|i| Some((i, self.constraint(i)?)))
            .collect()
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

    /// What takes the hard solver, once the two rules have nothing more to give: each group of
    /// numbers that says something, or failing that, what the mines left say. Everything here
    /// is certain, and nothing certain is missing: when this is empty, only luck gets further.
    fn grouped(&self, mines: Option<usize>) -> Vec<Step> {
        let numbers: Vec<Constraint> = (0..self.know.len())
            .filter_map(|i| self.constraint(i))
            .collect();
        let step = |rule, c: groups::Certain| Step {
            rule,
            safe: c.safe,
            mines: c.mines,
        };
        let steps: Vec<Step> = groups::by_group(&numbers)
            .into_iter()
            .map(|c| step(Rule::Group, c))
            .collect();
        let (Some(mines), true) = (mines, steps.is_empty()) else {
            return steps;
        };
        let found = self.cells(Know::Mine).count();
        let touched = |i: usize| {
            self.around(i)
                .any(|j| matches!(self.know[j], Know::Open(_)))
        };
        let deep: Vec<usize> = self.cells(Know::Unknown).filter(|&i| !touched(i)).collect();
        let c = groups::by_total(&numbers, &deep, mines.saturating_sub(found));
        if c.is_empty() {
            Vec::new()
        } else {
            vec![step(Rule::Total, c)]
        }
    }

    /// The next deduction, looking over the whole board: the first number that says something
    /// on its own, or failing that the first pair that does. `None` when the two rules have
    /// nothing more to give.
    ///
    /// This is the plain way to run the rules. [`solve_at`] reaches the same end faster by only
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
    pub groups: u32,
    pub totals: u32,
}

impl Solution {
    /// Whether the two basic rules got stuck somewhere on the way.
    #[cfg(test)]
    pub fn was_hard(&self) -> bool {
        self.groups + self.totals > 0
    }
}

/// Follows what changed, so each number is looked at again only when something round it has.
struct Run<'a> {
    /// What's under the covered cells, when the solver may open them as it goes. Without
    /// it, a cell found safe is only marked so.
    field: Option<&'a Field>,
    view: View,
    level: Level,
    /// The mines on the whole board, if they may be counted, which only the hard solver does.
    mines: Option<usize>,
    /// Numbers to look at again, alone and in pairs.
    alone: VecDeque<usize>,
    paired: VecDeque<usize>,
    queued_alone: Vec<bool>,
    queued_paired: Vec<bool>,
    singles: u32,
    pairs: u32,
    groups: u32,
    totals: u32,
}

impl<'a> Run<'a> {
    fn new(view: View, field: Option<&'a Field>, level: Level, mines: Option<usize>) -> Self {
        let n = view.know.len();
        Self {
            field,
            view,
            level,
            mines,
            alone: VecDeque::new(),
            paired: VecDeque::new(),
            queued_alone: vec![false; n],
            queued_paired: vec![false; n],
            singles: 0,
            pairs: 0,
            groups: 0,
            totals: 0,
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
            Rule::Group => self.groups += 1,
            Rule::Total => self.totals += 1,
        }
        for i in step.safe {
            self.learn(i, false);
        }
        for i in step.mines {
            self.learn(i, true);
        }
    }

    /// Whether every safe cell is open, on a board being played: what's still covered is all
    /// mines, and there's nothing left to work out.
    fn cleared(&self) -> bool {
        self.field.is_some_and(|f| {
            (0..f.len()).all(|i| f.is_mine(i) || self.view.know[i] != Know::Unknown)
        })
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
                // Only where the two rules are stuck is there any need to think harder.
                let steps = match self.level {
                    Level::Hard if !self.cleared() => self.view.grouped(self.mines),
                    _ => Vec::new(),
                };
                if steps.is_empty() {
                    return;
                }
                for step in steps {
                    self.apply(step);
                }
            }
        }
    }
}

/// Plays `field` as [`solve_at`] does with the two basic rules.
#[cfg(test)]
pub fn solve(field: &Field, start: usize) -> Solution {
    solve_at(Level::Basic, field, start)
}

/// Plays `field` from a first sweep at `start`, which must not be a mine, as far as the rules
/// of `level` go.
pub fn solve_at(level: Level, field: &Field, start: usize) -> Solution {
    let view = View::new(field.width(), field.height());
    let mut run = Run::new(view, Some(field), level, Some(field.mine_count()));
    run.learn(start, false);
    run.run();
    let solved = run.cleared();
    Solution {
        view: run.view,
        solved,
        singles: run.singles,
        pairs: run.pairs,
        groups: run.groups,
        totals: run.totals,
    }
}

/// The same, by the plain whole-board [`View::step`]: slower, and simple enough to check by
/// eye. The tests hold [`solve_at`] to it.
#[cfg(test)]
pub fn solve_plainly(field: &Field, start: usize) -> Solution {
    let mut view = View::new(field.width(), field.height());
    view.set(start, Know::Open(field.count(start)));
    let (mut singles, mut pairs) = (0, 0);
    while let Some(step) = view.step() {
        match step.rule {
            Rule::Single => singles += 1,
            _ => pairs += 1,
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
        groups: 0,
        totals: 0,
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

    /// Every way of mining all the covered cells of `v`, `left` mines in all, that agrees with
    /// its open numbers: which cells are safe in every one, and which are mines in every one.
    fn truth(v: &View, left: Option<usize>) -> (Vec<usize>, Vec<usize>) {
        let cells: Vec<usize> = v.cells(Know::Unknown).collect();
        assert!(cells.len() <= 22, "too many cells to try every way");
        let at = |i: usize| cells.iter().position(|&k| k == i).unwrap();
        let numbers: Vec<(u32, u32)> = (0..v.know.len())
            .filter_map(|i| v.constraint(i))
            .map(|c| {
                let mask = c.cells().iter().fold(0, |m, &i| m | 1 << at(i));
                (mask, c.mines as u32)
            })
            .collect();
        let (mut any, mut every, mut ways) = (0u32, u32::MAX, 0);
        for mask in 0..1u32 << cells.len() {
            if left.is_none_or(|l| mask.count_ones() as usize == l)
                && numbers.iter().all(|&(m, n)| (mask & m).count_ones() == n)
            {
                any |= mask;
                every &= mask;
                ways += 1;
            }
        }
        assert!(ways > 0, "no arrangement fits {v:?}");
        let pick = |f: &dyn Fn(usize) -> bool| -> Vec<usize> {
            (0..cells.len())
                .filter(|&b| f(b))
                .map(|b| cells[b])
                .collect()
        };
        (pick(&|b| any >> b & 1 == 0), pick(&|b| every >> b & 1 == 1))
    }

    #[test]
    fn the_hard_solver_finds_all_that_is_certain_and_nothing_that_isnt() {
        // On small boards, wherever the two rules are stuck, try every arrangement of mines.
        // What the hard solver concludes must be exactly what they all agree on: first by the
        // numbers alone, and then, only if that's nothing, with the mines left as well.
        let mut rng = Rng::new(0x4A2D);
        let (mut groups, mut totals, mut luck) = (0, 0, 0);
        for _ in 0..6000 {
            let (field, start) = small_field(&mut rng);
            let mines = field.mine_count();
            let mut v = View::new(field.width(), field.height());
            v.set(start, Know::Open(field.count(start)));
            loop {
                while let Some(step) = v.step() {
                    for i in step.safe {
                        v.set(i, Know::Open(field.count(i)));
                    }
                    for i in step.mines {
                        v.set(i, Know::Mine);
                    }
                }
                if v.cells(Know::Unknown).next().is_none() {
                    break;
                }
                let steps = v.grouped(Some(mines));
                let rule = steps.first().map(|s| s.rule);
                assert!(steps.iter().all(|s| Some(s.rule) == rule));
                let found = (
                    sorted(steps.iter().flat_map(|s| s.safe.clone()).collect()),
                    sorted(steps.iter().flat_map(|s| s.mines.clone()).collect()),
                );
                let by_numbers = truth(&v, None);
                let left = mines - v.cells(Know::Mine).count();
                match rule {
                    Some(Rule::Group) => {
                        assert_eq!(found, by_numbers, "{v:?}");
                        groups += 1;
                    }
                    Some(Rule::Total) => {
                        assert_eq!(by_numbers, (vec![], vec![]), "{v:?}");
                        assert_eq!(found, truth(&v, Some(left)), "{v:?}, {left} left");
                        totals += 1;
                    }
                    _ => {
                        assert_eq!(truth(&v, Some(left)), (vec![], vec![]), "{v:?}");
                        luck += 1;
                        break;
                    }
                }
                for i in found.0 {
                    v.set(i, Know::Open(field.count(i)));
                }
                for i in found.1 {
                    v.set(i, Know::Mine);
                }
            }
        }
        // Every kind came up often enough to mean something.
        assert!(
            groups > 100 && totals > 300 && luck > 300,
            "{groups} groups, {totals} totals, {luck} left to luck"
        );
    }

    #[test]
    fn the_hard_solver_clears_what_the_basic_one_does_and_more() {
        let mut rng = Rng::new(0x4A2E);
        let (mut basic, mut hard) = (0, 0);
        for round in 0..300 {
            let (w, h, mines) = [(9, 9, 14), (16, 16, 40), (30, 16, 99)][round % 3];
            let start = rng.below(w * h);
            let mut cells: Vec<usize> = (0..w * h)
                .filter(|&i| i != start && !neighbours(w, h, start).any(|j| j == i))
                .collect();
            rng.shuffle_front(&mut cells, mines);
            let field = Field::new(w, h, &cells[..mines]);
            // (Both check every cell they open or mark against the board as they go.)
            let (b, d) = (solve(&field, start), solve_at(Level::Hard, &field, start));
            assert!(!b.was_hard());
            assert!(d.solved || !b.solved, "round {round}");
            // It thinks harder exactly when the basic rules don't finish.
            assert_eq!(d.solved && !d.was_hard(), b.solved, "round {round}");
            for i in 0..field.len() {
                assert!(b.view.know(i) == Know::Unknown || b.view.know(i) == d.view.know(i));
            }
            basic += u32::from(b.solved);
            hard += u32::from(d.solved);
        }
        assert!(hard > basic + 20, "{basic} and {hard} of 300 solved");
    }

    #[test]
    fn a_corner_shut_in_by_mines_is_opened_by_counting_them() {
        let f = Field::parse(&["....", "....", "**..", ".*.."]);
        assert!(!solve(&f, 3).solved);
        let s = solve_at(Level::Hard, &f, 3);
        assert!(s.solved);
        assert_eq!((s.groups, s.totals), (0, 1));
        // With one more mine than the wall accounts for, the corner is it. But the board is
        // cleared by then, so it's no harder for having it.
        let f = Field::parse(&["....", "....", "**..", "**.."]);
        let s = solve_at(Level::Hard, &f, 3);
        assert!(s.solved && !s.was_hard());
        let seen = View {
            know: s.view.know.clone(),
            ..View::new(4, 4)
        };
        assert_eq!(seen.deduce_at(Level::Hard, 4).know(12), Know::Mine);
    }

    #[test]
    fn two_cells_that_look_the_same_still_stop_the_hard_solver() {
        let f = Field::parse(&["..", "..", "*."]);
        let s = solve_at(Level::Hard, &f, 0);
        assert!(!s.solved && s.view.know(4) == Know::Unknown);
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
