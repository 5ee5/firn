//! "Show me": one cell that can be known to be safe, and the numbers that prove it.
//!
//! The solver says which cells are safe but not why in a way worth showing: it may have come
//! there by a long road. So the proof is looked for afresh, as the fewest numbers that settle
//! the cell between them: one, then two, then as few more as will do. Whether some numbers
//! settle it is asked of `groups.rs`, which misses nothing, so the lit numbers always do prove
//! the cell, and none of them could be left out.
//!
//! Like the solver it goes by open numbers alone. The player's sprigs may be wrong.

use super::game::Game;
use super::groups;
use super::solver::{Constraint, Know, View};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// A covered cell with no mine under it.
    pub cell: usize,
    /// The open cells whose numbers, together, prove it.
    pub numbers: Vec<usize>,
    /// If the numbers aren't enough without counting the mines left on the board: how many
    /// there are, once every mine the numbers give away is found.
    pub left: Option<usize>,
}

/// The numbers of a board: each with the open cell it's on.
type Numbers = Vec<(usize, Constraint)>;

/// How many of the cells known to be safe are tried for the shortest proof, when it takes more
/// than two numbers.
const TRIES: usize = 8;

/// The easiest safe cell to prove, or `None` if there's none to be known. There always is one
/// on a board under way: it's what no-guess boards are.
pub fn hint(game: &Game) -> Option<Hint> {
    let view = View::of(game);
    let numbers = view.numbers();
    let safe = |v: &View| v.cells(Know::Safe).collect::<Vec<_>>();
    let basic = view.clone().deduce();
    let mut cells = safe(&basic);
    if !cells.is_empty() {
        if let Some(h) = by_two(&numbers, &cells) {
            return Some(h);
        }
    }
    let known = basic.clone().deduce_by_numbers();
    if cells.is_empty() {
        cells = safe(&known);
    }
    if !cells.is_empty() {
        // The numbers as they stand prove it, or, if that's too much to work through at once,
        // the numbers less the mines the basic rules find.
        return by_more(&numbers, &cells).or_else(|| by_more(&basic.numbers(), &cells));
    }
    by_counting(&known, game.spec.mines)
}

fn made(numbers: &Numbers, cell: usize, set: &[usize], left: Option<usize>) -> Hint {
    Hint {
        cell,
        numbers: set.iter().map(|&n| numbers[n].0).collect(),
        left,
    }
}

/// The places in `numbers` of those that touch `cell`.
fn touching(numbers: &Numbers, cell: usize) -> Vec<usize> {
    (0..numbers.len())
        .filter(|&n| numbers[n].1.cells().contains(&cell))
        .collect()
}

fn chosen(numbers: &Numbers, set: &[usize]) -> Vec<Constraint> {
    set.iter().map(|&n| numbers[n].1).collect()
}

/// Whether the numbers at `set` between them leave no way for `cell` to be a mine.
fn settles(numbers: &Numbers, set: &[usize], cell: usize) -> bool {
    groups::by_group(&chosen(numbers, set))
        .iter()
        .any(|g| g.safe.contains(&cell))
}

fn meet(a: &Constraint, b: &Constraint) -> bool {
    a.cells().iter().any(|i| b.cells().contains(i))
}

/// One number, or two that share a cell, that settle one of `cells`.
fn by_two(numbers: &Numbers, cells: &[usize]) -> Option<Hint> {
    for &cell in cells {
        for a in touching(numbers, cell) {
            if settles(numbers, &[a], cell) {
                return Some(made(numbers, cell, &[a], None));
            }
        }
    }
    for &cell in cells {
        for a in touching(numbers, cell) {
            let other = (0..numbers.len())
                .filter(|&b| b != a && meet(&numbers[a].1, &numbers[b].1))
                .find(|&b| settles(numbers, &[a, b], cell));
            if let Some(b) = other {
                return Some(made(numbers, cell, &[a, b], None));
            }
        }
    }
    None
}

