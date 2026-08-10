# zmenu

A keyboard-driven GUI application launcher for Linux/Wayland. Fuzzy-find anything on your
`PATH`, and — the thing that sets it apart from rofi/wofi/fuzzel/tofi — see that program's
argument help inline at the prompt instead of dropping to a terminal to remember a flag. Type
the program name, hit space, and its captured `--help` output (man pages coming in 0.2.0) shows
up right there in a scrollable doc panel above the prompt.

Why not just use rofi or wofi? They're mature, fast app launchers, but none of them help you
past the launch step — once you've picked a program, you're on your own for its arguments. That
gap is what zmenu is built around.

> **Note:** this project is vibe coded — built through AI-assisted pair-programming sessions
> (Claude Code). See [docs/SCOPE.md](docs/SCOPE.md) and [docs/STYLE.md](docs/STYLE.md) for the
> full spec and the running log of design decisions behind it.

*(Screenshot/gif of the doc hub in action goes here — not yet captured.)*

## How it works today

- Type to fuzzy-filter every executable on your `PATH`.
- Press `Space` (or `Tab`/click a result) to commit a program name and move into its argument
  view.
- Press `Alt-h` to run whatever's currently typed (e.g. `git --help`) and capture its stdout —
  this runs the command directly (no shell, so no globbing/pipes/quoting), on demand, only for
  what you actually type. zmenu doesn't scan or pre-run anything on `PATH` at startup. There's
  no timeout or sandboxing yet, so this is only as safe as the command you type — treat `Alt-h`
  like running that command yourself.
- Captures are cached to disk (content-addressed, deduplicated) and keyed per program *and* per
  argument prefix, so `docker build --help` and `docker push --help` are kept and shown
  separately. `Ctrl-Shift-Left`/`Ctrl-Shift-Right` cycle between saved docs for a program;
  `Ctrl-j`/`Ctrl-k`/`Ctrl-d`/`Ctrl-u` scroll the doc panel by line/page.
- Press `Enter` to launch, `Escape` to quit.

## Keybindings

| Key | Action |
|---|---|
| *(typing)* | Fuzzy-filter the result list; once past the program name, re-selects the best-matching saved doc instead (argument completion itself is planned for 0.3.0). |
| `Space` | Commit the selected/typed program name, move into its argument view. |
| `Tab` / `Shift-Tab` / click | Commit the selected result into the prompt, same as `Space`. |
| `Up`/`Down` or `Ctrl-n`/`Ctrl-p` | Move the selection. |
| `Enter` | Launch `<command> [args...]` and close. |
| `Escape` | Quit without launching. |
| `Alt-h` | Run the currently typed command, capture its stdout, save and show it in the doc hub. |
| `Ctrl-Shift-Left` / `Ctrl-Shift-Right` | Cycle which saved doc is shown for the current program. |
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

The doc hub described above — fuzzy-find, launch, and captured-`--help` argument docs with
multi-doc keying and cycling — is done and released as `v0.1.0`. Development continues by
milestone (see [docs/SCOPE.md §7](docs/SCOPE.md) for the full breakdown):

- **0.2.0 — Manpage support** *(next up)* — man pages join the doc hub, sorting ahead of
  captured `--help` output for the same program.
- **0.3.0 — Autocompletion** — a shell-style argument-completion panel below the prompt.

## License

[MIT](LICENSE)
