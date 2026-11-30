//! Drawing the grid as a box table in the terminal.

use std::fmt::Write as _;

use crate::piles::{PilePlan, pile_name};
use crate::shuffle::{Plan, row_label};

/// ANSI styling, disabled when stdout is not a terminal or NO_COLOR is set.
#[derive(Clone, Copy)]
pub struct Style {
    pub color: bool,
}

impl Style {
    fn wrap(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    pub fn bold(&self, s: &str) -> String {
        self.wrap("1", s)
    }
    pub fn dim(&self, s: &str) -> String {
        self.wrap("2", s)
    }
    pub fn highlight(&self, s: &str) -> String {
        self.wrap("1;30;43", s) // bold black on yellow
    }
}

/// What a cell shows in a step-by-step view.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CellState {
    /// Still on the table, picked up later.
    Waiting,
    /// The card to pick up now.
    Current,
    /// Already picked up.
    Gone,
}

/// The full plan: each cell shows the step at which it is picked up.
pub fn overview(plan: &Plan, style: Style) -> String {
    grid(plan, style, |_| CellState::Current, false)
}

/// The table as it looks before pickup step `step` (0-based): earlier cells
/// are empty, the current cell is highlighted, later ones are dimmed.
pub fn at_step(plan: &Plan, step: usize, style: Style) -> String {
    grid(
        plan,
        style,
        |s| match s.cmp(&step) {
            std::cmp::Ordering::Less => CellState::Gone,
            std::cmp::Ordering::Equal => CellState::Current,
            std::cmp::Ordering::Greater => CellState::Waiting,
        },
        true,
    )
}

fn grid(plan: &Plan, style: Style, state: impl Fn(usize) -> CellState, stepping: bool) -> String {
    let (rows, cols) = (plan.layout.rows, plan.layout.cols);
    let digits = plan.cards.to_string().len();
    let inner = digits + 2; // one space of padding on each side
    let label_w = row_label(rows - 1, rows).len();

    let mut out = String::new();
    let margin = " ".repeat(label_w + 1);

    // Column header, centred over each cell.
    out.push_str(&margin);
    for c in 0..cols {
        let _ = write!(out, " {:^inner$}", c + 1);
    }
    out.push('\n');

    let rule = |l: &str, m: &str, r: &str| {
        let seg = "─".repeat(inner);
        format!("{margin}{l}{}{r}\n", vec![seg; cols].join(m))
    };

    out.push_str(&rule("┌", "┬", "┐"));
    for r in 0..rows {
        let _ = write!(out, "{:>label_w$} │", row_label(r, rows));
        for c in 0..cols {
            let cell = r * cols + c;
            let text = if cell >= plan.cards {
                " ".repeat(inner)
            } else {
                let step = plan.step_of[cell];
                let num = format!("{:>digits$}", step + 1);
                match state(step) {
                    CellState::Gone => " ".repeat(inner),
                    CellState::Waiting => style.dim(&format!(" {num} ")),
                    CellState::Current if stepping => style.highlight(&format!("[{num}]")),
                    CellState::Current => format!(" {num} "),
                }
            };
            out.push_str(&text);
            out.push('│');
        }
        out.push('\n');
        if r + 1 < rows {
            out.push_str(&rule("├", "┼", "┤"));
        }
    }
    out.push_str(&rule("└", "┴", "┘"));
    out
}

/// The pickup sequence as cell names, wrapped into columns.
pub fn sequence(plan: &Plan) -> String {
    let digits = plan.cards.to_string().len();
    let name_w = plan.cell_name(plan.layout.cells() - 1).len().max(2);
    let per_line = 8;
    let mut out = String::new();
    for (step, &cell) in plan.pickup.iter().enumerate() {
        let _ = write!(
            out,
            "{:>digits$}. {:<name_w$}",
            step + 1,
            plan.cell_name(cell)
        );
        out.push_str(if (step + 1) % per_line == 0 || step + 1 == plan.cards {
            "\n"
        } else {
            "   "
        });
    }
    out
}

/// Every pass of a pile shuffle: the pile for each card, in groups of four,
/// followed by how many cards each pile should end up with.
pub fn pile_overview(pp: &PilePlan, style: Style) -> String {
    let digits = pp.cards.to_string().len();
    let per_line = 16;
    let mut out = String::new();
    for (pass, deal) in pp.deals.iter().enumerate() {
        let _ = writeln!(
            out,
            "{}",
            style.bold(&format!("Pass {}/{}", pass + 1, pp.passes()))
        );
        for (line, chunk) in deal.chunks(per_line).enumerate() {
            let _ = write!(
                out,
                "  {}",
                style.dim(&format!("{:>digits$}", line * per_line + 1))
            );
            for group in chunk.chunks(4) {
                out.push_str("  ");
                let names: Vec<String> = group.iter().map(|&p| pile_name(p).to_string()).collect();
                out.push_str(&names.join(" "));
            }
            out.push('\n');
        }
        let _ = writeln!(
            out,
            "  {}\n",
            style.dim(&format!(
                "check: {}",
                counts_text(&pp.counts(pass, pp.cards))
            ))
        );
    }
    out
}

/// `A 13 · B 13 · C 12`
pub fn counts_text(counts: &[usize]) -> String {
    counts
        .iter()
        .enumerate()
        .map(|(p, n)| format!("{} {n}", pile_name(p)))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Where each pile lies on the table.
pub fn pile_layout(pp: &PilePlan) -> String {
    pile_grid(pp, 3, |p| format!(" {} ", pile_name(p)))
}

/// The piles on the table with how many cards each one holds after `dealt`
/// cards of `pass`; the pile the next card goes onto is highlighted.
pub fn pile_table(pp: &PilePlan, pass: usize, dealt: usize, style: Style) -> String {
    let counts = pp.counts(pass, dealt);
    let current = pp.deals[pass].get(dealt).copied();
    let digits = pp.cards.to_string().len();
    pile_grid(pp, digits + 4, |p| {
        let text = format!("{} {:>digits$}", pile_name(p), counts[p]);
        if Some(p) == current {
            style.highlight(&format!("[{text}]"))
        } else {
            style.dim(&format!(" {text} "))
        }
    })
}

/// The piles as a box table; `cell` must return `inner` visible characters.
fn pile_grid(pp: &PilePlan, inner: usize, cell: impl Fn(usize) -> String) -> String {
    let (rows, cols) = (pp.layout.rows, pp.layout.cols);
    let rule = |l: &str, m: &str, r: &str| {
        let seg = "─".repeat(inner);
        format!("  {l}{}{r}\n", vec![seg; cols].join(m))
    };

    let mut out = rule("┌", "┬", "┐");
    for r in 0..rows {
        out.push_str("  │");
        for c in 0..cols {
            let p = r * cols + c;
            out.push_str(&if p < pp.piles {
                cell(p)
            } else {
                " ".repeat(inner)
            });
            out.push('│');
        }
        out.push('\n');
        if r + 1 < rows {
            out.push_str(&rule("├", "┼", "┤"));
        }
    }
    out.push_str(&rule("└", "┴", "┘"));
    out
}
