//! The game's only source of randomness: a tiny seedable generator, so a seed reproduces a
//! whole game.

/// xorshift64*: small, fast, seedable, and plenty for laying mines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // One round of splitmix64, so neighbouring seeds (two days running, say) start far
        // apart. It's a bijection, so only one seed gives the all-zero state to avoid.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self(if z == 0 { 1 } else { z })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// An integer in `0..n`. `n` must not be 0.
    pub fn below(&mut self, n: usize) -> usize {
        // The high bits are the best mixed; the bias for small `n` is negligible.
        (((self.next_u64() >> 32) * n as u64) >> 32) as usize
    }

    /// One of `items`, or `None` (drawing nothing) if there are none.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        if items.is_empty() {
            None
        } else {
            Some(items[self.below(items.len())])
        }
    }

    /// Moves `n` random items to the front, in random order.
    pub fn shuffle_front<T>(&mut self, items: &mut [T], n: usize) {
        for i in 0..n.min(items.len()) {
            let j = i + self.below(items.len() - i);
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_numbers() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        assert!((0..50).all(|_| a.next_u64() == b.next_u64()));
        let firsts: std::collections::HashSet<u64> =
            (0..1000).map(|s| Rng::new(s).next_u64()).collect();
        assert_eq!(firsts.len(), 1000);
    }

    #[test]
    fn the_numbers_are_pinned_down() {
        // Saved replays and the daily board depend on these never changing.
        let mut r = Rng::new(2026);
        let got: Vec<u64> = (0..3).map(|_| r.next_u64()).collect();
        assert_eq!(
            got,
            [
                8_352_781_564_724_613_288,
                11_183_006_460_893_451_849,
                3_043_677_940_171_885_377
            ]
        );
    }

    #[test]
    fn below_stays_in_range_and_spreads_out() {
        let mut r = Rng::new(1);
        let mut counts = [0; 7];
        for _ in 0..7000 {
            counts[r.below(7)] += 1;
        }
        assert!(counts.iter().all(|c| (850..1150).contains(c)), "{counts:?}");
        assert_eq!(r.below(1), 0);
    }

    #[test]
    fn a_shuffle_keeps_every_item() {
        let mut r = Rng::new(3);
        let mut v: Vec<u32> = (0..100).collect();
        r.shuffle_front(&mut v, 40);
        assert_ne!(v[..40], (0..40).collect::<Vec<_>>()[..]);
        v.sort();
        assert_eq!(v, (0..100).collect::<Vec<_>>());
        assert_eq!(r.pick::<u32>(&[]), None);
    }
}
