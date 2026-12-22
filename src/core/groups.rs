//! Reasoning over whole groups of numbers at once, for the hard solver (see `solver.rs` and
//! docs/GENERATION.md).
//!
//! Numbers that share covered cells, directly or through others, form a *group*. This works out
//! which counts of mines each part of a group can hold, over every arrangement that satisfies
//! all its numbers together, and so which cells are the same in all of them. Then it does the
//! same for the whole board: the groups' mines and those in the cells no number touches have
//! to add up to the mines left.
//!
//! It isn't guessing: nothing is supposed and followed up. It says a cell is safe, or a mine,
//! only when no arrangement at all says otherwise, and it misses nothing that's certain.
//!
//! Trying every arrangement one by one would take too long, so the cells are gone through in
//! order, keeping only what matters of the choices so far: how many mines each number still
//! needs. A group is mostly a long thin line along the edge of the snow, so few numbers are
//! open to change at any point and there are never many cases to keep.

use super::solver::Constraint;

/// A set of mine counts, bit `k` for `k` mines.
pub type Counts = u128;

/// The most cases kept at once, and the most numbers in play at once. Past either a group is
/// left alone, which is safe: nothing is concluded from it. No board in testing came near.
const MOST_CASES: usize = 50_000;
const MOST_SLOTS: usize = 32;

/// Cells that touch exactly the same numbers: only how many of them are mines matters.
#[derive(Clone, Debug)]
struct Block {
    cells: Vec<usize>,
    /// The numbers they touch, as places in the group's list.
    of: Vec<usize>,
}

/// One group, worked out.
#[derive(Clone, Debug)]
struct Group {
    blocks: Vec<Block>,
    /// For each block, for each number of mines in it from none to all: the counts for the
    /// whole group that go with it.
    with: Vec<Vec<Counts>>,
    /// Every count the whole group can hold.
    all: Counts,
}

/// Cells found to be the same in every arrangement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Certain {
    pub safe: Vec<usize>,
    pub mines: Vec<usize>,
}

impl Certain {
    pub fn is_empty(&self) -> bool {
        self.safe.is_empty() && self.mines.is_empty()
    }

    /// Takes in a block, given for each number of mines from none up whether it can hold that
    /// many.
    fn judge(&mut self, cells: &[usize], possible: impl Iterator<Item = bool>) {
        let can: Vec<usize> = possible
            .enumerate()
            .filter(|&(_, p)| p)
            .map(|(v, _)| v)
            .collect();
        match (can.first(), can.last()) {
            (_, Some(0)) => self.safe.extend(cells),
            (Some(&least), _) if least == cells.len() => self.mines.extend(cells),
            _ => {}
        }
    }
}

/// Every sum of a count from `a` and one from `b`. `None` if one doesn't fit.
fn sums(a: Counts, b: Counts) -> Option<Counts> {
    let (few, many) = if a.count_ones() < b.count_ones() {
        (a, b)
    } else {
        (b, a)
    };
    let (mut left, mut out) = (few, 0);
    while left != 0 {
        let k = left.trailing_zeros();
        if many.leading_zeros() < k {
            return None;
        }
        out |= many << k;
        left &= left - 1;
    }
    Some(out)
}

/// The numbers split into groups: each a list of places in `numbers`.
fn split(numbers: &[Constraint]) -> Vec<Vec<usize>> {
    let mut by_cell: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for (n, c) in numbers.iter().enumerate() {
        for &i in c.cells() {
            by_cell.entry(i).or_default().push(n);
        }
    }
    let mut seen = vec![false; numbers.len()];
    let mut out = Vec::new();
    for first in 0..numbers.len() {
        if std::mem::replace(&mut seen[first], true) {
            continue;
        }
        let mut group = vec![first];
        let mut at = 0;
        while at < group.len() {
            for i in numbers[group[at]].cells() {
                for &n in &by_cell[i] {
                    if !std::mem::replace(&mut seen[n], true) {
                        group.push(n);
                    }
                }
            }
            at += 1;
        }
        out.push(group);
    }
    out
}

