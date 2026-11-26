mod layout;
mod render;
mod shuffle;

use std::io::{self, BufRead, IsTerminal, Write};

use clap::Parser;

use layout::Layout;
use render::Style;
use shuffle::Plan;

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

    /// Also print the pickup order as a list of cells (A1, C4, ...)
    #[arg(short, long)]
    list: bool,

    /// Force the number of columns instead of picking the best grid
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1..))]
    cols: Option<u32>,

    /// Seed for a reproducible shuffle (a random one is printed otherwise)
    #[arg(long)]
    seed: Option<u64>,

    /// Disable colors
    #[arg(long)]
    no_color: bool,
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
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

    if cli.step {
        step_through(&plan, style)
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

fn step_through(plan: &Plan, style: Style) -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout();
    let mut input = String::new();
    let mut step = 0;

    while step < plan.cards {
        if style.color {
            write!(out, "\x1b[2J\x1b[H")?; // clear screen
        } else {
            writeln!(out)?;
        }
        let cell = plan.pickup[step];
        let next = plan
            .pickup
            .get(step + 1)
            .map(|&c| format!("   then {}", plan.cell_name(c)))
            .unwrap_or_default();
        writeln!(out, "{}", header(plan, style))?;
        writeln!(
            out,
            "Step {}/{}: pick up {}{}\n",
            step + 1,
            plan.cards,
            style.highlight(&format!(" {} ", plan.cell_name(cell))),
            style.dim(&next),
        )?;
        write!(out, "{}", render::at_step(plan, step, style))?;
        write!(
            out,
            "\n{} ",
            style.dim("[Enter/Space/→] next  [Backspace/b/←] back  [q/Esc] quit")
        )?;
        out.flush()?;

        match read_action(&stdin, &mut input)? {
            Action::Next => step += 1,
            Action::Back => step = step.saturating_sub(1),
            Action::Quit => {
                writeln!(out)?;
                return Ok(());
            }
        }
    }

    writeln!(
        out,
        "\nAll {} cards picked up. The pile is shuffled.",
        plan.cards
    )?;
    Ok(())
}

enum Action {
    Next,
    Back,
    Quit,
}

/// Waits for the next step command. On a terminal this reacts to single key
/// presses; with piped input it reads one command per line instead.
fn read_action(stdin: &io::Stdin, input: &mut String) -> io::Result<Action> {
    if stdin.is_terminal() {
        return read_key();
    }
    input.clear();
    if stdin.lock().read_line(input)? == 0 {
        return Ok(Action::Quit); // EOF
    }
    Ok(match input.trim() {
        "q" | "Q" => Action::Quit,
        "b" | "B" => Action::Back,
        _ => Action::Next,
    })
}

fn read_key() -> io::Result<Action> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal;

    /// Restores the terminal even if reading fails.
    struct RawMode;
    impl Drop for RawMode {
        fn drop(&mut self) {
            let _ = terminal::disable_raw_mode();
        }
    }

    terminal::enable_raw_mode()?;
    let _raw = RawMode;
    loop {
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            // Raw mode swallows Ctrl-C / Ctrl-D, so handle them here.
            KeyCode::Char('c' | 'd') if ctrl => return Ok(Action::Quit),
            KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Ok(Action::Quit),
            KeyCode::Char('b' | 'B') | KeyCode::Left | KeyCode::Backspace => {
                return Ok(Action::Back);
            }
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right => return Ok(Action::Next),
            _ => {} // ignore anything else instead of advancing by accident
        }
    }
}
