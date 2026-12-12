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

Work toward these goals is now planned and sequenced via milestones — see §7 — rather than an
open-ended feature list. Each milestone is a release boundary: working code merged to `main`,
not a snapshot of in-progress work.

## 3. Feature List

- Application fuzzy-finding [done] — S1, on `main`.
- Bash autocompletion [planned, 0.3.0] — arg-completion list, see §6 and §7.
- Manpage rendering [in progress, 0.2.0] — lazy background fetch on S2 entry, width-fitted plain
  text, adaptive per-subcommand lookup (`Alt-m`); see §5.6 and §7.
- Custom output saving [done, 0.1.0] — help capture (bound to `Alt-h`), content-addressed storage
  + JSON index (`src/doc_hub.rs`), multi-doc keying/cycling (§5.5); released as part of `v0.1.0`.
- Doc hub keyboard scrolling (Ctrl-jk/Ctrl-du) [done, 0.1.0] — see §5.3 and §7.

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
│ doc title (the command used)  │  ← e.g. "pacman -Q --help"; red if stale (§5.5)
├───────────────────────────────┤  ← hline, same font size as title/body
│ documentation hub             │  ← rendered man page, or saved --help output
├───────────────────────────────┤
│ > prompt (app name + args)    │
├───────────────────────────────┤
│ argument completions          │  ← bash-style completion for the current arg
└───────────────────────────────┘
```

The doc hub only ever shows content relevant to the command currently in the prompt — it is not a
general-purpose doc browser. See §5.5 for how "relevant" is picked when multiple docs exist for
the same program.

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
| Alt-m | S2 | Adaptive-manpage: force the lookup for whatever subcommand path is typed right now (also triggers automatically once a subcommand word is finished), see §5.6. |
| CTRL-SHIFT-left/CTRL-SHIFT-right | S2 | Cycle which saved doc (man page vs. saved `--help` output, etc.) is shown in the hub. |
| up/down or CTRL-n/CTRL-p | S1/S2 | Move selection within the result list / completion list. |
| Tab/Shift-Tab | S1 | Commit the selected result into the prompt with a trailing space (drops straight into S2) — same as clicking it, not a selection move. |

If any keybindings is missing, think about what emacs would do.

### 5.4 Data & Storage

- Captured help output (bound to `Alt-h`) is persisted to disk so it can be reused as a documentation source. Suggest an
  XDG-compliant path — `$XDG_DATA_HOME/zmenu` (typically `~/.local/share/zmenu`) — rather than the literal
  `~/.local/zmenu` mentioned earlier, to follow the same convention other CLI/GUI tools use for user data.
- Multiple cache entries per program, keyed on the *args prefix* used to capture them, stored
  content-addressed with a JSON index — see §5.5 for the exact scheme. (Man pages are also keyed
  on an args prefix, the subcommand path — see §5.6 — but held in memory only for the running
  session, not persisted to this on-disk store; a fresh `man` lookup is cheap enough not to need
  it, unlike a captured `--help` run.)

### 5.5 Doc Hub: Multiple Docs Per Program

Different subcommands of the same program have different `--help` output (`pacman -S --help` vs.
`pacman -Q --help`), so a single per-program doc isn't enough — the doc hub needs to hold several
docs per program, pick a sensible one by default as you type, and let you cycle through the rest.

**Key derivation.** When help capture (bound to `Alt-h`) runs against a command line, split it on whitespace into tokens
`[program, arg1, arg2, ..., argN]` (`N >= 0`):
- If there are 2+ tokens, the **key** is every token except the last (`[program, arg1, ..., argN-1]`);
  the dropped last token is assumed to be the help invocation itself (`--help`, `-h`, `help`, ...) and
  isn't part of the key.
- If there's only 1 token (just the program, e.g. capturing bare `pacman` with nothing else typed),
  the key is `[program]` — nothing is dropped, since there's no separate "help token" to remove.
- Examples: `pacman -S --help` → key `[pacman, -S]`. `pacman -Q --help` → key `[pacman, -Q]`.
  `pacman --help` → key `[pacman]`.

**Storage.** Not path-based (superseding the nested-directory scheme originally drafted here) —
per later feedback, content is stored under a content-addressed filename and a JSON index maps
programs to their docs:
- `$XDG_DATA_HOME/zmenu/docs/<md5-of-content>.txt` — the captured text, named by the MD5 hash of
  its own bytes. Identical output (e.g. re-capturing the same doc) reuses the same file instead of
  duplicating it.
- `$XDG_DATA_HOME/zmenu/index.json` — `{ "<program>": [{ "command": "...", "key": [...], "content_hash": "..." }, ...] }`.
  `command` is the exact command line captured (for the title, §"Title" below); `key` is the
  derived key above, stored rather than re-derived on lookup; `content_hash` names the file above.
  Capturing the same `(program, key)` again replaces that entry (and its content file target) —
  entries aren't accumulated as duplicates.

**Doc ordering, and which one is shown by default.** All of a program's docs — man pages and
captured `--help` docs alike (§5.6) — are ranked by *one shared relevance ordering* against the
tokens currently typed after the program name. Default-selection and cycling (below) both just
read off this same order rather than each implementing their own notion of "best match"; keeping
that as two independent implementations is exactly what let them silently disagree in practice
(see docs/LOGS.md, 2026-08-10, "cycling ignored args relevance entirely").

The ordering itself:
- A saved key is a **candidate** if it's a prefix of the currently-typed args (token-for-token,
  in order). E.g. typed `pacman -Q abc` → tokens after program are `[-Q, abc]` → key `[-Q]` is a
  candidate, key `[-S]` is not.
- Candidates sort first, ranked by **longest key wins** (most specific match). A man page and a
  captured doc tied at the same key length are tie-broken **in the man page's favor** — it's the
  more authoritative source (§5.6); no tie-break is needed between two docs of the same kind,
  since a program can't have two captured docs or two man pages with an identical key (§5.4/§5.6
  keying replaces rather than duplicates on a repeat capture/fetch).
- Non-candidates (docs for a *different* subcommand of the same program) sort after every
  candidate, ordered alphabetically by key, same man-before-captured tie-break.

**Default selection** is simply the *first* entry in this order:
- If that first entry is actually a candidate, show it.
- If it isn't (no saved doc matches the typed args at all), fall back to whichever doc is
  currently selected by cycling if one is, otherwise still the first entry in this order — never
  the empty-state placeholder unless the program has *zero* saved docs at all (only that case
  shows the "no documentation captured yet" placeholder).
- Re-run this selection every time the typed args change, *or* whenever the set of available docs
  for the program changes with the args unchanged — most notably a man page landing asynchronously
  after a background fetch (§5.6): a selection computed before a more specific doc existed must
  not keep outranking it once that doc exists.

**Title / header.** The doc hub gets a one-line header above the existing scrollable content,
separated by a horizontal rule, same font size as the body (not a bigger "heading" style):
- Text: the exact command line the shown doc was captured with (the first line of its `help.txt`,
  per "Storage" above) — e.g. `pacman -Q --help`.
- Color: normal (matches body text) when the shown doc's key *is* a prefix of the currently-typed
  args (a "live" match). **Red** when it's shown despite not being a prefix match — i.e. the
  fallback case above, such as having only captured `docker build --help` and no `docker --help`,
  then typing `docker image ls`: the `docker build` doc is still shown (better than nothing) but
  flagged red since it doesn't actually apply to what's currently typed.

**Cycling.** `Ctrl-Shift-Left` / `Ctrl-Shift-Right` (already listed in §5.3) step
backward/forward through *all* saved docs for the current program (not just candidates), walking
the exact same relevance ordering default-selection reads its first entry from, above — never a
fixed program-wide order independent of what's typed. So cycling from the default (best) match
reaches the *next-best* match for that same subcommand before it ever reaches a doc for a
completely different one — e.g. typing `git log` and cycling right from `man git-log` reaches
`git log --help` next, not `git add --help`. (A first implementation kept cycling on its own fixed
man-then-alphabetical order instead of this shared one, which is exactly how an unrelated
subcommand's docs could sort ahead of the current one's own less-specific-but-still-relevant
match — see docs/LOGS.md, 2026-08-10.) Manually cycling overrides automatic default-selection
until the typed args change again, at which point automatic selection takes back over.

### 5.6 Man Pages

Man pages slot into the same key/prefix/ordering machinery §5.5 already describes for captured
`--help` docs, rather than being a bolted-on separate panel — a man entry's "key" is an args
prefix exactly like a captured doc's, so §5.5's ordering (default-selection, cycling, staleness/red
title, and the man-wins-a-tie rule) applies to both kinds uniformly with no special-casing. The
most common tie is both empty keys — the plain per-program man page vs. a captured bare `--help`
with no other args — but the rule is the same at any equal key length.

**Fetching.** No man page is looked up until the program it belongs to is actually current in S2
— never eagerly for every binary on `PATH`, and never before S2 is entered. The lookup itself
runs on a background OS thread (`std::thread::spawn`, result handed back to the GTK main loop via
a channel polled on a short local timeout) so the UI never blocks on it, even for a slow first
`man`-database read. Results are cached in memory per `(program, key)` for the running session
only — see §5.4 for why this doesn't join the on-disk store captured docs use.

**Rendering.** Plain text, not the formatted/paginated output a terminal would show: `man <name>`
is run with `MANPAGER=cat` (skip an interactive pager — stdout isn't a tty anyway) and `MANWIDTH`
set to the doc hub's actual current column count, so wrapping matches what the panel can really
display instead of an arbitrary guess. Column count is derived from the doc hub's *actual allocated
width* (not the window-width constant — a static assumption kept overshooting once chrome like
scrollbar reservation and theme padding are in the mix) divided by the monospace font's real
per-glyph advance width, measured by laying out a run of digits through Pango rather than trusting
`PangoFontMetrics`' explicitly-documented-as-approximate character width. That width is kept
fractional (rounding it to whole pixels skews the column count by up to 10%), and two columns are
reserved for the scrollbar. Lines `man` itself doesn't wrap (preformatted examples, tables) can still
exceed the column count and are soft-wrapped by the text view. groff's backspace-based
bold/underline overstrike sequences (emitted even for non-tty output) are stripped to plain
characters before display, the same transformation `col -bx` does.

**Adaptive-manpage.** Many programs split their man page by subcommand rather than having one page
cover everything (`git-commit(1)`, `docker-container-ls(1)`, etc.). The lookup takes the
currently-typed args' leading tokens that don't look like flags (stops at the first token starting
with `-` — that's the subcommand path, e.g. `git commit -m` → `[commit]`), joins them to the
program name with `-` (→ `git-commit`), and looks that up as its own man page keyed on exactly
those leading tokens. It triggers two ways:
- **Automatically**, the moment a subcommand word is finished — i.e. word-delimited by whitespace,
  not still being typed at the cursor. Typing `git commit` doesn't trigger it (the cursor is still
  positioned to extend `commit`); typing the space after it does. This mirrors `stage_for`'s S1/S2
  cursor-position reasoning applied to the trailing args token instead of the program-name
  boundary, specifically so it fires once per completed subcommand rather than once per keystroke
  of one still being written (`comm`, `commi`, `commit` would otherwise each trigger a `man` run).
- **Manually via `Alt-m`**, for whatever subcommand path is typed *right now* regardless of cursor
  position — same as `Alt-h`'s cursor independence — useful to force the lookup without needing to
  retype a trailing space.

Either way, once resolved it's just another entry in the program's doc list — §5.5's shared
ordering already prefers it over a less-specific match for as long as the typed args still start
with that subcommand path, and treats it as any other doc (including red-titling it stale) once
they don't; no separate "manually pinned" state is needed. On a lookup miss (no such
page), `Alt-m` briefly shows a message saying so before falling back to whatever the normal
selection would already be showing (a matching captured doc, a less-specific man page, or the
empty-state placeholder) — pressing it never leaves the hub worse off than before. The automatic
trigger doesn't show a miss message (it's not an explicit request the way `Alt-m` is) — a failed
background lookup is simply cached as `NotFound` and contributes nothing to the doc list.

## 6. Open Questions

- How does the user get back from S2 to S1 (edit the app name after already having typed a space)? Backspace
  past the space, or a dedicated key? Answer (refined 2026-08-09, see docs/LOGS.md): S1 (the fzf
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
- (2026-08-09, §5.5) When no saved doc for the program is a prefix of the currently-typed args, which
  one is shown (red-titled) by default? Answer: prefer an active cycle selection if one exists, else
  the first doc in cycle order.
- (2026-08-09, §5.5) Cycle order for args-keyed docs (man page aside, once that exists)? Answer:
  alphabetical by key. Superseded 2026-08-10 (§5.5 "Cycling"): ordered by relevance to the
  currently-typed args first (prefix candidates, longest first, man-before-captured tie-break),
  alphabetical by key only as the tie-break among docs for a subcommand *not* currently typed.

## 7. Milestones

Planning proceeds by milestone rather than an open-ended feature list (decided 2026-08-09). Each
milestone is a **release boundary**: a point where the code is expected to be solid and working,
not a work-in-progress snapshot — see CLAUDE.md's Version Control section for how that maps onto
the git workflow already in use (feature branch → user confirms it works → merged to `main`).
Merging a milestone's last piece into `main` is what closes it out.

- **0.1.0 — Doc hub, complete.** *(done, released as `v0.1.0`)* Everything built for S2 counted
  toward this milestone, not just its last piece: help capture bound to `Alt-h`,
  content-addressed storage (§5.4), multi-doc keying/default-selection/cycling (§5.5),
  `Ctrl-j`/`Ctrl-k` (line) + `Ctrl-d`/`Ctrl-u` (page) doc hub scrolling (§5.3), click/Tab
  committing a result to the prompt, and the `--clean-cache` CLI flag (§8) that manages this
  milestone's own cache. A post-release review of this milestone lives in docs/FEEDBACK.md; the
  concrete follow-up tasks it produced are tracked in docs/TODO.md.
- **0.2.0 — Manpage support.** *(in progress)* The doc hub's man-page lookup and rendering,
  sorting first in a program's doc cycle, ahead of its args-keyed `--help` captures (§5.5's "man
  page, once implemented, sorts first" rule); lazy background fetch on S2 entry, width-fitted
  plain-text rendering, and adaptive per-subcommand lookup bound to `Alt-m` — see §5.6. Also
  carried a docs/FEEDBACK.md follow-up, now done: refactoring the project's docstrings and
  README.md — see docs/TODO.md for the breakdown.
- **0.3.0 — Autocompletion.** The argument-completion panel below the prompt (§5.2's third S2
  panel, `docs/SCOPE.md`'s original layout), including resolving the bash-completion-reuse open
  question in §6 as part of the work, not before it.
- **1.0.0 — Catch-all.** Everything not scheduled into 0.1.0–0.3.0: the remaining open questions
  in §6 (e.g. `.desktop` entries as a fuzzy-match source), and any other low-priority polish that
  turns up. Deliberately has no fixed scope of its own — it's where leftover, lower-priority
  items land rather than blocking a named milestone on them.

## 8. Command-Line Interface

zmenu itself (not the in-prompt command typing) takes CLI flags, parsed with `clap` (derive API)
for formatted `--help`/`--version`/error output for free rather than hand-rolling it. `--help`
and `--version` are provided by `clap` automatically and, like every other flag in this section,
never launch the GUI — they're handled and the process exits before a `gtk::Application` is ever
constructed.

- `--clean-cache` — deletes all cached documentation (§5.4/§5.5: every content-addressed file
  under `docs/` plus `index.json`) and exits. Not an error if there's nothing to delete.

