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
| `-l`, `--list` | Also print the pickup order as a list of cells |
| `-c`, `--cols <N>` | Force the number of columns |
| `--seed <SEED>` | Reproduce a previous shuffle |
| `--no-color` | Disable colors (`NO_COLOR` is respected too) |

In step mode, use `Enter`/`Space`/`→` for the next card, `Backspace`/`b`/`←` to go back and `q`/`Esc` to quit.

## License

[MIT](LICENSE)
