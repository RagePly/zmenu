# zmenu — Project Scope

> A play on `dmenu` and `fzf`: a GUI application launcher.

This document is the source of truth for what zmenu is and does. Outline
features here before implementation starts — treat it as the spec that
agents (and collaborators) work from.

## 1. Summary

zmenu is for people who want a FAST and USABLE application launcher. It uses fuzzy-finding to
help you autocomplete application names and will also allow you to intuitively supply
command line arguments with documentation visable at the prompt.

## 2. Goals / Non-Goals

**Goals**

- Fast/Snappy - running in a modern linux desktop environment, it should be as fast as any other lightweight application launcher.
- Useful - documentation and autocompletion should make it easier to instantly know what do write.
- Better - this flow should be better than launching applications from the terminal

## 3. Feature List

- Application fuzzy-finding [planned]
- Bash autocompletion [planned]
- Manpage rendering [planned]
- Custom output saving [planned]

## 4. Platform & Tech Constraints

- Linux Wayland (primary target). X11 is best-effort via XWayland: GTK4 runs fine under it, but
  `gtk4-layer-shell` has no effect there, so the window falls back to a plain centered/override-redirect
  window instead of a true compositor-level overlay.
- Built in Rust.
- **GUI framework: GTK4 (`gtk4-rs`) + `gtk4-layer-shell`.**
  - The borderless, centered, always-on-top prompt is exactly what `wlr-layer-shell` is for — `gtk4-layer-shell`
    wraps it with a couple of function calls, no custom Wayland protocol code needed.
  - The doc hub needs real rich-text rendering with scrolling (man pages, `--help` output) — `GtkTextView` +
    Pango give that for free, including monospace runs, wrapping, and scroll position control for the
    Ctrl-[jk]/Ctrl-[ud] bindings.
  - Comparable Rust launchers already validate this stack in production (e.g. `anyrun` uses
    `gtk4-layer-shell` for the same "centered borderless overlay" shape), so the integration risk is known.
  - Alternative considered: `iced` + the community `iced_layershell` crate — more idiomatic pure-Rust, no
    GTK/Pango/GLib dependency chain, smaller closure. Passed over for now because rich man-page text
    rendering would be substantially more manual work, and `iced_layershell` is less battle-tested than
    `gtk4-layer-shell`. Worth revisiting if GTK's dependency footprint or startup weight becomes a real problem.
- Packages as a Rust crate (binary).

## 5. UX / Interaction Notes

### 5.1 States

| State | Entered via | Description |
|---|---|---|
| S0 — Hidden | app not running / dismissed | No window shown. |
| S1 — App search | zmenu invoked | Fuzzy-find over binaries on `PATH`. |
| S2 — Arg entry | space typed after app name in S1 | Argument autocomplete + documentation hub. |

Transitions:
- S0 → S1: zmenu is launched (e.g. bound to a hotkey).
- S1 → S2: user types a single space immediately after a matched application name.
- S2 → S1: *unresolved — see Open Questions.*
- S1/S2 → exec & S0: Enter runs `<command> [args...]` and the window closes.
- S1/S2 → S0: Esc cancels and closes the window, no command run.

### 5.2 Layout

**S1 — App search**

```
┌───────────────────────────────┐
│ result list (10–20 matches)   │  ← fuzzy-matched PATH binaries
├───────────────────────────────┤
│ > prompt (app name)           │  ← auto-focused on show
└───────────────────────────────┘
```

**S2 — Arg entry**

```
┌───────────────────────────────┐
│ documentation hub             │  ← rendered man page, or saved --help output
├───────────────────────────────┤
│ > prompt (app name + args)    │
├───────────────────────────────┤
│ argument completions          │  ← bash-style completion for the current arg
└───────────────────────────────┘
```

The doc hub only ever shows content relevant to the command currently in the prompt — it is not a
general-purpose doc browser.

### 5.3 Keybindings

| Key | Stage | Action |
|---|---|---|
| *(typing)* | S1 | Filter result list via fuzzy match. |
| *(typing)* | S2 | Filter argument completions for the current word. |
| Space | S1 | Commit the selected/typed app name, enter S2. |
| Enter | S1/S2 | Execute `<command> [args...]`, close window. |
| Esc | S1/S2 | Cancel, close window. |
| Ctrl-j / Ctrl-k | S2 | Scroll documentation hub down/up one line. |
| Ctrl-d / Ctrl-u | S2 | Scroll documentation hub down/up one page. |
| Alt-h | S2 | Run `<command> --help` (or as typed), capture stdout, save it, render it in the doc hub. |
| CTRL-SHIFT-left/CTRL-SHIFT-right | S2 | Cycle which saved doc (man page vs. saved `--help` output, etc.) is shown in the hub. |
| up/down or CTRL-n/CTRL-p or TAB/SHIFT-TAB| S1/S2 | Move selection within the result list / completion list. |

If any keybindings is missing, think about what emacs would do.

### 5.4 Data & Storage

- `Alt-h` captured output is persisted to disk so it can be reused as a documentation source. Suggest an
  XDG-compliant path — `$XDG_DATA_HOME/zmenu` (typically `~/.local/share/zmenu`) — rather than the literal
  `~/.local/zmenu` mentioned earlier, to follow the same convention other CLI/GUI tools use for user data.
- One cache entry per command (at least: man page text if found, plus zero or more saved `--help` captures).

## 6. Open Questions

- How does the user get back from S2 to S1 (edit the app name after already having typed a space)? Backspace
  past the space, or a dedicated key? Answer (refined 2026-08-09, see docs/STYLE.md): S1 (the fzf
  list) is shown exactly when a character typed right now would become part of the search query —
  i.e. the cursor is inside the program-name token, at or before the separating space, not past it.
  Typing the space itself immediately flips to S2.
- How is the result list (S1) / completion list (S2) navigated and selected — arrow keys, Ctrl-n/p, Tab? Doc
  currently only specifies hub-scrolling keys, not list navigation. Answer: See Keybindings. Provide a few defaults.
- What key cycles between multiple saved docs in the hub (5.3, "cycle what documentation")? Answer: all docs are on a list, first index is man-page (if it exists).
- Bash-completion reuse: shell out to the real `bash-completion` machinery, or reimplement a subset in Rust?
  Affects the dependency list and how faithfully arg completion matches real bash behavior. Answer: The choice should make the application USEFULL and SNAPPY. Emulating bash-completion exactly is not a goal.
    But if bash-completion would show me a list of arguments, then so should zmenu.
- Fuzzy-match scope: `PATH` binaries only, or also `.desktop` entries (for GUI apps with names that differ
  from their binary)? Answer: my current setup does not use .desktop. Leave this as a future goal.
- X11 fallback: is best-effort XWayland behavior (see §4) acceptable, or should X11 be dropped to a non-goal? Answer: X11 can be dropped.

