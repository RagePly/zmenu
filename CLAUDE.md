# zmenu

GUI application launcher (play on `dmenu` and `fzf`).

## Project scope

The full feature list and spec live in [docs/SCOPE.md](docs/SCOPE.md).
Read it before planning or implementing any feature — it is the source of
truth for what's in scope and why. Update it when scope decisions change,
not just when features are added.

## Style guide

[docs/STYLE.md](docs/STYLE.md) is a running log of UI/style feedback — not
yet a formalized guide. Whenever the user gives style feedback (colors,
spacing, typography, etc.), append it to that document's Log section and
update "Current rules" to match, rather than only applying it in code.

## Milestones

Planning proceeds by milestone, not an open-ended feature list — see
docs/SCOPE.md §7 for the full breakdown and rationale. Short version:
**0.1.0** the whole S2 doc hub (Alt-h capture, multi-doc keying/cycling,
hub scrolling — done, see Status below), **0.2.0** manpage support,
**0.3.0** autocompletion, **1.0.0** catch-all for everything else,
lower-priority. Each milestone is a release boundary — working code merged
to `main`, not a snapshot of work in progress. Check docs/SCOPE.md §7
before picking up new work, to place it under the right milestone (or
confirm with the user if it doesn't obviously belong to one).

## Status

S1 (app-search stage) is implemented in Rust with GTK4 + gtk4-layer-shell —
see `src/main.rs`. Committed on `main` as the known-good baseline to fall
back to if a feature branch goes sideways (see Version Control below).

0.1.0 is done on branch `s2`, not yet merged to `main`: cursor-driven
Search/Args stage switch, Alt-h capture-to-doc-hub (shrink-to-fit, capped
at the same height as the search list), multi-doc-per-program support per
docs/SCOPE.md §5.5 (docs keyed on `[program, ...args]`, content-addressed
storage in `docs/<md5>.txt` + a JSON index — see `src/doc_hub.rs`,
longest-prefix-match default selection with a red title when the shown doc
doesn't match what's typed, and Ctrl-Shift-Left/Right cycling), and
Ctrl-jk/Ctrl-du doc hub scrolling. All of it — not just the scrolling —
counts toward 0.1.0; merging `s2` into `main` is what closes the milestone
out. Still outstanding: 0.2.0 (man-page lookup as the hub's first doc),
0.3.0 (the argument-completion list — explicitly deferred, not forgotten).

A first attempt at the doc hub was built directly on `main`, ran into an
unproductive multi-round bughunt over its height not being capped, and was
reverted wholesale rather than hand-unwound — that's why `main` became a
real git baseline in the first place. The eventual root cause (not a GTK
bug as first suspected, but `vscrollbar_policy(Never)` silently disabling
`min/max-content-height`) is documented in docs/STYLE.md's log in detail;
read it before touching `doc_scroller`'s configuration again.

## Version control

This repo uses git, with the intent that any feature/bugfix work that goes
sideways can be reverted to a clean prior commit rather than hand-unwound.
Commit at stable checkpoints (e.g., end of a working feature), not
mid-bughunt. Milestone boundaries (docs/SCOPE.md §7) are the primary such
checkpoints — a milestone closes when its last piece is confirmed working
and merged to `main`.
