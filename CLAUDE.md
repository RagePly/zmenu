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
see `src/main.rs` — and is the current git baseline (see below).

A first S2 attempt (cursor-driven Search/Args stage switch, Alt-h
capture-to-doc-hub in `src/doc_hub.rs`) was built and then reverted to get
back to a known-good, committed S1 checkpoint after a doc-hub sizing bug
turned into an unproductive multi-round bughunt. The design decisions from
that attempt are still recorded in docs/STYLE.md's log and docs/SCOPE.md §6
even though the code is gone — reuse them rather than re-deriving when S2
work resumes, but expect the doc-hub sizing approach specifically to need a
different technique than what was tried before (see the two superseded
STYLE.md entries on that).

## Version control

This repo uses git, with the intent that any feature/bugfix work that goes
sideways can be reverted to a clean prior commit rather than hand-unwound.
Commit at stable checkpoints (e.g., end of a working feature), not mid-bughunt.