/// More than two numbers: spreads out from the cell until there's enough to settle it, then
/// drops what isn't needed. The shortest over a few of the cells.
fn by_more(numbers: &Numbers, cells: &[usize]) -> Option<Hint> {
    let proof = |&cell: &usize| {
        let near = outwards(numbers, touching(numbers, cell));
        // More numbers never settle less, so enough of them can be found by halving. It's
        // rarely far off, so it's looked for close by first.
        let (mut few, mut enough) = (0, 6.min(near.len()));
        while !settles(numbers, &near[..enough], cell) {
            if enough == near.len() {
                return None;
            }
            (few, enough) = (enough, (enough * 2).min(near.len()));
        }
        while enough - few > 1 {
            let half = (few + enough) / 2;
            if settles(numbers, &near[..half], cell) {
                enough = half;
            } else {
                few = half;
            }
        }
        let set = pare(&near[..enough], |set| settles(numbers, set, cell));
        Some((cell, set))
    };
    let (cell, set) = cells
        .iter()
        .take(TRIES)
        .filter_map(proof)
        .min_by_key(|(_, set)| set.len())?;
    Some(made(numbers, cell, &set, None))
}

/// The mines left to find, with those the numbers give away taken as found, and as few of the
/// numbers as it takes to show there's none for a cell.
fn by_counting(known: &View, mines: usize) -> Option<Hint> {
    let numbers = known.numbers();
    let left = mines.checked_sub(known.cells(Know::Mine).count())?;
    let covered: Vec<usize> = known.cells(Know::Unknown).collect();
    let counted = |set: &[usize]| {
        let c = chosen(&numbers, set);
        let deep: Vec<usize> = covered
            .iter()
            .copied()
            .filter(|i| !c.iter().any(|c| c.cells().contains(i)))
            .collect();
        groups::by_total(&c, &deep, left).safe
    };
    let every: Vec<usize> = (0..numbers.len()).collect();
    let cell = *counted(&every).first()?;
    let set = pare(&every, |set| counted(set).contains(&cell));
    Some(made(&numbers, cell, &set, Some(left)))
}

/// The numbers joined to `from` by shared cells, nearest first, `from` itself at the front.
fn outwards(numbers: &Numbers, from: Vec<usize>) -> Vec<usize> {
    let mut out = from;
    let mut at = 0;
    while at < out.len() {
        let here = numbers[out[at]].1;
        for (n, (_, c)) in numbers.iter().enumerate() {
            if meet(c, &here) && !out.contains(&n) {
                out.push(n);
            }
        }
        at += 1;
    }
    out
}

