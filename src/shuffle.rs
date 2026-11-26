//! The pickup plan: which cell to pick up at each step.

use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};

use crate::layout::Layout;

pub struct Plan {
    pub cards: usize,
    pub layout: Layout,
    pub seed: u64,
    /// `pickup[step]` is the cell (row-major index) picked up at that step.
    pub pickup: Vec<usize>,
    /// `step_of[cell]` is the step at which that cell is picked up.
    pub step_of: Vec<usize>,
}

impl Plan {
    pub fn new(cards: usize, layout: Layout, seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        // Cards are dealt into cells 0..cards, so a uniformly random pickup
        // order over those cells yields a uniformly shuffled pile.
        let mut pickup: Vec<usize> = (0..cards).collect();
        pickup.shuffle(&mut rng);

        let mut step_of = vec![0; cards];
        for (step, &cell) in pickup.iter().enumerate() {
            step_of[cell] = step;
        }
        Plan {
            cards,
            layout,
            seed,
            pickup,
            step_of,
        }
    }

    /// Human-readable cell name, e.g. `C4`: row letter, column number.
    pub fn cell_name(&self, cell: usize) -> String {
        let (r, c) = (cell / self.layout.cols, cell % self.layout.cols);
        format!("{}{}", row_label(r, self.layout.rows), c + 1)
    }
}

/// Rows are lettered A–Z; grids with more rows fall back to numbers.
pub fn row_label(row: usize, rows: usize) -> String {
    if rows <= 26 {
        char::from(b'A' + row as u8).to_string()
    } else {
        format!("R{}", row + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pickup_is_a_permutation_and_inverse_matches() {
        let plan = Plan::new(47, Layout::optimal(47), 42);
        let mut sorted = plan.pickup.clone();
        sorted.sort();
        assert_eq!(sorted, (0..47).collect::<Vec<_>>());
        for (step, &cell) in plan.pickup.iter().enumerate() {
            assert_eq!(plan.step_of[cell], step);
        }
    }

    #[test]
    fn same_seed_same_plan() {
        let a = Plan::new(48, Layout::optimal(48), 7);
        let b = Plan::new(48, Layout::optimal(48), 7);
        assert_eq!(a.pickup, b.pickup);
    }

    #[test]
    fn cell_names() {
        let plan = Plan::new(48, Layout::optimal(48), 0); // 6x8
        assert_eq!(plan.cell_name(0), "A1");
        assert_eq!(plan.cell_name(7), "A8");
        assert_eq!(plan.cell_name(8), "B1");
        assert_eq!(plan.cell_name(47), "F8");
    }
}
