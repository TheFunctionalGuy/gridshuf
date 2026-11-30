# gridshuf

Shuffle a physical deck of cards by dealing it into a grid and picking it up in a random order.

## Install

```sh
cargo install --path .
```

## Usage

```sh
gridshuf 10 --seed 42
```

```
10 cards → 3 × 4 grid, last 2 cells empty   (seed 42)

1. Deal face down, row by row: A1, A2, … C2
2. Pick up in the numbered order, each card on top of the pile.

    1    2    3    4
  ┌────┬────┬────┬────┐
A │ 10 │  5 │  4 │  3 │
  ├────┼────┼────┼────┤
B │  9 │  6 │  2 │  8 │
  ├────┼────┼────┼────┤
C │  1 │  7 │    │    │
  └────┴────┴────┴────┘
```

| Option | Description |
|---|---|
| `-s`, `--step` | Walk through the pickup one card at a time |
| `--autostep[=SECONDS]` | Like `--step`, but advance on a timer (see below) |
| `-l`, `--list` | Also print the pickup order as a list of cells |
| `-c`, `--cols <N>` | Force the number of columns (with `--piles`: of the grid of piles) |
| `-p`, `--piles <N>` | Use at most N piles instead of one spot per card (see below) |
| `--seed <SEED>` | Reproduce a previous shuffle |
| `--no-color` | Disable colors (`NO_COLOR` is respected too) |

In step mode, use `Enter`/`Space`/`→` for the next card, `Backspace`/`b`/`←` to go back and `q`/`Esc` to quit.

## Hands free: autostep

`--autostep` walks through the steps on a timer, so you don't have to press a
key for every card. The delay depends on the size of the grid; set your own
with e.g. `--autostep=1.5` (the `=` is required).

| Key | Action |
|---|---|
| `Space` | Start / pause |
| `↑` / `↓` | Faster / slower |
| `Enter` / `→` | Next card right away |
| `Backspace` / `b` / `←` | Go back and pause |
| `q` / `Esc` | Quit |

It starts paused. With `--piles` it also stops (and rings the bell) whenever the
piles need stacking; `Space` continues to the next pass, which starts paused
again. The speed you ended up with is printed at the end.

## Less table space: piles

No room for a full grid? `--piles` deals into a few piles over several passes
instead. The deck ends up in **exactly the same order** as the grid shuffle
with the same seed.

```sh
gridshuf 52 --piles 4 --seed 42
```

```
52 cards → 4 piles (2 × 2 grid), 3 passes   (seed 42)

Lay out the piles like this:

  ┌───┬───┐
  │ A │ B │
  ├───┼───┤
  │ C │ D │
  └───┴───┘

Hold the deck face down. In each pass:
1. Deal from the top, one card at a time, face down onto the pile shown.
2. Stack the piles A on B on C on D (A on top) and use the stack as the deck again.

Pass 1/3
   1  B D A C  A D D C  A D A A  A B C C
  17  D A B D  C A A D  C B B C  B B A C
  33  C D C D  D B B B  D A A D  C C D A
  49  B B C B
  check: A 13 · B 13 · C 13 · D 13
…
```

With `k` piles you need the smallest number of passes `p` with `k^p ≥ cards`.
For 52 cards that is 6 passes with 2 piles, 4 with 3, 3 with 4 to 7, and 2 with 8
or more. If fewer piles need the same number of passes, only those are used.
The `check` line tells you how many cards each pile should hold, so you can
catch a misdeal before you stack the piles. `--step` works here too.

The piles lie in a grid as well. Its shape doesn't affect the result, so use
whatever fits your table: `--cols 8` puts 8 piles in a single row.

## License

[MIT](LICENSE)
