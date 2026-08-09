# zmenu

A fast, keyboard-driven GUI application launcher for Linux/Wayland — a play on `dmenu` and
`fzf`. Fuzzy-find anything on your `PATH` and launch it, with inline argument help (captured
`--help` output today, man pages coming in 0.2.0) shown right at the prompt instead of making
you drop to a terminal to remember a flag.

> **Note:** this project is vibe coded — built through AI-assisted pair-programming sessions
> (Claude Code). See [docs/SCOPE.md](docs/SCOPE.md) and [docs/STYLE.md](docs/STYLE.md) for the
> full spec and the running log of design decisions behind it.

## Install

Prerequisites: a Rust toolchain, and the GTK4 + `gtk4-layer-shell` development libraries (e.g.
on Arch Linux, `pacman -S gtk4 gtk4-layer-shell`; package names vary by distro).

```sh
git clone <this-repo-url>
cd zmenu
cargo install --path .
```

## Milestones

Development is planned by milestone rather than an open-ended feature list — see
[docs/SCOPE.md §7](docs/SCOPE.md) for the full breakdown. Status here is kept current before
each release:

- **0.1.0 — Doc hub** *(in progress)* — fuzzy-find + launch, argument help via captured
  `--help` output, cached and cyclable per program.
- **0.2.0 — Manpage support** *(planned)* — man pages in the doc hub.
- **0.3.0 — Autocompletion** *(planned)* — shell-style argument completion.

## License

[MIT](LICENSE)
