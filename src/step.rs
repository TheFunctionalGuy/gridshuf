//! Walking through a shuffle one step at a time, by key press or on a timer.

use std::io::{self, BufRead, IsTerminal, Write};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal;

use crate::layout::Layout;
use crate::render::Style;

/// Accepted range for the autostep delay in seconds.
pub const MIN_DELAY: f64 = 0.1;
pub const MAX_DELAY: f64 = 60.0;
/// How much one press of ↑ / ↓ changes the delay.
const SPEED_STEP: f64 = 1.1;

/// The longest delay (in ms) we pick on our own.
const MAX_DEFAULT_MS: usize = 4000;

/// Default seconds per card for picking up a grid. Larger grids take longer to
/// search and to reach across.
pub fn grid_delay(layout: Layout) -> f64 {
    default_delay(800, 100, layout)
}

/// Default seconds per card for dealing onto piles.
pub fn pile_delay(layout: Layout) -> f64 {
    default_delay(600, 50, layout)
}

fn default_delay(base_ms: usize, per_line_ms: usize, layout: Layout) -> f64 {
    let ms = base_ms + per_line_ms * (layout.rows + layout.cols);
    ms.min(MAX_DEFAULT_MS) as f64 / 1000.0
}

/// Parses the value of `--autostep=SECONDS`.
pub fn parse_delay(s: &str) -> Result<f64, String> {
    match s.parse::<f64>() {
        Ok(d) if (MIN_DELAY..=MAX_DELAY).contains(&d) => Ok(d),
        _ => Err(format!("must be {MIN_DELAY} to {MAX_DELAY} seconds")),
    }
}

/// A step-by-step walkthrough.
pub struct Walk<F, H> {
    pub steps: usize,
    /// What to show at a step, without the key help.
    pub frame: F,
    /// Whether autostep must wait for a key at this step.
    pub holds: H,
    /// Printed after the last step.
    pub done: String,
    /// Seconds per step, or `None` to advance by key press only.
    pub autostep: Option<f64>,
    pub style: Style,
}

impl<F, H> Walk<F, H>
where
    F: Fn(usize) -> String,
    H: Fn(usize) -> bool,
{
    pub fn run(self) -> io::Result<()> {
        let stdin = io::stdin();
        let mut out = io::stdout();
        let mut input = String::new();
        let mut state = State::new(self.steps, self.autostep);
        let mut since = Instant::now();

        while !state.finished() {
            if self.style.color {
                write!(out, "\x1b[2J\x1b[H")?; // clear screen
            } else {
                writeln!(out)?;
            }
            let help = self.style.dim(&state.help(&self.holds));
            write!(out, "{}\n{help} ", (self.frame)(state.step))?;
            out.flush()?;

            let action = if stdin.is_terminal() {
                read_key(state.auto.is_some(), state.deadline(since))?
            } else {
                read_line(&stdin, &mut input)?
            };
            if matches!(action, Action::Quit) {
                break;
            }
            let effect = state.apply(action, &self.holds);
            if effect.restart_timer {
                since = Instant::now();
            }
            if effect.bell {
                write!(out, "\x07")?;
            }
        }

        writeln!(out)?;
        if state.finished() {
            writeln!(out, "{}", self.done)?;
        }
        if let Some(auto) = &state.auto {
            let delay = auto.delay;
            let note = format!("{delay:.2} s per card, reuse with --autostep={delay:.2}");
            writeln!(out, "{}", self.style.dim(&note))?;
        }
        Ok(())
    }
}

struct Auto {
    /// Seconds per step.
    delay: f64,
    paused: bool,
}

/// Where we are in a walk. Knows nothing about the terminal.
struct State {
    step: usize,
    steps: usize,
    auto: Option<Auto>,
}

#[derive(Default)]
struct Effect {
    restart_timer: bool,
    bell: bool,
}

impl State {
    /// Autostep starts paused, so there is time to get the cards ready.
    fn new(steps: usize, delay: Option<f64>) -> Self {
        let auto = delay.map(|delay| Auto {
            delay,
            paused: true,
        });
        State {
            step: 0,
            steps,
            auto,
        }
    }

    fn finished(&self) -> bool {
        self.step >= self.steps
    }

