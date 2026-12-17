//! Measures of a board and of how well it was played.
//!
//! **3BV** (Bechtel's Board Benchmark Value) is the fewest left clicks that clear a board
//! without chording: one for each opening, plus one for each number no opening uncovers. It
//! says how much work a board holds, so 3BV per second compares speed fairly across boards.

use super::field::Field;

pub fn three_bv(f: &Field) -> u32 {
    let n = f.len();
    let mut seen = vec![false; n];
    let mut total = 0;
    let mut stack = Vec::new();
    for i in 0..n {
        if f.is_mine(i) || f.count(i) != 0 || seen[i] {
            continue;
        }
        // An opening: everything its zeros touch comes with it.
        total += 1;
        seen[i] = true;
        stack.push(i);
        while let Some(j) = stack.pop() {
            for k in f.neighbours(j) {
                if !seen[k] {
                    seen[k] = true;
                    if f.count(k) == 0 {
                        stack.push(k);
                    }
                }
            }
        }
    }
    total + (0..n).filter(|&i| !seen[i] && !f.is_mine(i)).count() as u32
}

/// 3BV cleared per second.
pub fn per_second(three_bv: u32, seconds: f32) -> f32 {
    // A lucky Beginner board can fall to one click, in no time at all.
    three_bv as f32 / seconds.max(0.1)
}

/// How a finished board ranks for the gallery: its 3BV times the 3BV per second it was cleared
/// at, so both a harder board and a faster one hang higher.
pub fn rating(three_bv: u32, seconds: f32) -> f32 {
    three_bv as f32 * per_second(three_bv, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_field_is_one_click() {
        assert_eq!(three_bv(&Field::parse(&["...", "..."])), 1);
    }

    #[test]
    fn openings_count_once_and_lone_numbers_each() {
        // The mine's neighbours all border the opening.
        assert_eq!(three_bv(&Field::parse(&["*...", "....", "...."])), 1);
        // No zeros at all: every number is its own click.
        assert_eq!(three_bv(&Field::parse(&["...", ".*.", "..."])), 8);
        // A wall of mines splits two openings.
        assert_eq!(three_bv(&Field::parse(&["..*..", "..*..", "..*.."])), 2);
        // An opening on the left, then two numbers shut in on the right.
        assert_eq!(three_bv(&Field::parse(&["..*.", "..*."])), 3);
    }

    #[test]
    fn a_number_shared_by_two_openings_belongs_to_neither_twice() {
        let f = Field::parse(&["...*...", ".......", "...*..."]);
        // Zeros at both ends, joined by nothing: 2 openings, and the middle numbers that
        // touch no zero.
        assert_eq!(three_bv(&f), 2 + 1);
    }

    #[test]
    fn three_bv_is_the_same_on_its_side() {
        let f = Field::parse(&["..*..*.", ".......", "*......", "....*.."]);
        assert_eq!(three_bv(&f), three_bv(&f.transposed()));
    }

    #[test]
    fn harder_and_faster_boards_rate_higher() {
        assert!(rating(100, 50.0) > rating(100, 60.0));
        assert!(rating(100, 50.0) > rating(50, 25.0));
        assert!(per_second(1, 0.0).is_finite());
    }
}
