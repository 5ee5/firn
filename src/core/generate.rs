//! Laying the mines so the board never needs a guess: a board is only offered if the solver
//! in `solver.rs` clears it from the first sweep. The method is in docs/GENERATION.md.
//!
//! The only randomness is one generator seeded with the game's seed, so a seed and a first
//! cell always give the same board.

use super::difficulty::Spec;
use super::field::{neighbours, transpose, within, Field};
use super::rng::Rng;
use super::solver::{solve_at, Know, Level, Solution};

/// How many times a drawn board is repaired before it's thrown away for a fresh draw.
pub const REPAIRS: u32 = 120;
/// How many boards are drawn before falling back on a packed one.
pub const DRAWS: u32 = 40;
/// The same for a hard board, before falling back on the boards of [`SURE_SEED`]. More, since
/// a drawn board is also thrown away for being too easy.
pub const HARD_DRAWS: u32 = 2000;
/// Hard boards' last resort: a seed that gives a hard board from every first cell of both hard
/// boards, which a test has tried one by one.
const SURE_SEED: u64 = 0;

/// How a board came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Drawn at random and solvable as it was.
    Drawn,
    /// Drawn at random, then repaired where the solver got stuck.
    Repaired,
    /// Every draw failed: the mines are packed against the far edge, or for a hard board, laid
    /// from the seed that's sure to work.
    LastResort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    pub field: Field,
    pub method: Method,
    /// Boards drawn, and repairs made across all of them.
    pub draws: u32,
    pub repairs: u32,
}

/// The cells that must stay clear so that sweeping `start` opens an area: it and everything it
/// touches.
fn clear_zone(spec: Spec, start: usize) -> Vec<bool> {
    let mut zone = vec![false; spec.cells()];
    zone[start] = true;
    for i in within(spec.width, spec.height, start, 1) {
        zone[i] = true;
    }
    zone
}

/// `spec.mines` mines at random, none in the clear zone.
fn scatter(spec: Spec, zone: &[bool], rng: &mut Rng) -> Field {
    let mut cells: Vec<usize> = (0..spec.cells()).filter(|&i| !zone[i]).collect();
    rng.shuffle_front(&mut cells, spec.mines);
    Field::new(spec.width, spec.height, &cells[..spec.mines])
}

/// Changes `field` a little where the solver, having got as far as `stuck`, could go no
/// further. Returns false if there was nothing it could change.
///
/// It picks one number on the edge of what's solved and makes it say something: either all
/// its covered neighbours become safe (their mines move away) or all become mines (mines move
/// in), whichever moves fewer. The mines go to, or come from, covered cells no number touches
/// yet, so the change doesn't disturb what's already solved. If the solved part is walled off
/// by mines with no number to work from, one mine of the wall moves instead.
fn repair(field: &mut Field, stuck: &Solution, zone: &[bool], rng: &mut Rng) -> bool {
    let (w, h, n) = (field.width(), field.height(), field.len());
    let view = &stuck.view;
    let unknown = |i: usize| view.know(i) == Know::Unknown;
    let open = |i: usize| matches!(view.know(i), Know::Open(_));
    // Covered cells no number touches: changing them changes nothing the solver has seen.
    let deep: Vec<usize> = (0..n)
        .filter(|&i| unknown(i) && !neighbours(w, h, i).any(open))
        .collect();
    let edge: Vec<usize> = (0..n)
        .filter(|&i| open(i) && neighbours(w, h, i).any(unknown))
        .collect();

    let Some(number) = rng.pick(&edge) else {
        // Walled off: move one mine of the wall into the ground behind it.
        let wall: Vec<usize> = (0..n)
            .filter(|&i| view.know(i) == Know::Mine && neighbours(w, h, i).any(unknown))
            .collect();
        let behind: Vec<usize> = deep
            .iter()
            .copied()
            .filter(|&i| !field.is_mine(i))
            .collect();
        let (Some(from), Some(to)) = (rng.pick(&wall), rng.pick(&behind)) else {
            return false;
        };
        field.set_mine(from, false);
        field.set_mine(to, true);
        return true;
    };

    let around: Vec<usize> = neighbours(w, h, number).filter(|&i| unknown(i)).collect();
    let mined: Vec<usize> = around
        .iter()
        .copied()
        .filter(|&i| field.is_mine(i))
        .collect();
    let safe: Vec<usize> = around
        .iter()
        .copied()
        .filter(|&i| !field.is_mine(i))
        .collect();
    // Where mines can go to or come from, best first: deep cells, then any covered cell, then
    // anywhere outside the clear zone.
    let elsewhere = |mine: bool, need: usize, rng: &mut Rng| -> Option<Vec<usize>> {
        let ok = |i: &usize| field.is_mine(*i) == mine && !zone[*i] && !around.contains(i);
        let tiers: [Vec<usize>; 3] = [
            deep.iter().copied().filter(ok).collect(),
            (0..n).filter(|&i| unknown(i)).filter(ok).collect(),
            (0..n).filter(ok).collect(),
        ];
        let mut cells = tiers.into_iter().find(|t| t.len() >= need)?;
        rng.shuffle_front(&mut cells, need);
        cells.truncate(need);
        Some(cells)
    };
    // Clearing moves the number's mines out; filling moves mines in to its safe cells.
    let clear_first = mined.len() <= safe.len();
    for clear in [clear_first, !clear_first] {
        let (here, mine_there) = if clear {
            (&mined, false)
        } else {
            (&safe, true)
        };
        if let Some(there) = elsewhere(mine_there, here.len(), rng) {
            for (&a, &b) in here.iter().zip(&there) {
                field.set_mine(a, !clear);
                field.set_mine(b, clear);
            }
            return true;
        }
    }
    false
}