/// The cells of a group's numbers gathered into blocks, in an order that finishes with each
/// number soon after starting on it.
fn blocks_of(numbers: &[Constraint]) -> Vec<Block> {
    let mut cells: Vec<usize> = numbers.iter().flat_map(|c| c.cells()).copied().collect();
    cells.sort_unstable();
    cells.dedup();
    let mut waiting: Vec<Block> = Vec::new();
    for i in cells {
        let of: Vec<usize> = (0..numbers.len())
            .filter(|&n| numbers[n].cells().contains(&i))
            .collect();
        match waiting.iter_mut().find(|b| b.of == of) {
            Some(b) => b.cells.push(i),
            None => waiting.push(Block { cells: vec![i], of }),
        }
    }
    let mut left: Vec<usize> = (0..numbers.len())
        .map(|n| waiting.iter().filter(|b| b.of.contains(&n)).count())
        .collect();
    let mut begun = vec![false; numbers.len()];
    let mut out = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        // The begun number with the least left to place, or any number to begin with.
        let next = (0..numbers.len())
            .filter(|&n| left[n] > 0)
            .min_by_key(|&n| (!begun[n], left[n], n))
            .unwrap_or(0);
        // Of its blocks, the one that brings in the fewest new numbers.
        let at = (0..waiting.len())
            .filter(|&b| waiting[b].of.contains(&next))
            .min_by_key(|&b| waiting[b].of.iter().filter(|&&n| !begun[n]).count())
            .unwrap_or(0);
        let block = waiting.remove(at);
        for &n in &block.of {
            left[n] -= 1;
            begun[n] = true;
        }
        out.push(block);
    }
    out
}

/// What a block does to one of its numbers.
#[derive(Clone, Copy)]
struct Touch {
    /// Where the number's outstanding mines are kept while it's in play.
    slot: usize,
    /// Its mines, if this is its first block.
    begins: Option<usize>,
    /// How many of its cells are still to come after this block. None: it must be satisfied.
    after: usize,
}

/// The case after `case` when a block with these touches holds `mines` mines, if it's possible.
/// A case is the mines each number in play still needs, four bits each.
fn step(case: u128, touches: &[Touch], mines: usize) -> Option<u128> {
    let mut next = case;
    for t in touches {
        let needs = t
            .begins
            .unwrap_or(((case >> (4 * t.slot)) & 0xF) as usize)
            .checked_sub(mines)?;
        if needs > t.after {
            return None;
        }
        next = next & !(0xF << (4 * t.slot)) | (needs as u128) << (4 * t.slot);
    }
    Some(next)
}

/// Sorts cases and joins the same ones.
fn merge(mut cases: Vec<(u128, Counts)>) -> Vec<(u128, Counts)> {
    cases.sort_unstable_by_key(|c| c.0);
    cases.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 |= b.1;
        }
        same
    });
    cases
}

fn look_up(cases: &[(u128, Counts)], case: u128) -> Counts {
    cases
        .binary_search_by_key(&case, |c| c.0)
        .map_or(0, |i| cases[i].1)
}

