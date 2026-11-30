mod layout;
mod piles;
mod render;
mod shuffle;
mod step;

use std::io::{self, IsTerminal, Write};

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use layout::Layout;
use piles::PilePlan;
use render::Style;
use shuffle::Plan;
use step::Walk;

/// Shuffle a deck by dealing it into a grid and picking it up in random order.
///
/// 1. Deal the cards face down into the grid, left to right, top to bottom
///    (A1, A2, ..., then B1, ...).
/// 2. Pick them up in the order shown, each card on top of the pile.
#[derive(Parser)]
#[command(name = "gridshuf", version, verbatim_doc_comment)]
struct Cli {
    /// Number of cards to shuffle
    #[arg(value_parser = clap::value_parser!(u32).range(1..=10_000))]
    cards: u32,

    /// Walk through the pickup one card at a time
    #[arg(short, long)]
    step: bool,

    /// Like --step, but advance on a timer. Picks a delay that suits the grid
    /// unless you give one in seconds. Starts paused, Space starts it.
    #[arg(
        long,
        value_name = "SECONDS",
        num_args = 0..=1,
        require_equals = true, // or `--autostep 52` would take the cards
        value_parser = step::parse_delay,
    )]
    autostep: Option<Option<f64>>,

    /// Also print the pickup order as a list of cells (A1, C4, ...)
    #[arg(short, long)]
    list: bool,

    /// Force the number of columns instead of picking the best grid
    /// (with --piles: of the grid the piles lie in)
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1..))]
    cols: Option<u32>,

    /// Use at most N piles instead of one spot per card, dealt over several
    /// passes.
    /// Ends in the same order as the grid shuffle with the same seed.
    #[arg(
        short,
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(2..=piles::MAX_PILES as i64),
        conflicts_with = "list",
    )]
    piles: Option<u32>,

    /// Seed for a reproducible shuffle (a random one is printed otherwise)
    #[arg(long)]
    seed: Option<u64>,

    /// Disable colors
    #[arg(long)]
    no_color: bool,
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    if cli.autostep.is_some() && !io::stdin().is_terminal() {
        let msg = "--autostep needs a terminal, or there would be no keys to pause it";
        Cli::command().error(ErrorKind::Io, msg).exit();
    }
    let cards = cli.cards as usize;
    let layout = match cli.cols {
        Some(c) => Layout::with_cols(cards, (c as usize).min(cards)),
        None => Layout::optimal(cards),
    };
    let seed = cli.seed.unwrap_or_else(rand::random);
    let plan = Plan::new(cards, layout, seed);
    let style = Style {
        color: !cli.no_color
            && std::env::var_os("NO_COLOR").is_none()
            && io::stdout().is_terminal(),
    };

    if let Some(max) = cli.piles {
        let max = max as usize;
        let mut pp = PilePlan::new(&plan, max);
        if let Some(cols) = cli.cols {
            pp = pp.with_cols(cols as usize);
        }
        let autostep = cli
            .autostep
            .map(|d| d.unwrap_or_else(|| step::pile_delay(pp.layout)));
        return if cli.step || autostep.is_some() {
            step_through_piles(&pp, max, autostep, style)
        } else {
            print(&pile_text(&pp, max, style))
        };
    }

    let autostep = cli
        .autostep
        .map(|d| d.unwrap_or_else(|| step::grid_delay(plan.layout)));
    if cli.step || autostep.is_some() {
        step_through(&plan, autostep, style)
    } else {
        match io::stdout().write_all(plan_text(&plan, style, cli.list).as_bytes()) {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()), // e.g. `| head`
            r => r,
        }
    }
}

fn header(plan: &Plan, style: Style) -> String {
    let empty = plan.layout.cells() - plan.cards;
    let gaps = match empty {
        0 => String::new(),
        1 => ", last cell empty".to_string(),
        n => format!(", last {n} cells empty"),
    };
    format!(
        "{} cards → {} × {} grid{gaps}   {}\n",
        style.bold(&plan.cards.to_string()),
        plan.layout.rows,
        plan.layout.cols,
        style.dim(&format!("(seed {})", plan.seed)),
    )
}

fn plan_text(plan: &Plan, style: Style, list: bool) -> String {
    let last = plan.cell_name(plan.cards - 1);
    let mut out = format!(
        "{}\n1. Deal face down, row by row: A1, A2, … {last}\n\
         2. Pick up in the numbered order, each card on top of the pile.\n\n{}",
        header(plan, style),
        render::overview(plan, style),
    );
    if list {
        out.push_str("\nPickup order:\n");
        out.push_str(&render::sequence(plan));
    }
    out
}