/// A board that's certain to be solvable: the mines fill whole rows from the edge furthest
/// from `start`, and then part of the next row from one end. The numbers along the front of
/// such a block give every mine away one at a time.
fn packed(spec: Spec, start: usize) -> Field {
    let (w, h) = (spec.width, spec.height);
    let from_top = start / w >= h / 2;
    let cells: Vec<usize> = (0..spec.mines)
        .map(|k| {
            let (row, col) = (k / w, k % w);
            let y = if from_top { row } else { h - 1 - row };
            y * w + col
        })
        .collect();
    Field::new(w, h, &cells)
}

/// Draws and repairs boards until one can be cleared by the rules of `level`, up to `draws` of
/// them. A hard board must also need a whole group of numbers taken together somewhere: one
/// the two basic rules can clear is dropped, and so is one where all they lack is a count of
/// the mines left at the very end.
fn draw_until(
    level: Level,
    spec: Spec,
    start: usize,
    draws: u32,
    rng: &mut Rng,
) -> Option<Generated> {
    let zone = clear_zone(spec, start);
    let mut repairs = 0;
    for draw in 1..=draws {
        let mut field = scatter(spec, &zone, rng);
        for round in 0..=REPAIRS {
            let solution = solve_at(level, &field, start);
            if solution.solved {
                if level == Level::Hard && solution.groups == 0 {
                    break;
                }
                let method = if round == 0 {
                    Method::Drawn
                } else {
                    Method::Repaired
                };
                return Some(Generated {
                    field,
                    method,
                    draws: draw,
                    repairs,
                });
            }
            if round == REPAIRS || !repair(&mut field, &solution, &zone, rng) {
                break;
            }
            repairs += 1;
        }
    }
    None
}

fn generate_wide(level: Level, spec: Spec, start: usize, rng: &mut Rng) -> Generated {
    let last_resort = |field| Generated {
        field,
        method: Method::LastResort,
        draws: 0,
        repairs: 0,
    };
    match level {
        Level::Basic => draw_until(level, spec, start, DRAWS, rng)
            .unwrap_or_else(|| last_resort(packed(spec, start))),
        // (The packed board is solvable but not hard, so it's only there to end the matter on
        // a size of hard board nobody has tried the sure seed on.)
        Level::Hard => draw_until(level, spec, start, HARD_DRAWS, rng).unwrap_or_else(|| {
            let sure = draw_until(level, spec, start, HARD_DRAWS, &mut Rng::new(SURE_SEED));
            last_resort(sure.map_or_else(|| packed(spec, start), |g| g.field))
        }),
    }
}

/// The board for `seed` when the first cell swept is `start`, and how it came about. The rules
/// of `level` clear it, and for a hard board the basic ones don't.
///
/// A board taller than it is wide is made on its side and turned, so Expert held upright
/// is the same board as Expert in a wide window.
pub fn generate_with(level: Level, spec: Spec, start: usize, seed: u64) -> Generated {
    let mut rng = Rng::new(seed);
    if spec.height <= spec.width {
        return generate_wide(level, spec, start, &mut rng);
    }
    let turned_start = transpose(spec.width, start, spec.height);
    let mut g = generate_wide(level, spec.turned(), turned_start, &mut rng);
    g.field = g.field.transposed();
    g
}

