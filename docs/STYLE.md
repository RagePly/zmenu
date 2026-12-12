# zmenu — Style Guide

This is not a formalized style guide yet — it's the *current* set of UI/style rules, kept
up to date in place as feedback comes in. At some point this should be consolidated into an
actual style guide (palette, spacing scale, typography rules, etc.) once the look has settled
down. This file describes what's true now, not a history: when the user gives style feedback,
update the relevant rule below directly — do not append a dated entry here. The dated history of
how each rule came to be (feedback given, bugs chased, things tried and superseded) lives in
[docs/LOGS.md](docs/LOGS.md) instead.

## Current rules

- **Theme**: dark, gruvbox-inspired, slightly brown/warm grey — not neutral/cool grey.
  - Base background: `#3c3836`
  - Selected-row background: `#1d2021` (much darker than base)
  - Base text: white (`#ffffff`)
  - Selected-row text: white, **bold**
  - Fuzzy-matched characters: **bold**, light blue (`#87cefa`) — must stay legible against
    both the base and selected row backgrounds.
- **Result list sizing/visibility**: no list at all while the query is empty. Once typing
  starts, the list shrinks/grows to fit however many matches there are (no fixed-height empty
  space). The *visible* window is capped at `MAX_LIST_HEIGHT_PX`, scrolling for the rest — but
  all matches are kept and cyclable regardless of count (no `MAX_RESULTS`-style row cap; see
  docs/LOGS.md, 2026-08-09 "cycle through all matches").
- **Prompt position**: the prompt (entry) must stay fixed on screen regardless of how tall the
  result list above it currently is — the list grows/shrinks without displacing the prompt.
  It must be centered on the monitor the window actually opens on (not the first one listed),
  whatever that monitor's resolution: horizontally by the compositor, vertically from that
  monitor's real height (queried via GDK at runtime), never a hardcoded pixel guess.
- **Panel height on short monitors**: the search list and doc hub (title included) always
  stay at least 5px (`SCREEN_TOP_GAP_PX`) clear of the top edge of the monitor. Where there's less than `MAX_LIST_HEIGHT_PX` above the prompt,
  the cap is lowered to the space available, so a full panel ends right at that gap.
- **Font**: monospace, everywhere (prompt entry and result list).
- **Result list order**: reverse — the closest/best match is the *last* (bottom) row, right
  above the prompt; less relevant matches are further up. Default selection on a fresh query is
  the closest match (bottom row), and the list auto-scrolls to show the bottom by default.
  Consequence: paging through less-relevant results scrolls *up*, not down.
- **Tab commits, doesn't cycle (finalized, supersedes the earlier trial)**: `Tab`/`Shift-Tab` no
  longer move the selection at all — in Search stage they commit the selected result into the
  prompt, exactly like clicking it (same `commit_to_prompt` codepath). `Up`/`Down`/`Ctrl-n`/`Ctrl-p`
  remain the only selection-movement keys. No-op in Args stage (a stale `list_box` selection from
  before the space was typed must never leak into the prompt over typed args).
- **Commit appends a trailing space**: both click and Tab commit with a trailing space after the
  command name (cursor lands past it), so it drops straight into Args stage (the doc hub) instead
  of requiring a separate space keystroke afterward.
- **S1/S2 stage rule (prompt cursor)**: the fzf search list is shown exactly when a character
  typed *right now* would land inside the program-name token — i.e. cursor at or before the
  separating space. Typing the space itself immediately switches to the doc hub (S2); there is
  no "still on the space" grace position. Don't describe/implement this in terms of raw cursor
  offsets — think "would the next typed char be part of the query."
- **Doc hub sizing**: shrinks to fit its content up to `MAX_LIST_HEIGHT_PX`, same as the search
  list — this was the original goal all along; a "static height" phase in between was a
  deliberate simplification while chasing a sizing bug, not a permanent design decision (see
  docs/LOGS.md). Getting there took several attempts — the actual root cause was
  `vscrollbar_policy(Never)` silently disabling GTK's min/max-content-height clamping altogether,
  not GTK/TextView sizing being unreliable in general. `doc_scroller` must keep
  `vscrollbar_policy(Automatic)` for both the cap *and* the shrink-to-fit to work; don't
  "simplify" it back to `Never` to hide the scrollbar without re-reading that docs/LOGS.md entry
  first.
- **Cycling reaches every match, not just the visible ones**: with e.g. 1000 matches, arrow/Tab
  cycling must go through all 1000 before wrapping, even though only `MAX_LIST_HEIGHT_PX`'s
  worth is ever visible at once (scrolling reveals the rest). Selection count and visible-row
  count are two different things — don't reintroduce a cap that conflates them (this is what
  `MAX_RESULTS` did before it was removed).