/// Works out one group. `None` if it's too big to, or if no arrangement fits it.
fn work_out(numbers: &[Constraint]) -> Option<Group> {
    let blocks = blocks_of(numbers);
    let touches = touches_of(&blocks, numbers)?;
    // Forwards: every case that can be reached before each block, and with how many mines.
    let mut reached: Vec<Vec<(u128, Counts)>> = vec![vec![(0, 1)]];
    for (b, t) in blocks.iter().zip(&touches) {
        let mut next = Vec::new();
        for &(case, counts) in reached.last()? {
            for v in 0..=b.cells.len() {
                if let Some(to) = step(case, t, v) {
                    if (counts.leading_zeros() as usize) < v {
                        return None;
                    }
                    next.push((to, counts << v));
                }
            }
        }
        let next = merge(next);
        if next.len() > MOST_CASES {
            return None;
        }
        reached.push(next);
    }
    // Backwards: from each of those cases, with how many more mines the group can be finished.
    // Meeting in the middle gives what goes with each count in each block.
    let mut finish: Vec<(u128, Counts)> = vec![(0, 1)];
    let mut with: Vec<Vec<Counts>> = vec![Vec::new(); blocks.len()];
    for (i, (b, t)) in blocks.iter().zip(&touches).enumerate().rev() {
        let mut goes_with = vec![0; b.cells.len() + 1];
        let mut before = Vec::with_capacity(reached[i].len());
        for &(case, counts) in &reached[i] {
            let mut from_here = 0;
            for (v, goes) in goes_with.iter_mut().enumerate() {
                let rest = step(case, t, v).map_or(0, |to| look_up(&finish, to));
                if rest == 0 {
                    continue;
                }
                let rest = sums(rest, 1 << v)?;
                from_here |= rest;
                *goes |= sums(counts, rest)?;
            }
            if from_here != 0 {
                before.push((case, from_here));
            }
        }
        with[i] = goes_with;
        finish = before;
    }
    let all = look_up(&finish, 0);
    (all != 0).then_some(Group { blocks, with, all })
}

fn touches_of(blocks: &[Block], numbers: &[Constraint]) -> Option<Vec<Vec<Touch>>> {
    let mut to_come: Vec<usize> = numbers.iter().map(|c| c.cells().len()).collect();
    let mut slots: Vec<Option<usize>> = vec![None; numbers.len()];
    let mut taken = [false; MOST_SLOTS];
    let mut out = Vec::with_capacity(blocks.len());
    for b in blocks {
        let mut touches = Vec::with_capacity(b.of.len());
        for &n in &b.of {
            to_come[n] -= b.cells.len();
            let begins = slots[n].is_none().then_some(numbers[n].mines);
            let slot = match slots[n] {
                Some(s) => s,
                None => {
                    let free = taken.iter().position(|t| !t)?;
                    taken[free] = true;
                    slots[n] = Some(free);
                    free
                }
            };
            touches.push(Touch {
                slot,
                begins,
                after: to_come[n],
            });
        }
        // A number that's done frees its slot, which it has left at nothing.
        for &n in &b.of {
            if to_come[n] == 0 {
                if let Some(s) = slots[n] {
                    taken[s] = false;
                }
            }
        }
        out.push(touches);
    }
    Some(out)
}

/// What each group of `numbers` says on its own: one entry for each group that says anything.
pub fn by_group(numbers: &[Constraint]) -> Vec<Certain> {
    let mut out = Vec::new();
    for g in worked_out(numbers).into_iter().flatten() {
        let mut c = Certain::default();
        for (b, with) in g.blocks.iter().zip(&g.with) {
            c.judge(&b.cells, with.iter().map(|&w| w != 0));
        }
        if !c.is_empty() {
            out.push(c);
        }
    }
    out
}

fn worked_out(numbers: &[Constraint]) -> Vec<Option<Group>> {
    split(numbers)
        .into_iter()
        .map(|g| work_out(&g.iter().map(|&n| numbers[n]).collect::<Vec<_>>()))
        .collect()
}

