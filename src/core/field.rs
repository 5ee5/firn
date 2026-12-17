//! What's under the snow: where the mines are, and the number each other cell shows.
//!
//! Cells are numbered row by row, `y * width + x`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    width: usize,
    height: usize,
    mines: Vec<bool>,
    counts: Vec<u8>,
}

/// The cells touching cell `i` of a `w` × `h` board, at most eight.
pub fn neighbours(w: usize, h: usize, i: usize) -> impl Iterator<Item = usize> {
    within(w, h, i, 1)
}

/// The cells within `r` rows and columns of cell `i`, not counting itself, row by row.
pub fn within(w: usize, h: usize, i: usize, r: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
    let (y0, y1) = (y.saturating_sub(r), (y + r).min(h - 1));
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| y * w + x).filter(move |&j| j != i))
}

impl Field {
    /// A `width` × `height` field with mines at the cells `mines`.
    pub fn new(width: usize, height: usize, mines: &[usize]) -> Self {
        let mut f = Self {
            width,
            height,
            mines: vec![false; width * height],
            counts: vec![0; width * height],
        };
        for &i in mines {
            f.set_mine(i, true);
        }
        f
    }

    /// Reads a drawing, one string per row: `*` for a mine, anything else for none.
    #[cfg(test)]
    pub fn parse(rows: &[&str]) -> Self {
        let w = rows[0].len();
        let mines: Vec<usize> = rows
            .iter()
            .flat_map(|r| r.bytes())
            .enumerate()
            .filter(|&(_, b)| b == b'*')
            .map(|(i, _)| i)
            .collect();
        Self::new(w, rows.len(), &mines)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn len(&self) -> usize {
        self.mines.len()
    }

    pub fn is_mine(&self, i: usize) -> bool {
        self.mines[i]
    }

    /// How many mines touch cell `i`.
    pub fn count(&self, i: usize) -> u8 {
        self.counts[i]
    }

    pub fn mine_count(&self) -> usize {
        self.mines.iter().filter(|&&m| m).count()
    }

    pub fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> {
        neighbours(self.width, self.height, i)
    }

    /// Puts a mine at `i`, or takes it away, keeping the numbers around it right.
    pub fn set_mine(&mut self, i: usize, mine: bool) {
        if self.mines[i] == mine {
            return;
        }
        self.mines[i] = mine;
        for j in neighbours(self.width, self.height, i) {
            if mine {
                self.counts[j] += 1;
            } else {
                self.counts[j] -= 1;
            }
        }
    }

    /// The same field with rows and columns swapped.
    pub fn transposed(&self) -> Self {
        let mines: Vec<usize> = (0..self.len())
            .filter(|&i| self.mines[i])
            .map(|i| transpose(self.width, i, self.height))
            .collect();
        Self::new(self.height, self.width, &mines)
    }
}

/// Where cell `i` of a `w`-wide, `h`-high board goes when rows and columns are swapped.
pub fn transpose(w: usize, i: usize, h: usize) -> usize {
    (i % w) * h + i / w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_edges_and_middles_have_three_five_and_eight_neighbours() {
        let n = |i| neighbours(4, 3, i).collect::<Vec<_>>();
        assert_eq!(n(0), [1, 4, 5]);
        assert_eq!(n(1), [0, 2, 4, 5, 6]);
        assert_eq!(n(5), [0, 1, 2, 4, 6, 8, 9, 10]);
        assert_eq!(n(11), [6, 7, 10]);
        assert_eq!(within(5, 5, 12, 2).count(), 24);
        // A single row has no one above or below.
        assert_eq!(neighbours(3, 1, 1).collect::<Vec<_>>(), [0, 2]);
    }

    #[test]
    fn numbers_count_the_mines_around() {
        let f = Field::parse(&["*..", ".*.", "..*"]);
        let counts: Vec<u8> = (0..9).map(|i| f.count(i)).collect();
        assert_eq!(counts, [1, 2, 1, 2, 2, 2, 1, 2, 1]);
        assert_eq!(f.mine_count(), 3);
    }

    #[test]
    fn moving_a_mine_keeps_the_numbers_right() {
        let mut f = Field::parse(&["*..", "...", "..."]);
        f.set_mine(0, false);
        f.set_mine(8, true);
        f.set_mine(8, true);
        assert_eq!(f, Field::parse(&["...", "...", "..*"]));
    }

    #[test]
    fn transposing_swaps_rows_and_columns_and_undoes_itself() {
        let f = Field::parse(&["*..*", "..*."]);
        let t = f.transposed();
        assert_eq!(t, Field::parse(&["*.", "..", ".*", "*."]));
        assert_eq!(t.transposed(), f);
        for i in 0..f.len() {
            assert_eq!(f.count(i), t.count(transpose(4, i, 2)));
        }
    }
}
