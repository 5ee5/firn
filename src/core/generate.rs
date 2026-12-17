//! Laying the mines, from a seed and the first cell swept.

use super::difficulty::Spec;
use super::field::{within, Field};
use super::rng::Rng;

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

/// `spec.mines` mines at random, none in or touching `start`.
fn scatter(spec: Spec, start: usize, rng: &mut Rng) -> Field {
    let zone = clear_zone(spec, start);
    let mut cells: Vec<usize> = (0..spec.cells()).filter(|&i| !zone[i]).collect();
    rng.shuffle_front(&mut cells, spec.mines);
    Field::new(spec.width, spec.height, &cells[..spec.mines])
}

/// The board for `seed` when the first cell swept is `start`.
pub fn generate(spec: Spec, start: usize, seed: u64) -> Field {
    scatter(spec, start, &mut Rng::new(seed))
}
