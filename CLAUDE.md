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

S2 (cursor-driven Search/Args stage switch, Alt-h capture-to-doc-hub) is
being built on branch `s2/doc-hub-alt-h`. A first attempt on this feature
was built directly on `main`, ran into an unproductive multi-round bughunt
over the doc hub's height not being capped, and was reverted wholesale to
get back to the S1 checkpoint rather than keep hand-unwinding it — that's
why `main` was made a real git baseline. The root cause was eventually
found (confirmed upstream GTK bug, `GtkScrolledWindow`'s
`propagate-natural-height`/`max-content-height` doesn't work with a
`GtkTextView` child — see docs/STYLE.md's log for the citation) and this
branch's implementation works around it by measuring and capping the doc
hub's height manually instead of relying on that mechanism. Not yet
confirmed working against a running build — see docs/STYLE.md's latest log
entry.

## Version control

This repo uses git, with the intent that any feature/bugfix work that goes
sideways can be reverted to a clean prior commit rather than hand-unwound.
Commit at stable checkpoints (e.g., end of a working feature), not mid-bughunt.
