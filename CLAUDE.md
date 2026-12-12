# zmenu

GUI application launcher (play on `dmenu` and `fzf`).

## Project scope

The full feature list and spec live in [docs/SCOPE.md](docs/SCOPE.md).
Read it before planning or implementing any feature — it is the source of
truth for what's in scope and why. Update it when scope decisions change,
not just when features are added.

## Style guide

[docs/STYLE.md](docs/STYLE.md) holds the *current* UI/style rules
(palette, spacing, typography, etc.) — not yet a formalized guide, but a
description of present state, not a history. Whenever the user gives
style feedback, update "Current rules" in place to match, rather than
only applying it in code. Do **not** append the feedback as a log entry
in STYLE.md itself — record the dated *why* of the change in
[docs/LOGS.md](docs/LOGS.md) instead (see Logs below). STYLE.md describes
what's true now; LOGS.md is where the history of how it got there lives.

## Logs

[docs/LOGS.md](docs/LOGS.md) is a running, dated log of implementation
decisions, bugs chased, and feedback applied — used *alongside* `git log`
(not instead of it) to recover the reasoning behind a change when a
commit message alone doesn't carry it. Append new entries at the bottom
when a piece of work involves non-obvious reasoning worth preserving.
Never let log entries accumulate back into SCOPE.md or STYLE.md — those
two describe current state only.

## Milestones

Planning proceeds by milestone, not an open-ended feature list — see
docs/SCOPE.md §7 for the full breakdown and rationale, and
[docs/TODO.md](docs/TODO.md) for the concrete task checklist per
milestone. Short version: **0.1.0** the whole S2 doc hub (help capture
via Alt-h, multi-doc keying/cycling, hub scrolling — done, see Status
below), **0.2.0** manpage support (done), **0.3.0** autocompletion, **1.0.0**
catch-all for everything else, lower-priority. Each milestone is a
release boundary — working code merged to `main`, not a snapshot of work
in progress. Check docs/SCOPE.md §7 and docs/TODO.md before picking up
new work, to place it under the right milestone (or confirm with the
user if it doesn't obviously belong to one).

## Feedback

[docs/FEEDBACK.md](docs/FEEDBACK.md) collects retrospective review
feedback on a shipped milestone — currently scoped to 0.1.0. It's read
input for later milestone work (e.g. the docstring/README refactor
scheduled under 0.2.0 in docs/TODO.md originates there), not a live spec
— treat docs/SCOPE.md and docs/STYLE.md as authoritative for current
behavior, and docs/FEEDBACK.md as the record of what prompted a change.

## Status

S1 (app-search stage) is implemented in Rust with GTK4 + gtk4-layer-shell —
see `src/main.rs`.

0.1.0's feature work is done, merged to `main`, and released as `v0.1.0`
(tag on `main`; the `release-0.1.0` branch's run through
docs/RELEASE_CHECKLIST.md is complete): cursor-driven Search/Args stage
switch, help capture into the doc hub bound to Alt-h (shrink-to-fit,
capped at the same height as the search list), multi-doc-per-program
support per docs/SCOPE.md §5.5 (docs keyed on `[program, ...args]`,
content-addressed storage in `docs/<md5>.txt` + a JSON index — see
`src/doc_hub.rs`, longest-prefix-match default selection with a red title
when the shown doc doesn't match what's typed, and Ctrl-Shift-Left/Right
cycling), Ctrl-jk/Ctrl-du doc hub scrolling, click/Tab committing a
result to the prompt, and the `--clean-cache` CLI flag (`src/cli.rs`, via
`clap`). A retrospective review of this milestone's docs/code is in
docs/FEEDBACK.md; its docstring/README follow-up was done under 0.2.0.

0.2.0's feature work is done and confirmed (release tracked in
docs/TODO.md): man pages in the doc hub per docs/SCOPE.md §5.6
(`src/man_page.rs` — background fetch on entering Args stage, wrapped to
the hub's width, automatic per-subcommand lookup plus Alt-m to force it),
docs ordered by relevance to the typed args, faster startup (optional
`startup-timing` feature, see `src/timing.rs`), and multi-monitor-aware
prompt centering and panel height (`fit_to_shown_monitor`). Still
outstanding for later milestones: 0.3.0 (the argument-completion list —
explicitly deferred, not forgotten).

A first attempt at the doc hub was built directly on `main`, ran into an
unproductive multi-round bughunt over its height not being capped, and was
reverted wholesale rather than hand-unwound — that's why `main` became a
real git baseline in the first place. The eventual root cause (not a GTK
bug as first suspected, but `vscrollbar_policy(Never)` silently disabling
`min/max-content-height`) is documented in docs/LOGS.md in detail; read
it before touching `doc_scroller`'s configuration again.

## Version control

This repo uses git, with the intent that any feature/bugfix work that goes
sideways can be reverted to a clean prior commit rather than hand-unwound.
Commit at stable checkpoints (e.g., end of a working feature), not
mid-bughunt. Milestone boundaries (docs/SCOPE.md §7) are the primary such
checkpoints — a milestone closes when its last piece is confirmed working,
merged to `main`, and — starting with 0.1.0 — has been through
[docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md) on a
`release-X.Y.Z` branch. Never merge, rebase onto, or otherwise integrate
work the user hasn't confirmed themselves; a multi-step instruction
covering several such actions at once doesn't waive that — treat each
integration step as needing its own go-ahead unless the user explicitly
says otherwise for that specific sequence.
