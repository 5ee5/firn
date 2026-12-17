//! Firn: a no-guess Minesweeper on a frozen lake.

// Until the window arrives in phase 3, most of the rules have no caller but their tests.
#![allow(dead_code)]

mod core;

fn main() {
    let mut g = core::Game::new(
        core::Difficulty::Beginner,
        core::Difficulty::Beginner.spec(core::Spec::custom(9, 9, 10), false),
        1,
    );
    g.apply(core::Action::Sweep(40));
    for y in 0..9 {
        let row: String = (0..9)
            .map(|x| g.number(y * 9 + x).map_or('#', |n| char::from(b'0' + n)))
            .collect();
        println!("{row}");
    }
}
