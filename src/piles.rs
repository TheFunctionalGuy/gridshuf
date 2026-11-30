//! Shuffling with a few piles over several passes instead of a full grid.
//!
//! The grid shuffle moves every card to its final position in one go, which
//! needs one table spot per card. Here every card instead gets a *target
//! position* (where the grid shuffle with the same seed would put it), and
//! the deck is put into that order by an LSD radix sort done by hand:
//!
//! - Write each target position in base `k` (the number of piles), using
//!   `p` digits, where `p` is the smallest number with `k^p >= cards`.
//! - Pass `m` deals every card onto the pile given by digit `m` of its
//!   target, least significant digit first. Then the piles are stacked with
//!   pile A on top.
//!
//! Each pass sorts the deck by one more digit while keeping the order from
//! the previous passes among cards with the same digit, so after `p` passes
//! the deck is sorted by the whole target, i.e. it is in the grid order.
//!
//! One physical detail: dealing face down onto a pile reverses the order of
//! the cards in that pile. So each pass keeps the previous order *reversed*
//! instead of keeping it. We make up for this by using the complemented
//! digit `k - 1 - d` in every other pass, counting back from the last pass,
//! which sorts that pass descending, so the next reversal makes it ascending
//! again.

use crate::layout::Layout;
use crate::shuffle::Plan;

/// The most piles we can label with a single letter.
pub const MAX_PILES: usize = 26;

pub struct PilePlan {
    pub cards: usize,
    /// Number of piles used. Can be fewer than requested when fewer piles
    /// need the same number of passes.
    pub piles: usize,
    /// How the piles lie on the table, in reading order (A, B, … row by row).
    /// Only affects where they lie, not the resulting order.
    pub layout: Layout,
    pub seed: u64,
    /// `deals[pass][i]` is the pile the `i`-th card dealt in that pass goes
    /// onto (cards are dealt from the top of the deck).
    pub deals: Vec<Vec<usize>>,
}

impl PilePlan {
    /// Plan for at most `max_piles` piles (at least 2) that ends with the deck
    /// in exactly the order the grid `plan` produces.
    pub fn new(plan: &Plan, max_piles: usize) -> Self {
        assert!(
            (2..=MAX_PILES).contains(&max_piles),
            "need 2 to {MAX_PILES} piles"
        );
        let n = plan.cards;
        let passes = passes_needed(n, max_piles);
        let k = piles_needed(n, passes);

        // Picking up the grid puts the last picked card on top, so the card
        // dealt into `cell` ends up at this position (0 = top of the deck).
        let target: Vec<usize> = (0..n).map(|cell| n - 1 - plan.step_of[cell]).collect();

        // Card ids top first; initially card `i` is the `i`-th from the top,
        // the same card that the grid shuffle deals into cell `i`.
        let mut deck: Vec<usize> = (0..n).collect();
        let mut deals = Vec::with_capacity(passes);
        for pass in 0..passes {
            let place = k.pow(pass as u32);
            let complement = (passes - 1 - pass) % 2 == 1;
            let mut piles: Vec<Vec<usize>> = vec![Vec::new(); k];
            let mut deal = Vec::with_capacity(n);
            for &card in &deck {
                let digit = target[card] / place % k;
                let pile = if complement { k - 1 - digit } else { digit };
                deal.push(pile);
                piles[pile].push(card);
            }
            // Stack with pile A on top; each pile lies last dealt card first.
            deck = piles
                .into_iter()
                .flat_map(|p| p.into_iter().rev())
                .collect();
            deals.push(deal);
        }
        debug_assert!(deck.iter().enumerate().all(|(pos, &c)| target[c] == pos));

        PilePlan {
            cards: n,
            piles: k,
            layout: Layout::optimal(k),
            seed: plan.seed,
            deals,
        }
    }

    /// Lay the piles out in (at most) `cols` columns.
    pub fn with_cols(mut self, cols: usize) -> Self {
        self.layout = Layout::with_cols(self.piles, cols.min(self.piles));
        self
    }