/// `set` without whatever `enough` can do without: none of what's left could be spared. It
/// tries big pieces first and then smaller ones, down to one by one.
fn pare(set: &[usize], enough: impl Fn(&[usize]) -> bool) -> Vec<usize> {
    let mut kept = set.to_vec();
    let mut piece = (kept.len() / 2).max(1);
    loop {
        // The furthest first, so what's left is close to the cell.
        let mut end = kept.len();
        while end > 0 {
            let start = end.saturating_sub(piece);
            let without: Vec<usize> = [&kept[..start], &kept[end..]].concat();
            if enough(&without) {
                kept = without;
            }
            end = start;
        }
        if piece == 1 {
            return kept;
        }
        piece /= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::field::Field;
    use crate::core::{Difficulty, Spec};

    #[test]
    fn a_satisfied_number_is_proof_enough() {
        let mut g = Game::on(Field::parse(&["*...", "....", "...."]));
        g.sweep(1);
        g.sweep(4);
        g.sweep(5);
        // Three 1s round the corner. What's right of them needs two of them.
        let h = hint(&g).unwrap();
        assert!(h.left.is_none() && h.numbers.len() == 2, "{h:?}");
        assert!([2, 6, 8, 9, 10].contains(&h.cell), "{h:?}");
    }

    #[test]
    fn nothing_is_shown_before_anything_is_known() {
        let g = Game::new(Difficulty::Beginner, Spec::new(9, 9, 10), 1);
        assert_eq!(hint(&g), None);
        // A coin toss.
        let mut g = Game::on(Field::parse(&["..", "..", "*."]));
        g.sweep(0);
        g.sweep(2);
        assert_eq!(hint(&g), None);
    }

    #[test]
    fn a_wrong_sprig_doesnt_fool_it() {
        let mut g = Game::on(Field::parse(&["*...", "....", "*..."]));
        g.sweep(3);
        // Only 4 is left to sweep, and it's been marked.
        g.mark(4, false);
        assert_eq!(hint(&g).map(|h| h.cell), Some(4));
    }

    /// Whether the numbers on these cells, and the mines left if the hint counts them, prove
    /// `cell`.
    fn proves(g: &Game, h: &Hint, on: &[usize]) -> bool {
        let view = View::of(g);
        let view = match h.left {
            Some(_) => view.deduce_by_numbers(),
            None => view,
        };
        let all = view.numbers();
        let set: Vec<Constraint> = all
            .iter()
            .filter(|n| on.contains(&n.0))
            .map(|n| n.1)
            .collect();
        let safe = match h.left {
            Some(left) => {
                let deep: Vec<usize> = view
                    .cells(Know::Unknown)
                    .filter(|i| !set.iter().any(|c| c.cells().contains(i)))
                    .collect();
                groups::by_total(&set, &deep, left).safe
            }
            None => groups::by_group(&set)
                .into_iter()
                .flat_map(|c| c.safe)
                .collect(),
        };
        safe.contains(&h.cell)
    }

    /// `cargo test --release hint_report -- --ignored --nocapture` prints how long hints take
    /// to find and how many numbers they show.
    #[test]
    #[ignore]
    fn hint_report() {
        for (difficulty, seeds) in [
            (Difficulty::Expert, 40),
            (Difficulty::HardIntermediate, 100),
            (Difficulty::HardExpert, 60),
        ] {
            let (mut sizes, mut worst, mut all) = ([0u32; 40], 0.0f64, 0.0);
            let mut slow = (0, false);
            for seed in 0..seeds {
                let spec = difficulty.spec(Spec::new(9, 9, 10), false);
                let mut g = Game::new(difficulty, spec, 1000 + seed);
                g.sweep(spec.cells() / 2);
                while !g.is_over() {
                    let t = std::time::Instant::now();
                    let h = hint(&g).unwrap();
                    let ms = t.elapsed().as_secs_f64() * 1000.0;
                    all += ms;
                    if ms > worst {
                        (worst, slow) = (ms, (h.numbers.len(), h.left.is_some()));
                    }
                    sizes[h.numbers.len().min(39)] += 1;
                    g.sweep(h.cell);
                }
            }
            let n: u32 = sizes.iter().sum();
            println!(
                "{difficulty:?}: mean {:.2} ms, worst {worst:.1} ms {slow:?}",
                all / n as f64
            );
            println!("    {sizes:?}");
        }
    }

    #[test]
    fn hints_alone_win_whole_games_and_every_one_is_proved_with_nothing_to_spare() {
        let any = Spec::new(12, 10, 28);
        let (mut wide, mut counted) = (0, 0);
        for (difficulty, seeds) in [
            (Difficulty::Beginner, 20),
            (Difficulty::Intermediate, 6),
            (Difficulty::Expert, 3),
            (Difficulty::Custom, 10),
            (Difficulty::Daily, 4),
            (Difficulty::HardIntermediate, 25),
            (Difficulty::HardExpert, 12),
        ] {
            for seed in 0..seeds {
                let spec = difficulty.spec(any, false);
                let mut g = Game::new(difficulty, spec, seed);
                g.sweep(g.start().unwrap_or(spec.cells() / 2));
                while !g.is_over() {
                    let h = hint(&g).unwrap_or_else(|| panic!("{difficulty:?} {seed}: no hint"));
                    assert!(g.number(h.cell).is_none());
                    assert!(!g.field().is_mine(h.cell), "{difficulty:?} {seed}: {h:?}");
                    assert!(h.numbers.iter().all(|&i| g.number(i).is_some()));
                    if h.numbers.len() > 2 || h.left.is_some() {
                        assert!(proves(&g, &h, &h.numbers), "{h:?}");
                        for skip in &h.numbers {
                            let rest: Vec<usize> =
                                h.numbers.iter().copied().filter(|n| n != skip).collect();
                            assert!(!proves(&g, &h, &rest), "{h:?}");
                        }
                    }
                    wide += u32::from(h.numbers.len() > 2 && !h.left.is_some());
                    counted += u32::from(h.left.is_some());
                    g.sweep(h.cell);
                }
                assert!(g.is_won());
            }
        }
        assert!(
            wide > 30 && counted > 3,
            "{wide} by groups, {counted} counted"
        );
    }
}