/// The board for `seed` when the first cell swept is `start`.
pub fn generate(level: Level, spec: Spec, start: usize, seed: u64) -> Field {
    generate_with(level, spec, start, seed).field
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::solver::{solve, solve_plainly};

    /// A board for the two basic rules, as every kind but the hard ones is.
    fn generate_with(spec: Spec, start: usize, seed: u64) -> Generated {
        super::generate_with(Level::Basic, spec, start, seed)
    }

    fn generate(spec: Spec, start: usize, seed: u64) -> Field {
        generate_with(spec, start, seed).field
    }

    const BEGINNER: Spec = Spec::new(9, 9, 10);
    const INTERMEDIATE: Spec = Spec::new(16, 16, 40);
    const EXPERT: Spec = Spec::new(30, 16, 99);

    /// What a no-guess board has to be.
    fn check(spec: Spec, start: usize, g: &Generated) {
        let f = &g.field;
        assert_eq!((f.width(), f.height()), (spec.width, spec.height));
        assert_eq!(f.mine_count(), spec.mines, "{spec:?}");
        assert_eq!(f.count(start), 0, "the first sweep must open an area");
        assert!(!f.is_mine(start));
        assert!(
            solve(f, start).solved,
            "{spec:?} from {start} needs a guess"
        );
    }

    /// The same, and checked again by the plain solver rather than the fast one the generator
    /// used. It's slow, so it's kept for a share of the boards.
    fn check_plainly(spec: Spec, start: usize, g: &Generated) {
        check(spec, start, g);
        assert!(
            solve_plainly(&g.field, start).solved,
            "{spec:?} from {start}"
        );
    }

    fn starts(spec: Spec, rng: &mut Rng) -> [usize; 4] {
        let (w, h) = (spec.width, spec.height);
        // A corner, an edge, the middle and anywhere.
        [0, w / 2, (h / 2) * w + w / 2, rng.below(w * h)]
    }

    #[test]
    fn every_beginner_board_is_solvable_without_a_guess() {
        let mut rng = Rng::new(1);
        for seed in 0..400 {
            for start in starts(BEGINNER, &mut rng) {
                check_plainly(BEGINNER, start, &generate_with(BEGINNER, start, seed));
            }
        }
    }

    #[test]
    fn every_intermediate_board_is_solvable_without_a_guess() {
        let mut rng = Rng::new(2);
        for seed in 0..150 {
            for start in starts(INTERMEDIATE, &mut rng) {
                check(
                    INTERMEDIATE,
                    start,
                    &generate_with(INTERMEDIATE, start, seed),
                );
            }
        }
    }

    #[test]
    fn every_expert_board_is_solvable_without_a_guess_either_way_up() {
        let mut rng = Rng::new(3);
        for seed in 0..60 {
            for spec in [EXPERT, EXPERT.turned()] {
                for start in starts(spec, &mut rng) {
                    let g = generate_with(spec, start, seed);
                    if seed % 10 == 0 {
                        check_plainly(spec, start, &g);
                    } else {
                        check(spec, start, &g);
                    }
                }
            }
        }
    }

    #[test]
    fn custom_boards_at_the_limits_are_solvable_without_a_guess() {
        let mut rng = Rng::new(4);
        for (i, (w, h)) in [(6, 6), (6, 40), (40, 6), (24, 30), (40, 40), (13, 7)]
            .into_iter()
            .enumerate()
        {
            for mines in [1, Spec::max_mines(w, h) / 2, Spec::max_mines(w, h)] {
                let spec = Spec::custom(w, h, mines);
                for start in starts(spec, &mut rng) {
                    check(spec, start, &generate_with(spec, start, i as u64));
                }
            }
        }
    }

    #[test]
    fn the_same_seed_and_start_give_the_same_board() {
        for spec in [BEGINNER, EXPERT, EXPERT.turned()] {
            let a = generate_with(spec, 40, 123);
            assert_eq!(a, generate_with(spec, 40, 123));
            assert_ne!(a.field, generate(spec, 40, 124));
        }
    }

    #[test]
    fn expert_upright_is_expert_on_its_side() {
        let tall = EXPERT.turned();
        for seed in 0..20 {
            let start = 5 * 30 + 12;
            let wide = generate(EXPERT, start, seed);
            let upright = generate(tall, transpose(30, start, 16), seed);
            assert_eq!(upright, wide.transposed());
        }
    }

    #[test]
    fn boards_are_pinned_down() {
        // The daily board and saved replays depend on a seed always giving the same board.
        let f = generate(BEGINNER, 40, 2026);
        let mines: Vec<usize> = (0..81).filter(|&i| f.is_mine(i)).collect();
        assert_eq!(mines, [11, 13, 25, 35, 51, 53, 59, 74, 75, 78]);
        let f = super::generate(Level::Hard, INTERMEDIATE, 100, 2026);
        let mines: Vec<usize> = (0..256).filter(|&i| f.is_mine(i)).collect();
        #[rustfmt::skip]
        assert_eq!(mines, [
            32, 34, 37, 49, 51, 53, 59, 63, 70, 82, 87, 89, 93, 104, 110, 120, 125, 130, 131, 136,
            140, 144, 148, 160, 167, 175, 178, 179, 186, 195, 197, 198, 208, 210, 212, 216, 222,
            226, 234, 235,
        ]);
    }

    #[test]
    fn repairs_keep_the_mine_count_and_the_clear_zone() {
        let mut rng = Rng::new(9);
        let (mut repaired, mut tried) = (0, 0);
        for seed in 0..300 {
            let spec = EXPERT;
            let start = rng.below(spec.cells());
            let zone = clear_zone(spec, start);
            let mut field = scatter(spec, &zone, &mut Rng::new(seed));
            let solution = solve(&field, start);
            if solution.solved {
                continue;
            }
            tried += 1;
            let before = field.clone();
            if repair(&mut field, &solution, &zone, &mut rng) {
                repaired += 1;
                assert_ne!(field, before);
            }
            assert_eq!(field.mine_count(), spec.mines);
            assert!((0..spec.cells()).all(|i| !(zone[i] && field.is_mine(i))));
        }
        assert!(tried > 200 && repaired == tried, "{repaired} of {tried}");
    }

    #[test]
    fn a_packed_board_is_always_solvable() {
        // The fallback is only ever asked for boards at least as wide as they are high.
        for (w, h) in [
            (6, 6),
            (7, 6),
            (8, 7),
            (9, 9),
            (30, 16),
            (40, 40),
            (40, 6),
            (8, 8),
        ] {
            for mines in [1, w - 1, w, w + 1, Spec::max_mines(w, h)] {
                let spec = Spec::custom(w, h, mines);
                // Every first cell on a small board; on a big one, every seventh.
                let step = if spec.cells() > 100 { 7 } else { 1 };
                for start in (0..spec.cells()).step_by(step) {
                    let g = Generated {
                        field: packed(spec, start),
                        method: Method::LastResort,
                        draws: 0,
                        repairs: 0,
                    };
                    if spec.cells() > 100 {
                        check(spec, start, &g);
                    } else {
                        check_plainly(spec, start, &g);
                    }
                }
            }
        }
    }

    #[test]
    fn the_classic_boards_never_need_the_fallback() {
        for (spec, seeds) in [(BEGINNER, 300), (INTERMEDIATE, 150), (EXPERT, 60)] {
            for seed in 0..seeds {
                let start = (seed as usize * 37) % spec.cells();
                let g = generate_with(spec, start, seed);
                assert_ne!(g.method, Method::LastResort, "{spec:?} seed {seed}");
            }
        }
    }

    /// What a hard board has to be: whole and open at the start like any other, cleared by the
    /// hard solver, and not by the basic one.
    fn check_hard(spec: Spec, start: usize, f: &Field) {
        assert_eq!((f.width(), f.height()), (spec.width, spec.height));
        assert_eq!(f.mine_count(), spec.mines);
        assert!(!f.is_mine(start) && f.count(start) == 0);
        assert!(!solve(f, start).solved, "{spec:?} from {start} is too easy");
        let s = solve_at(Level::Hard, f, start);
        assert!(s.solved, "{spec:?} from {start} needs a guess");
        assert!(s.groups > 0, "{spec:?} from {start} needs no group");
    }

    #[test]
    fn every_hard_board_needs_the_hard_solver_and_no_guess() {
        let mut rng = Rng::new(5);
        for (spec, seeds) in [(INTERMEDIATE, 60), (EXPERT, 25), (EXPERT.turned(), 25)] {
            for seed in 0..seeds {
                for start in starts(spec, &mut rng) {
                    let g = super::generate_with(Level::Hard, spec, start, seed);
                    check_hard(spec, start, &g.field);
                    assert_ne!(g.method, Method::LastResort, "{spec:?} seed {seed}");
                }
            }
        }
        // A share are checked by the plain basic solver too.
        for seed in 0..10 {
            let f = super::generate(Level::Hard, INTERMEDIATE, 100, seed);
            assert!(!solve_plainly(&f, 100).solved);
        }
    }

    #[test]
    fn hard_boards_come_from_their_seed_and_are_the_same_on_their_side() {
        for seed in 0..5 {
            let start = 5 * 30 + 12;
            let wide = super::generate(Level::Hard, EXPERT, start, seed);
            assert_eq!(wide, super::generate(Level::Hard, EXPERT, start, seed));
            assert_ne!(wide, generate(EXPERT, start, seed));
            let turned = transpose(30, start, 16);
            let upright = super::generate(Level::Hard, EXPERT.turned(), turned, seed);
            assert_eq!(upright, wide.transposed());
        }
    }

    #[test]
    fn the_sure_seed_gives_a_hard_board_from_every_first_cell() {
        // What makes hard generation certain to end with a hard board. The upright board is
        // made on its side, so these are all there are.
        // (It's 736 boards, so it's shared out between threads.)
        const THREADS: usize = 8;
        std::thread::scope(|scope| {
            for t in 0..THREADS {
                scope.spawn(move || {
                    for spec in [INTERMEDIATE, EXPERT] {
                        for start in (t..spec.cells()).step_by(THREADS) {
                            let mut rng = Rng::new(SURE_SEED);
                            let g = draw_until(Level::Hard, spec, start, HARD_DRAWS, &mut rng)
                                .unwrap_or_else(|| panic!("{spec:?} from {start}"));
                            check_hard(spec, start, &g.field);
                        }
                    }
                });
            }
        });
    }

    /// `cargo test --release generation_report -- --ignored --nocapture` prints how boards
    /// come about and how long they take, for docs/GENERATION.md.
    #[test]
    #[ignore]
    fn generation_report() {
        use Level::{Basic, Hard};
        let boards = [
            ("Beginner", Basic, BEGINNER, 3000),
            ("Intermediate", Basic, INTERMEDIATE, 2000),
            ("Expert", Basic, EXPERT, 1000),
            ("Expert upright", Basic, EXPERT.turned(), 1000),
            ("Custom 40x40 at 25%", Basic, Spec::custom(40, 40, 400), 200),
            ("Custom 6x6 at 25%", Basic, Spec::custom(6, 6, 9), 2000),
            ("Custom 24x30 at 25%", Basic, Spec::custom(24, 30, 180), 300),
            ("Hard Intermediate", Hard, INTERMEDIATE, 2000),
            ("Hard Expert", Hard, EXPERT, 1000),
            ("Hard Expert upright", Hard, EXPERT.turned(), 1000),
        ];
        for (name, level, spec, n) in boards {
            let mut rng = Rng::new(11);
            let (mut drawn, mut repaired, mut packed) = (0, 0, 0);
            let (mut draws, mut repairs, mut worst_repairs) = (0u64, 0u64, 0);
            let (mut pairs, mut singles, mut bv) = (0u64, 0u64, 0u64);
            let (mut groups, mut totals, mut worst_draws) = (0u64, 0u64, 0);
            let (mut with_totals, mut most_groups) = (0, 0);
            let mut worst = std::time::Duration::ZERO;
            let all = std::time::Instant::now();
            for seed in 0..n {
                let start = rng.below(spec.cells());
                let t = std::time::Instant::now();
                let g = super::generate_with(level, spec, start, seed);
                worst = worst.max(t.elapsed());
                match g.method {
                    Method::Drawn => drawn += 1,
                    Method::Repaired => repaired += 1,
                    Method::LastResort => packed += 1,
                }
                draws += u64::from(g.draws);
                repairs += u64::from(g.repairs);
                worst_repairs = worst_repairs.max(g.repairs);
                worst_draws = worst_draws.max(g.draws);
                let s = solve_at(level, &g.field, start);
                groups += u64::from(s.groups);
                totals += u64::from(s.totals);
                with_totals += u32::from(s.totals > 0);
                most_groups = most_groups.max(s.groups);
                pairs += u64::from(s.pairs);
                singles += u64::from(s.singles);
                bv += u64::from(crate::core::score::three_bv(&g.field));
            }
            let nf = n as f64;
            println!(
                "{name}: drawn {:.1}% repaired {:.1}% last resort {packed} | draws {:.2} \
                 (worst {worst_draws}) repairs {:.1} (worst {worst_repairs}) | mean {:.2?} worst {worst:.2?} | pair steps {:.1}% | 3BV {:.0}",
                100.0 * drawn as f64 / nf,
                100.0 * repaired as f64 / nf,
                draws as f64 / nf,
                repairs as f64 / nf,
                all.elapsed() / n as u32,
                100.0 * pairs as f64 / (pairs + singles) as f64,
                bv as f64 / nf,
            );
            if level == Hard {
                println!(
                    "    a board: {:.2} group steps (most {most_groups}), {:.2} by the mines \
                     left | {:.1}% need the mines left too",
                    groups as f64 / nf,
                    totals as f64 / nf,
                    100.0 * f64::from(with_totals) / nf,
                );
            }
        }
    }
}