    /// When the current step, shown at `since`, is over on its own.
    fn deadline(&self, since: Instant) -> Option<Instant> {
        let auto = self.auto.as_ref().filter(|a| !a.paused)?;
        Some(since + Duration::from_secs_f64(auto.delay))
    }

    fn apply(&mut self, action: Action, holds: impl Fn(usize) -> bool) -> Effect {
        let mut effect = Effect::default();
        match action {
            Action::Next | Action::Timeout => {
                self.step += 1;
                effect.restart_timer = true;
                // Stay paused after a hold too: the timer only runs again
                // once the user says they are ready.
                if !self.finished()
                    && holds(self.step)
                    && let Some(auto) = &mut self.auto
                {
                    auto.paused = true;
                    effect.bell = matches!(action, Action::Timeout);
                }
            }
            Action::Back => {
                self.step = self.step.saturating_sub(1);
                effect.restart_timer = true;
                if let Some(auto) = &mut self.auto {
                    auto.paused = true; // going back means we lost track
                }
            }
            Action::Toggle if holds(self.step) => return self.apply(Action::Next, holds),
            Action::Toggle => {
                if let Some(auto) = &mut self.auto {
                    auto.paused = !auto.paused;
                    effect.restart_timer = true;
                }
            }
            Action::Faster => self.scale_delay(1.0 / SPEED_STEP),
            Action::Slower => self.scale_delay(SPEED_STEP),
            Action::Quit => {}
        }
        effect
    }

    fn scale_delay(&mut self, factor: f64) {
        if let Some(auto) = &mut self.auto {
            auto.delay = (auto.delay * factor).clamp(MIN_DELAY, MAX_DELAY);
        }
    }

