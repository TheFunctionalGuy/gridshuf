//! Drawing the grid as a box table in the terminal.

use std::fmt::Write as _;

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