fn step_through(plan: &Plan, autostep: Option<f64>, style: Style) -> io::Result<()> {
    let frame = |step: usize| {
        let cell = plan.pickup[step];
        let next = plan
            .pickup
            .get(step + 1)
            .map(|&c| format!("   then {}", plan.cell_name(c)))
            .unwrap_or_default();
        format!(
            "{}\nStep {}/{}: pick up {}{}\n\n{}",
            header(plan, style),
            step + 1,
            plan.cards,
            style.highlight(&format!(" {} ", plan.cell_name(cell))),
            style.dim(&next),
            render::at_step(plan, step, style),
        )
    };
    Walk {
        steps: plan.cards,
        frame,
        holds: |_| false,
        done: format!("All {} cards picked up. The pile is shuffled.", plan.cards),
        autostep,
        style,
    }
    .run()
}

/// Writes to stdout, ignoring a closed pipe (e.g. `| head`).
fn print(text: &str) -> io::Result<()> {
    match io::stdout().write_all(text.as_bytes()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        r => r,
    }
}

fn pile_header(pp: &PilePlan, max: usize, style: Style) -> String {
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut out = format!(
        "{} cards → {} ({} × {} grid), {}   {}\n",
        style.bold(&pp.cards.to_string()),
        plural(pp.piles, "pile", "piles"),
        pp.layout.rows,
        pp.layout.cols,
        plural(pp.passes(), "pass", "passes"),
        style.dim(&format!("(seed {})", pp.seed)),
    );
    if pp.piles < max {
        let note = format!(
            "{max} piles would still need {}, so only {} used.",
            plural(pp.passes(), "pass", "passes"),
            if pp.piles == 1 {
                "1 is".to_string()
            } else {
                format!("{} are", pp.piles)
            },
        );
        out.push_str(&style.dim(&note));
        out.push('\n');
    }
    out
}

/// `A on B on C (A on top)`
fn stacking(pp: &PilePlan) -> String {
    let names: Vec<String> = (0..pp.piles)
        .map(|p| piles::pile_name(p).to_string())
        .collect();
    format!("{} (A on top)", names.join(" on "))
}

fn pile_text(pp: &PilePlan, max: usize, style: Style) -> String {
    format!(
        "{}\nLay out the piles like this:\n\n{}\n\
         Hold the deck face down. In each pass:\n\
         1. Deal from the top, one card at a time, face down onto the pile shown.\n\
         2. Stack the piles {} and use the stack as the deck again.\n\n{}",
        pile_header(pp, max, style),
        render::pile_layout(pp),
        stacking(pp),
        render::pile_overview(pp, style),
    )
}

fn step_through_piles(
    pp: &PilePlan,
    max: usize,
    autostep: Option<f64>,
    style: Style,
) -> io::Result<()> {
    // Each pass has one step per card plus one for stacking the piles.
    let per_pass = pp.cards + 1;
    let frame = |step: usize| {
        let (pass, dealt) = (step / per_pass, step % per_pass);
        let progress = format!("Pass {}/{}", pass + 1, pp.passes());
        let todo = if let Some(&pile) = pp.deals[pass].get(dealt) {
            let next = match pp.deals[pass].get(dealt + 1) {
                Some(&p) => format!("   then {}", piles::pile_name(p)),
                None => "   then stack the piles".to_string(),
            };
            format!(
                "{progress} · card {}/{}: deal onto {}{}",
                dealt + 1,
                pp.cards,
                style.highlight(&format!(" {} ", piles::pile_name(pile))),
                style.dim(&next),
            )
        } else {
            format!(
                "{progress} done: stack the piles {}\n{}",
                style.highlight(&format!(" {} ", stacking(pp))),
                style.dim(&format!(
                    "check: {}",
                    render::counts_text(&pp.counts(pass, pp.cards))
                )),
            )
        };
        format!(
            "{}\n{todo}\n\n{}",
            pile_header(pp, max, style),
            render::pile_table(pp, pass, dealt, style),
        )
    };
    Walk {
        steps: pp.passes() * per_pass,
        frame,
        // Stacking takes as long as it takes.
        holds: |step| step % per_pass == pp.cards,
        done: format!("All {} passes done. The deck is shuffled.", pp.passes()),
        autostep,
        style,
    }
    .run()
}