    fn help(&self, holds: impl Fn(usize) -> bool) -> String {
        let Some(auto) = &self.auto else {
            return "[Enter/Space/→] next  [Backspace/b/←] back  [q/Esc] quit".to_string();
        };
        let (status, space) = if holds(self.step) {
            ("waiting for you", "continue")
        } else if auto.paused {
            ("paused", "start")
        } else {
            ("running", "pause")
        };
        format!(
            "{status} · {:.2} s per card\n\
             [Space] {space}  [↑/↓] faster/slower  [Enter/→] next  \
             [Backspace/b/←] back  [q/Esc] quit",
            auto.delay
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Next,
    Back,
    Quit,
    /// Pause or resume autostep.
    Toggle,
    Faster,
    Slower,
    /// The delay ran out without a key press.
    Timeout,
}

/// Reads one command per line, for piped input.
fn read_line(stdin: &io::Stdin, input: &mut String) -> io::Result<Action> {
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

/// Waits for a single key press, at most until `deadline`.
fn read_key(autostep: bool, deadline: Option<Instant>) -> io::Result<Action> {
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
        if let Some(deadline) = deadline
            && !event::poll(deadline.saturating_duration_since(Instant::now()))?
        {
            return Ok(Action::Timeout);
        }
        if let Event::Key(key) = event::read()?
            && let Some(action) = key_action(key, autostep)
        {
            return Ok(action);
        }
    }
}

/// What a key does. Unknown keys do nothing instead of advancing by accident.
fn key_action(key: KeyEvent, autostep: bool) -> Option<Action> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    Some(match key.code {
        // Raw mode swallows Ctrl-C / Ctrl-D, so handle them here.
        KeyCode::Char('c' | 'd') if ctrl => Action::Quit,
        KeyCode::Char('q' | 'Q') | KeyCode::Esc => Action::Quit,
        KeyCode::Char('b' | 'B') | KeyCode::Left | KeyCode::Backspace => Action::Back,
        KeyCode::Char(' ') if autostep => Action::Toggle,
        KeyCode::Up if autostep => Action::Faster,
        KeyCode::Down if autostep => Action::Slower,
        KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right => Action::Next,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(steps: usize) -> State {
        State::new(steps, Some(1.0))
    }

    fn paused(s: &State) -> bool {
        s.auto.as_ref().unwrap().paused
    }

    fn delay(s: &State) -> f64 {
        s.auto.as_ref().unwrap().delay
    }

    fn never(_: usize) -> bool {
        false
    }

    #[test]
    fn default_delays() {
        let grid = |rows, cols| grid_delay(Layout { rows, cols });
        let piles = |rows, cols| pile_delay(Layout { rows, cols });
        assert_eq!(grid(3, 4), 1.5);
        assert_eq!(grid(6, 9), 2.3);
        assert_eq!(grid(100, 100), 4.0);
        assert_eq!(piles(2, 2), 0.8);
        assert_eq!(piles(2, 4), 0.9);
    }

    #[test]
    fn parses_only_sensible_delays() {
        assert_eq!(parse_delay("1.2"), Ok(1.2));
        assert_eq!(parse_delay("0.1"), Ok(0.1));
        for bad in ["", "x", "0", "-1", "61", "NaN", "inf"] {
            assert!(parse_delay(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn starts_paused_and_space_toggles() {
        let now = Instant::now();
        let mut s = auto(5);
        assert_eq!(s.deadline(now), None);
        assert!(s.apply(Action::Toggle, never).restart_timer);
        assert_eq!(s.deadline(now), Some(now + Duration::from_secs(1)));
        s.apply(Action::Toggle, never);
        assert_eq!(s.deadline(now), None);
        assert_eq!(s.step, 0);
    }

    #[test]
    fn timeouts_run_to_the_end() {
        let mut s = auto(3);
        s.apply(Action::Toggle, never);
        for _ in 0..3 {
            assert!(!s.finished());
            assert!(s.apply(Action::Timeout, never).restart_timer);
        }
        assert!(s.finished());
    }

    #[test]
    fn holds_stop_the_timer_and_the_next_step_starts_paused() {
        let holds = |step| step == 2;
        let mut s = auto(5);
        s.apply(Action::Toggle, holds);
        assert!(!s.apply(Action::Timeout, holds).bell);
        assert!(s.apply(Action::Timeout, holds).bell);
        assert_eq!((s.step, paused(&s)), (2, true));
        // Space moves on, but only starts the timer when pressed again.
        s.apply(Action::Toggle, holds);
        assert_eq!((s.step, paused(&s)), (3, true));
        s.apply(Action::Toggle, holds);
        assert_eq!((s.step, paused(&s)), (3, false));
    }

    #[test]
    fn space_on_a_final_hold_finishes() {
        let holds = |step| step == 1;
        let mut s = auto(2);
        assert!(!s.apply(Action::Next, holds).bell); // only on a timeout
        s.apply(Action::Toggle, holds);
        assert!(s.finished());
    }

    #[test]
    fn next_keeps_running_and_back_pauses() {
        let mut s = auto(5);
        s.apply(Action::Toggle, never);
        assert!(s.apply(Action::Next, never).restart_timer);
        assert_eq!((s.step, paused(&s)), (1, false));
        s.apply(Action::Back, never);
        assert_eq!((s.step, paused(&s)), (0, true));
        s.apply(Action::Back, never);
        assert_eq!(s.step, 0);
    }

    #[test]
    fn speed_changes_within_limits_and_without_restarting_the_timer() {
        let mut s = auto(5);
        assert!(!s.apply(Action::Slower, never).restart_timer);
        assert!((delay(&s) - 1.1).abs() < 1e-9);
        s.apply(Action::Faster, never);
        assert!((delay(&s) - 1.0).abs() < 1e-9);
        for _ in 0..200 {
            s.apply(Action::Faster, never);
        }
        assert_eq!(delay(&s), MIN_DELAY);
        for _ in 0..200 {
            s.apply(Action::Slower, never);
        }
        assert_eq!(delay(&s), MAX_DELAY);
    }

    #[test]
    fn keys() {
        let key = |code, auto| key_action(KeyEvent::new(code, KeyModifiers::NONE), auto);
        assert_eq!(key(KeyCode::Char(' '), false), Some(Action::Next));
        assert_eq!(key(KeyCode::Char(' '), true), Some(Action::Toggle));
        assert_eq!(key(KeyCode::Up, false), None);
        assert_eq!(key(KeyCode::Up, true), Some(Action::Faster));
        assert_eq!(key(KeyCode::Down, true), Some(Action::Slower));
        assert_eq!(key(KeyCode::Enter, true), Some(Action::Next));
        assert_eq!(key(KeyCode::Backspace, true), Some(Action::Back));
        assert_eq!(key(KeyCode::Char('x'), true), None);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(key_action(ctrl_c, true), Some(Action::Quit));
    }
}