/// What all of `numbers` say together with `left`, the mines left on the whole board. `deep`
/// are the covered cells no number touches.
pub fn by_total(numbers: &[Constraint], deep: &[usize], left: usize) -> Certain {
    let mut out = Certain::default();
    // The end of a game is what this is for: with more left than a set of counts can hold,
    // it has nothing to say anyway.
    if left >= Counts::BITS as usize {
        return out;
    }
    let Some(groups) = worked_out(numbers).into_iter().collect::<Option<Vec<_>>>() else {
        return out;
    };
    // Counts past the mines left can't be, so they're dropped as they come up.
    let within = |c: Counts| c & (Counts::MAX >> (Counts::BITS as usize - 1 - left));
    let add = |a: Counts, b: Counts| {
        let mut sum = 0;
        for k in 0..=left {
            if a >> k & 1 == 1 {
                // What's shifted out at the top is past the mines left.
                sum |= b << k;
            }
        }
        within(sum)
    };
    // The groups' mines all together: the deep cells must be able to take the rest.
    let fits = within(Counts::MAX << left.saturating_sub(deep.len()));
    // Sums over the groups before each one, and after it.
    let mut before = vec![1];
    for g in &groups {
        before.push(add(before[before.len() - 1], within(g.all)));
    }
    let mut after = 1;
    for (i, g) in groups.iter().enumerate().rev() {
        let others = add(before[i], after);
        for (b, with) in g.blocks.iter().zip(&g.with) {
            let possible = with.iter().map(|&w| add(within(w), others) & fits != 0);
            out.judge(&b.cells, possible);
        }
        after = add(after, within(g.all));
    }
    if !deep.is_empty() {
        let mines = before[groups.len()] & fits;
        if mines == 1 << left {
            out.safe.extend(deep);
        } else if left >= deep.len() && mines == 1 << (left - deep.len()) {
            out.mines.extend(deep);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_add_every_pair_of_counts() {
        // {0, 2} + {1, 4} = {1, 3, 4, 6}
        assert_eq!(sums(0b101, 0b10010), Some(0b1011010));
        assert_eq!(sums(0, 0b11), Some(0));
        assert_eq!(sums(1 << 127, 0b10), None);
        assert_eq!(sums(1 << 127, 0b1), Some(1 << 127));
    }

    #[test]
    fn numbers_split_into_groups_that_share_no_cells() {
        let n = |cells: &[usize], mines| Constraint::new(cells, mines);
        let numbers = [n(&[1, 2], 1), n(&[5, 6], 1), n(&[2, 3], 1), n(&[3, 4], 1)];
        assert_eq!(split(&numbers), [vec![0, 2, 3], vec![1]]);
    }

    #[test]
    fn a_ring_of_numbers_says_what_no_two_of_them_do() {
        // One mine in a and b, one in b and c: so a and c are both mines or both safe. Three
        // mines among a, c, d and e: d and e can't hold them all, so a and c are mines and b
        // is safe. Any two of these numbers leave everything open.
        let numbers = [
            Constraint::new(&[0, 1], 1),
            Constraint::new(&[1, 2], 1),
            Constraint::new(&[0, 2, 3, 4], 3),
        ];
        let certain = by_group(&numbers);
        assert_eq!(certain.len(), 1);
        let mut mines = certain[0].mines.clone();
        mines.sort_unstable();
        assert_eq!((certain[0].safe.clone(), mines), (vec![1], vec![0, 2]));
    }

    #[test]
    fn the_mines_left_settle_what_the_numbers_dont() {
        let pair = [Constraint::new(&[0, 1], 1)];
        // One mine left and the pair has it: the rest is safe.
        let c = by_total(&pair, &[7, 8], 1);
        assert_eq!((c.safe, c.mines), (vec![7, 8], vec![]));
        // Three left, and only two cells besides the pair: both are mines.
        let c = by_total(&pair, &[7, 8], 3);
        assert_eq!((c.safe, c.mines), (vec![], vec![7, 8]));
        // Two left: one of the two, and no telling which.
        assert!(by_total(&pair, &[7, 8], 2).is_empty());
        // Two chains, each holding one mine or two; two left means one each.
        let chain = |i: usize| {
            [
                Constraint::new(&[i, i + 1], 1),
                Constraint::new(&[i + 1, i + 2], 1),
            ]
        };
        let numbers: Vec<Constraint> = [chain(0), chain(10)].concat();
        let c = by_total(&numbers, &[], 2);
        let (mut safe, mut mines) = (c.safe, c.mines);
        safe.sort_unstable();
        mines.sort_unstable();
        assert_eq!((safe, mines), (vec![0, 2, 10, 12], vec![1, 11]));
        assert!(by_total(&numbers, &[], 3).is_empty());
    }

    #[test]
    fn more_mines_left_than_can_be_counted_says_nothing() {
        let deep: Vec<usize> = (10..500).collect();
        assert!(by_total(&[Constraint::new(&[0, 1], 1)], &deep, 300).is_empty());
        assert!(by_total(&[Constraint::new(&[0, 1], 1)], &deep, 127).is_empty());
    }
}
