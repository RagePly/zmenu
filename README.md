# zmenu

A keyboard-driven GUI application launcher for Linux/Wayland. Fuzzy-find anything on your
`PATH` and view inline docs at the prompt instead of dropping to a terminal to remember a flag.

> **Note:** this project is vibe coded — built through AI-assisted pair-programming sessions
> (Claude Code). See [docs/SCOPE.md](docs/SCOPE.md) for the full spec and
> [docs/LOGS.md](docs/LOGS.md) for the running log of design decisions behind it.

*(Screenshot/gif of the doc hub in action goes here — not yet captured.)*

## Features

- Type to fuzzy-filter every executable on your `PATH`.
- View a command's documentation right above the prompt. Man pages load automatically once you
  start typing arguments, including subcommand pages such as `git-commit`.

## Keybindings

| Key | Action |
|---|---|
| *(typing)* | Fuzzy-filter available programs on your system. |
| `Up`/`Down` or `Ctrl-n`/`Ctrl-p` | Move the program selection. (Press `Tab` to select). |
| `Enter` | Launch the program. |
| `Escape` | Quit. |
| `Alt-h` | Run the currently typed command, capture its stdout, save and show it in the doc hub above the prompt. |
| `Alt-m` | Look up the man page for the subcommand typed so far (e.g. `git commit` → `git-commit`). |
| `Ctrl-Shift-Left` / `Ctrl-Shift-Right` | Cycle which doc is shown for the current program. |
| `Ctrl-j` / `Ctrl-k` | Scroll the doc hub by line. |
| `Ctrl-d` / `Ctrl-u` | Scroll the doc hub by page. |

## Install

Prerequisites: a Rust toolchain, and the GTK4 + `gtk4-layer-shell` development libraries (e.g.
on Arch Linux, `pacman -S gtk4 gtk4-layer-shell`; package names vary by distro).

```sh
git clone <this-repo-url>
cd zmenu
cargo install --path .
```

## What works now, and what's next

- **0.1.0 — Launcher** *(done)* — Fuzzy-find and doc hub viewer.
- **0.2.0 — Manpage support** *(done)* — man pages join the doc hub.
- **0.3.0 — Autocompletion** *(planned)* — a shell-style auto-completion of command arguments.

## License

[MIT](LICENSE)
