//! Picking a grid size for a given number of cards.

/// A grid of `rows` × `cols` cells. Cards are dealt row by row, so only the
/// last row may be partially filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub rows: usize,
    pub cols: usize,
}

/// Widest grid (cols / rows) the automatic layout accepts.
const MAX_ASPECT: usize = 2;

impl Layout {
    pub fn cells(&self) -> usize {
        self.rows * self.cols
    }

    /// Layout with a fixed number of columns.
    pub fn with_cols(n: usize, cols: usize) -> Self {
        Layout {
            rows: n.div_ceil(cols),
            cols,
        }
    }

    /// The best grid for `n` cards.
    ///
    /// Among grids that are at least as wide as they are tall but no more
    /// than twice as wide, pick the one with the fewest empty cells, then the
    /// one closest to square. A landscape grid fits a table and a terminal
    /// better than a portrait one.
    pub fn optimal(n: usize) -> Self {
        assert!(n > 0, "need at least one card");
        (1..=n)
            .map(|cols| Self::with_cols(n, cols))
            .filter(|l| l.rows <= l.cols && l.cols <= MAX_ASPECT * l.rows)
            .min_by_key(|l| (l.cells() - n, l.cols - l.rows))
            // Unreachable for n >= 1 (cols = ceil(sqrt(n)) always qualifies),
            // but fall back to that instead of panicking.
            .unwrap_or_else(|| Self::with_cols(n, n.isqrt() + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt(n: usize) -> (usize, usize) {
        let l = Layout::optimal(n);
        (l.rows, l.cols)
    }

    #[test]
    fn exact_fits() {
        assert_eq!(opt(48), (6, 8));
        assert_eq!(opt(36), (6, 6));
        assert_eq!(opt(40), (5, 8));
        assert_eq!(opt(32), (4, 8));
        assert_eq!(opt(100), (10, 10));
    }

    #[test]
    fn awkward_counts_leave_few_gaps() {
        assert_eq!(opt(47), (6, 8)); // prime: one empty cell
        assert_eq!(opt(52), (6, 9)); // 4x13 is too wide
        assert_eq!(opt(1), (1, 1));
        assert_eq!(opt(2), (1, 2));
        assert_eq!(opt(3), (2, 2));
    }

    #[test]
    fn always_fits_and_never_wastes_a_row() {
        for n in 1..=2000 {
            let l = Layout::optimal(n);
            assert!(l.cells() >= n, "{n}: {l:?} too small");
            assert!(l.cells() - n < l.cols, "{n}: {l:?} has an empty row");
            assert!(l.rows <= l.cols, "{n}: {l:?} is portrait");
        }
    }
}
