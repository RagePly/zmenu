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

## Status

S1 (app-search stage) is implemented in Rust with GTK4 + gtk4-layer-shell —
see `src/main.rs`. Committed on `main` as the known-good baseline to fall
back to if a feature branch goes sideways (see below).

S2 (arg-entry stage) is being built on branch `s2` — that branch is the
umbrella for *all* of S2 per docs/SCOPE.md §5.1, not just one feature off
it, so keep building S2 work there rather than spinning up narrower
per-feature branches. Done so far: the cursor-driven Search/Args stage
switch, and Alt-h capture-to-doc-hub (confirmed working, including the doc
hub shrinking to fit its content up to the same height cap as the search
list). Still outstanding within S2's scope: man-page lookup as the hub's
default/first doc, cycling between multiple saved docs, Ctrl-jk/Ctrl-du hub
scrolling, and the argument-completion list (this last one was explicitly
deferred, not forgotten — see docs/SCOPE.md).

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
Commit at stable checkpoints (e.g., end of a working feature), not mid-bughunt.