    pub fn passes(&self) -> usize {
        self.deals.len()
    }

    /// How many cards are on each pile after the first `dealt` cards of
    /// `pass` have been dealt.
    pub fn counts(&self, pass: usize, dealt: usize) -> Vec<usize> {
        let mut counts = vec![0; self.piles];
        for &pile in &self.deals[pass][..dealt] {
            counts[pile] += 1;
        }
        counts
    }
}

/// Letter of a pile: A, B, C, …
pub fn pile_name(pile: usize) -> char {
    char::from(b'A' + pile as u8)
}

/// `base^exp >= n`, without overflowing.
fn reaches(base: usize, exp: usize, n: usize) -> bool {
    u32::try_from(exp)
        .ok()
        .and_then(|e| base.checked_pow(e))
        .is_none_or(|v| v >= n)
}

/// Fewest passes that can put `n` cards into any order with `piles` piles.
fn passes_needed(n: usize, piles: usize) -> usize {
    (1..).find(|&p| reaches(piles, p, n)).unwrap()
}

/// Fewest piles that still manage `n` cards in `passes` passes.
fn piles_needed(n: usize, passes: usize) -> usize {
    (1..).find(|&k| reaches(k, passes, n)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The deck after the grid shuffle, simulated step by step from the
    /// printed instructions. Card ids are their position before shuffling,
    /// result is top first.
    fn grid_result(plan: &Plan) -> Vec<usize> {
        // Deal the deck from the top into cells A1, A2, …
        let table: Vec<usize> = (0..plan.cards).collect();
        // Pick up in numbered order, each card on top (end of the Vec).
        let mut pile = Vec::new();
        for &cell in &plan.pickup {
            pile.push(table[cell]);
        }
        pile.reverse(); // top first
        pile
    }

    /// The deck after the pile shuffle, simulated from the printed
    /// instructions only: deal from the top onto the given piles, then put A
    /// on B, that on C, and so on.
    fn pile_result(pp: &PilePlan) -> Vec<usize> {
        let mut deck: Vec<usize> = (0..pp.cards).collect(); // top first
        for deal in &pp.deals {
            // Each pile is a stack whose top is the end of the Vec.
            let mut piles: Vec<Vec<usize>> = vec![Vec::new(); pp.piles];
            for (&card, &pile) in deck.iter().zip(deal) {
                piles[pile].push(card);
            }
            // Pick up A, put it on B, pick both up, put them on C, …
            let mut stack: Vec<usize> = Vec::new();
            for mut pile in piles {
                pile.extend(stack);
                stack = pile;
            }
            stack.reverse(); // top first
            deck = stack;
        }
        deck
    }

    const CARDS: &[usize] = &[
        1, 2, 3, 4, 5, 7, 8, 9, 10, 13, 16, 17, 24, 25, 26, 27, 32, 36, 40, 44, 47, 48, 52, 53, 54,
        60, 63, 64, 65, 78, 80, 81, 100, 104, 108, 110, 125, 216, 312, 500, 1000,
    ];
    const SEEDS: &[u64] = &[0, 1, 42, 1234, u64::MAX];

    #[test]
    fn same_order_as_grid() {
        for &n in CARDS {
            for &seed in SEEDS {
                let plan = Plan::new(n, Layout::optimal(n), seed);
                let expected = grid_result(&plan);
                for piles in 2..=MAX_PILES {
                    let pp = PilePlan::new(&plan, piles);
                    assert_eq!(
                        pile_result(&pp),
                        expected,
                        "{n} cards, {piles} piles, seed {seed}"
                    );
                }
            }
        }
    }

    #[test]
    fn same_order_as_grid_for_every_count_up_to_200() {
        for n in 1..=200 {
            let plan = Plan::new(n, Layout::optimal(n), n as u64);
            let expected = grid_result(&plan);
            for piles in [2, 3, 4, 5, 6, 8] {
                let pp = PilePlan::new(&plan, piles);
                assert_eq!(pile_result(&pp), expected, "{n} cards, {piles} piles");
            }
        }
    }

    #[test]
    fn grid_order_does_not_depend_on_columns() {
        // So the pile shuffle matches the grid no matter which --cols is used.
        for &n in &[10, 44, 52] {
            let base = grid_result(&Plan::new(n, Layout::optimal(n), 42));
            for cols in 1..=n {
                let plan = Plan::new(n, Layout::with_cols(n, cols), 42);
                assert_eq!(grid_result(&plan), base, "{n} cards, {cols} cols");
            }
        }
    }

    #[test]
    fn passes_and_piles_for_a_full_deck() {
        let plan = Plan::new(52, Layout::optimal(52), 42);
        let shape = |piles| {
            let pp = PilePlan::new(&plan, piles);
            (pp.piles, pp.passes())
        };
        assert_eq!(shape(2), (2, 6)); // 64
        assert_eq!(shape(3), (3, 4)); // 81
        assert_eq!(shape(4), (4, 3)); // 64
        assert_eq!(shape(7), (4, 3)); // 7 piles still need 3 passes (49 < 52)
        assert_eq!(shape(8), (8, 2)); // 64
        assert_eq!(shape(26), (8, 2)); // 26 piles still need 2 passes
    }

    #[test]
    fn passes_and_piles_are_minimal() {
        for n in 1..=1000 {
            for max in 2..=MAX_PILES {
                let (p, k) = (
                    passes_needed(n, max),
                    piles_needed(n, passes_needed(n, max)),
                );
                assert!(k <= max, "{n}/{max}: uses {k} piles");
                assert!(k.pow(p as u32) >= n, "{n}/{max}: {k}^{p} too small");
                assert!(p == 1 || max.pow(p as u32 - 1) < n, "{n}/{max}: extra pass");
                assert!(k == 1 || (k - 1).pow(p as u32) < n, "{n}/{max}: extra pile");
            }
        }
    }

    #[test]
    fn piles_lie_in_a_grid() {
        let plan = Plan::new(52, Layout::optimal(52), 42);
        let shape = |pp: PilePlan| (pp.layout.rows, pp.layout.cols);
        assert_eq!(shape(PilePlan::new(&plan, 2)), (1, 2));
        assert_eq!(shape(PilePlan::new(&plan, 3)), (2, 2));
        assert_eq!(shape(PilePlan::new(&plan, 4)), (2, 2));
        assert_eq!(shape(PilePlan::new(&plan, 8)), (2, 4));
        // Forced columns, never more than there are piles.
        assert_eq!(shape(PilePlan::new(&plan, 8).with_cols(3)), (3, 3));
        assert_eq!(shape(PilePlan::new(&plan, 8).with_cols(1)), (8, 1));
        assert_eq!(shape(PilePlan::new(&plan, 8).with_cols(99)), (1, 8));
    }

    #[test]
    fn every_pile_has_a_cell() {
        for n in 1..=200 {
            let plan = Plan::new(n, Layout::optimal(n), 1);
            for max in 2..=MAX_PILES {
                let pp = PilePlan::new(&plan, max);
                assert!(pp.layout.cells() >= pp.piles, "{n} cards, {max} piles");
                let pp = pp.with_cols(3);
                assert!(pp.layout.cells() >= pp.piles, "{n} cards, {max} piles");
            }
        }
    }

    #[test]
    fn deals_are_complete_and_counts_add_up() {
        let plan = Plan::new(44, Layout::optimal(44), 9);
        let pp = PilePlan::new(&plan, 3);
        for (pass, deal) in pp.deals.iter().enumerate() {
            assert_eq!(deal.len(), 44);
            assert!(deal.iter().all(|&p| p < pp.piles));
            assert_eq!(pp.counts(pass, 44).iter().sum::<usize>(), 44);
            assert_eq!(pp.counts(pass, 0), vec![0; pp.piles]);
        }
    }
}
