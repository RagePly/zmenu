# zmenu — Style Guide (running log)

This is not a formalized style guide yet — it's a running log of style/UI feedback as it's
given, so it doesn't get lost between sessions. At some point this should be consolidated
into an actual style guide (palette, spacing scale, typography rules, etc.) once the look has
settled down. Until then: append new feedback under "Log", newest at the bottom, keep entries
short and dated. When something below gets superseded, don't delete it — just note the
supersession so the history stays legible.

## Current rules (derived from the log below)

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
  all matches are kept and cyclable regardless of count (no `MAX_RESULTS`-style row cap; see Log,
  2026-08-09 "cycle through all matches").
- **Prompt position**: the prompt (entry) must stay fixed on screen regardless of how tall the
  result list above it currently is — the list grows/shrinks without displacing the prompt.
  Position must be computed from the actual monitor size (queried via GDK at runtime), not a
  hardcoded pixel guess — a fixed guess broke on at least one high-DPI screen. (User has since
  hand-tuned the exact margin values in `src/main.rs`; the "query real monitor size, don't
  hardcode" principle still stands.)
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
  deliberate simplification while chasing a sizing bug, not a permanent design decision (see the
  Log). Getting there took several attempts — the actual root cause was
  `vscrollbar_policy(Never)` silently disabling GTK's min/max-content-height clamping altogether,
  not GTK/TextView sizing being unreliable in general. `doc_scroller` must keep
  `vscrollbar_policy(Automatic)` for both the cap *and* the shrink-to-fit to work; don't
  "simplify" it back to `Never` to hide the scrollbar without re-reading that Log entry first.
- **Cycling reaches every match, not just the visible ones**: with e.g. 1000 matches, arrow/Tab
  cycling must go through all 1000 before wrapping, even though only `MAX_LIST_HEIGHT_PX`'s
  worth is ever visible at once (scrolling reveals the rest). Selection count and visible-row
  count are two different things — don't reintroduce a cap that conflates them (this is what
  `MAX_RESULTS` did before it was removed).

## Log

- **2026-08-09** — Initial dark theme pass, in response to the first color scheme (GNOME-blue
  selection highlight) making the blue fuzzy-match characters unreadable on a blue selected
  background. Feedback: switch to a dark grey background with a slight brown tint (gruvbox
  style), white font, selected rows get bold text and a much darker background than
  unselected rows, and fuzzy-matched characters should be bold light blue. Implemented in
  `src/main.rs` via a GTK CSS stylesheet (see "Current rules" above for the exact values used).

- **2026-08-09** — Scroll-follow feedback confirmed fine as implemented (2-row margin, wraps
  cleanly). New feedback: don't show any list before the user has typed something; once typing,
  the list should shrink/grow to fit the actual number of matches rather than reserving a fixed
  block of space; and the prompt itself must not move on screen as the list resizes.
  Implemented in `src/main.rs`: the layer-shell window is now anchored to the bottom edge (fixed
  `WINDOW_BOTTOM_MARGIN_PX` from the screen edge) instead of only being centered, so the window
  grows/shrinks from the top and the prompt at the bottom stays put; the `ScrolledWindow` uses
  `propagate_natural_height` with a `MAX_LIST_HEIGHT_PX` cap so it sizes to the match count; and
  it's hidden entirely (and the fuzzy match is skipped) when the query is empty.

- **2026-08-09** — The fixed `WINDOW_BOTTOM_MARGIN_PX` guess (300px) from the previous entry put
  the prompt in the lower-right corner on a high-DPI screen instead of centered. Feedback: query
  the actual screen dimensions and center on whatever screen the app runs on, rather than
  guessing a constant. Implemented in `src/main.rs`: the window is now anchored to the
  bottom-left corner (not just the bottom edge), with both margins computed at startup from
  `gdk::Display::monitors()` — `margin_left` centers the fixed-width window horizontally against
  the real monitor width, and `margin_bottom` centers the window's *largest* possible height
  (list fully expanded, `MAX_LIST_HEIGHT_PX` + an entry-height estimate) against the real monitor
  height, so the prompt lands centered on any screen and still doesn't move as the list resizes.
  Falls back to a 1920×1080 guess (`FALLBACK_MONITOR_SIZE_PX`) only if no monitor can be queried.

- **2026-08-09** — Prompt positioning: user hand-fixed the exact placement themselves in
  `src/main.rs` (this session didn't touch that code) and considers it resolved for now. They
  flagged a heads-up: they expect this positioning approach may need rework once S2 (the
  arg-entry stage, which adds a doc-hub panel *below* the prompt per docs/SCOPE.md §5.2) is
  implemented, since a widget appearing below the prompt is a new wrinkle for a layout that
  currently only accounts for the list growing *above* it. Worth revisiting at that point rather
  than assuming the current anchoring scheme just extends cleanly.

  Separately, new feedback applied this round: monospace font throughout; result list order
  reversed (closest match at the bottom, nearest the prompt, least relevant scrolled furthest
  up); and a trial remap of `Tab` to move the selection up instead of down. Implemented in
  `src/main.rs`: `font-family: monospace` added to the `window`/`entry`/`list row` CSS rules;
  `refilter` now appends rows in reverse (`top.iter().rev()`), defaults selection to the last
  (bottom) row, and scrolls to the bottom via `glib::idle_add_local_once` (deferred so it runs
  after GTK lays out the new rows and `vadjustment().upper()` is accurate); the key handler
  splits `Tab` out from the `Down` case into its own arm mapped to `-1` (up), leaving
  `Up`/`Shift-Tab`/`Ctrl-n`/`Ctrl-p` untouched.

- **2026-08-09** — Confirmed happy with the Tab/Shift-Tab pairing (Tab up, Shift-Tab down,
  opposite of Up/Down). New feedback: a stray gap appears between the prompt and the selected
  item specifically when the list has exactly one match, and disappears with two or more.
  Best-effort diagnosis (not verified by running the app — see feedback_dont_run_app in agent
  memory): GTK's `GtkScrolledWindow` reserves the scrollbar's own minimum size as part of its
  minimum height even under `propagate_natural_height`/`min_content_height(0)`, and even though
  nothing is ever drawn there (overlay scrolling). That floor sits above a single row's natural
  height but below two rows', matching the reported threshold. Fix applied in `src/main.rs`:
  set both scrollbar policies on the `ScrolledWindow` to `PolicyType::Never` — scrolling still
  works (it's entirely adjustment-driven via `scroll_to_index`/keyboard, never a visible bar), but
  the scrollbar's minimum-size contribution should no longer apply. Needs confirmation from the
  user that this actually fixed it, since the root cause wasn't directly observed.

- **2026-08-09** — S2 (doc hub / Alt-h capture) implemented, gated on a cursor-position stage
  rule (`stage_for` in `src/main.rs`) that got the boundary wrong: it treated the cursor sitting
  immediately *after* the separating space as still "S1", requiring one more keystroke into the
  args before flipping to the doc hub. Feedback: don't reason about it as a cursor offset at
  all — the intuitive rule is "the fzf list shows only when a character typed right now would be
  part of the search query." Fixed in `src/main.rs` by tightening the boundary from `cursor <=
  space_char_idx + 1` to `cursor <= space_char_idx`, so typing the space itself now immediately
  flips to the doc hub instead of one keystroke later. Also corrected the stale open-question
  answer in docs/SCOPE.md §6 that had originally specified the wrong (off-by-one) boundary.
  (A follow-up defensive change deferring the `changed`-signal stage check to idle, made while
  chasing a report that turned out to be the user running a stale build, was reverted — the
  synchronous version was never actually broken.)

- **2026-08-09** — Doc hub feedback: it needs to be scrollable with the window height capped
  (previously it could grow unbounded for long captured `--help` output — `propagate_natural_height`
  doesn't reliably cap a wrapping `TextView`'s natural height, unlike the simple single-line-label
  search list it was copied from), and it must show the top of the document initially, not
  wherever a stale scroll position or GTK's scroll-to-cursor behavior leaves it. Fixed in
  `src/main.rs`: `doc_scroller` now uses a fixed `min_content_height == max_content_height ==
  MAX_LIST_HEIGHT_PX` (no `propagate_natural_height`) instead of shrink-to-fit, sidestepping that
  negotiation entirely — unlike the search list, the doc hub is always this height when shown, not
  sized to content. New `set_doc_content` helper centralizes loading text into the hub: it resets
  the buffer's insertion mark to the start (so TextView's own scroll-to-cursor lands at the top,
  not wherever `set_text` left the mark) and resets the scroll adjustment to 0 as a backstop.

  **Superseded same day, see next entry** — this diagnosis/fix didn't work; dropping
  `propagate_natural_height` also disabled `max_content_height` (per its own docs, that property
  is only honored when `propagate_natural_height` is true), so the cap was removed entirely
  rather than fixed, and the window grew even further off-screen.

- **2026-08-09** — Doc hub still not capped after the previous fix — user reported the height
  still didn't match the fzf list's cap, nothing was scrollable, and only the *bottom* of the
  help output was visible with the rest off-screen. Root cause: `GtkTextView` is a
  height-for-width widget, and it never had an explicit width to wrap against (no `hexpand`, no
  `width_request`) — so its natural-height measurement was likely running against a
  collapsed/unconstrained width, wrapping every word onto its own line and producing a wildly
  oversized natural height. That, not the cap mechanism, was the actual bug; removing
  `propagate_natural_height` in the previous entry addressed the wrong layer and made it worse
  by disabling `max_content_height` too (see supersession note above). Fixed in `src/main.rs`:
  `doc_view` now has `hexpand(true)` and `width_request(WINDOW_WIDTH_PX)` so wrapping is computed
  against the real fixed prompt width from the start; `doc_scroller` is back to
  `propagate_natural_height(true)` + `min_content_height(0)` + `max_content_height(MAX_LIST_HEIGHT_PX)`,
  i.e. configured identically to the search list's `scroller` (same cap, same shrink-to-fit
  behavior, same no-visible-scrollbar policy) rather than a bespoke fixed-height variant.

  **Superseded, see next entry** — still didn't work. Turns out `propagate-natural-height` +
  `max-content-height` genuinely doesn't work with a `GtkTextView` child; this is a confirmed
  upstream GTK bug, not a config mistake:
  [gitlab.gnome.org/GNOME/gtk/-/issues/3515](https://gitlab.gnome.org/GNOME/gtk/-/issues/3515).
  All three attempts above were chasing a mechanism that was never going to work for this child
  type, which is also why the search list (plain, non-wrapping `Label` rows — unaffected by the
  bug) was fine with the exact same properties the whole time.

- **2026-08-09** — Rebuilt S2 (doc hub + Alt-h) from scratch on branch `s2/doc-hub-alt-h` off the
  committed S1 baseline, now that the real root cause above is confirmed. `src/main.rs`'s
  `set_doc_content` no longer uses `propagate-natural-height`/`max-content-height` on
  `doc_scroller` at all — instead it calls `doc_view.measure(Orientation::Vertical,
  WINDOW_WIDTH_PX)` to get the buffer's natural height at the fixed prompt width, clamps it to
  `MAX_LIST_HEIGHT_PX` itself, and sets that as `doc_scroller`'s `size_request` directly,
  sidestepping the buggy negotiation path entirely. `doc_view` keeps `hexpand(true)` +
  `width_request(WINDOW_WIDTH_PX)` from the previous attempt (harmless, and gives `measure()` a
  consistent width to agree with). Not yet confirmed by the user against a running build.

  **Superseded same day, see next entry** — still grew past the screen for large text. The
  manual `measure()` call apparently doesn't produce a reliable/small-enough number either
  (or something further up the tree still isn't respecting the resulting `size_request`) —
  another symptom of the same underlying GTK/TextView sizing unreliability, not a one-off
  mistake this time.

- **2026-08-09** — Feedback: stop trying to make the doc hub dynamic/shrink-to-fit at all —
  "just give it a static height, no dynamics." This changes the design, not just the
  implementation: the doc hub is no longer sized to its content in any way, at any point.
  Implemented in `src/main.rs`: `doc_scroller` gets a plain `height_request(MAX_LIST_HEIGHT_PX)`
  set once at construction in `build_ui` and never touched again; `set_doc_content` no longer
  measures or resizes anything — it only sets the text, resets the cursor mark, and resets the
  scroll position. Short output now leaves blank space below it in the hub instead of shrinking
  the panel, which is the explicit tradeoff of "static, not dynamic."

  **Superseded same day, see next entry** — still grew past the cap for long content; short
  content correctly sat at the floor. That split (floor respected, ceiling not) was the clue
  that finally pinned down the actual bug — see next entry.

- **2026-08-09 (root cause found)** — Read GTK's own `gtk_scrolled_window_measure()` source
  ([gtkscrolledwindow.c](https://github.com/GNOME/gtk/blob/main/gtk/gtkscrolledwindow.c)) after
  the user asked to actually look up the widget's documentation instead of guessing again. Found
  it: `need_child_size = propagate_natural_height || vscrollbar_policy == GTK_POLICY_NEVER`, and
  when the vertical policy is `Never`, the ScrolledWindow sizes to fit **all** of the child's
  content unconditionally — `min/max-content-height` is only honored in the `else` branch, i.e.
  only when the policy allows an actual scrollbar. `doc_scroller` had
  `vscrollbar_policy(PolicyType::Never)`, carried over from the search list's `scroller` (where
  `Never` is fine, because that list's *content* is separately capped to `MAX_RESULTS` rows in
  `refilter`, so it never had enough content to expose this). The doc hub has no such content
  cap — it shows arbitrarily long captured `--help` output — so `Never` let it grow unbounded.
  This is the real explanation for every previous doc-hub sizing attempt in this log: all of them
  were trying to get `min/max-content-height` to apply while the policy setting silently disabled
  that code path. Fixed in `src/main.rs`: `doc_scroller`'s `vscrollbar_policy` is now `Automatic`
  (not `Never`), with `min_content_height(MAX_LIST_HEIGHT_PX)` == `max_content_height` for a
  static (non-shrinking) height, per the previous entry's "static, not dynamic" feedback. A
  scrollbar can now actually appear (GTK4's default overlay style — a thin auto-hiding indicator,
  not permanently reserved space) for content taller than the cap, which is correct: this panel
  is supposed to be scrollable.

  Confirmed fixed by the user. Follow-up: now that the real bug (policy, not the shrink-to-fit
  mechanism) is understood, asked whether shrink-to-fit could come back. Yes — the earlier
  "static, not dynamic" ask was a scoping simplification to make the bug tractable, not a
  rejection of shrink-to-fit itself. Restored `propagate_natural_height(true)` +
  `min_content_height(0)` (keeping `max_content_height(MAX_LIST_HEIGHT_PX)` and
  `vscrollbar_policy(Automatic)`) — i.e. the doc hub is now configured exactly like the search
  list's `scroller`, both halves (shrink for short content, cap+scroll for long) working for the
  same reason: `Automatic` lets GTK honor `min/max-content-height` at all, and
  `propagate_natural_height` is what makes the natural size actually follow the content within
  that range.

- **2026-08-09 (S1, branch `s1-full-cycle` off `main`)** — Bug found while using the finished doc
  hub feature: cycling through S1's fuzzy-match list wraps around after only `MAX_RESULTS` (20)
  items, even with far more real matches (e.g. 1000). Selection should cycle through *every*
  match before wrapping; only the on-screen *visible* window should be capped. `MAX_RESULTS` had
  conflated the two — `refilter`'s `.take(MAX_RESULTS)` capped the actual match/row list, not
  just what's rendered on screen at once, so `move_selection`'s wraparound (driven by that same
  list's length) never saw the rest. Fixed in `src/main.rs`: removed `.take(MAX_RESULTS)` and the
  now-unused `MAX_RESULTS` constant entirely; `refilter` keeps every match. `MAX_LIST_HEIGHT_PX`
  (shrink-to-fit cap on the `ScrolledWindow`) and `scroll_to_index`'s scrolloff logic already
  operate on the true row count/height regardless of how many rows there are, so they didn't need
  to change — capping *visibility* while keeping *all* rows selectable was already what they did,
  it was only the row list itself that was wrongly pre-truncated. Not yet tested against a large
  real match count.

  **Follow-up bug, same branch**: once matches weren't pre-truncated, the window itself stopped
  being capped — it grew to fit however many rows there were, same failure mode as the doc hub's
  `vscrollbar_policy(Never)` bug (see the 2026-08-09 entries above under S2). S1's `scroller` had
  the same setting, for the same historical reason (avoid the scrollbar-chrome minimum-size gap)
  — harmless while the list was pre-truncated to `MAX_RESULTS`, exposed once it wasn't. Fixed by
  the same change: `vscrollbar_policy(Automatic)` instead of `Never`, so `min/max-content-height`
  is actually honored. Scrolling past the cap is keyboard-only here (arrows/Tab/Ctrl-n·p, not a
  scroll wheel) — the resulting scrollbar is mostly a visual affordance, not the input mechanism.

- **2026-08-09 (S1, branch `s1-click-to-select` off `main`)** — Both bugs above confirmed fixed
  and merged. New feedback: clicking a command in the result list should commit it into the
  prompt (replacing whatever's typed), same as if it had been typed out — not launch it directly.
  Implemented in `src/main.rs`: each row's `Label` gets a `GtkGestureClick`
  (`connect_released`) that sets the entry's text to that row's command, moves the cursor to the
  end (so args can be typed straight after, matching the existing space-triggers-S2 flow), and
  re-grabs focus on the entry. `refilter` now takes `entry` to wire this up per row.

- **2026-08-09 (S1, same branch)** — The single-match gap bug (originally fixed by using
  `vscrollbar_policy(Never)`, see the earlier 2026-08-09 "scroll-follow" entry) came back —
  expected, since the very next fix in this log switched `scroller` to `Automatic` to fix the
  window-height cap, and those two fixes turned out to directly conflict: `Never` avoids the gap
  but breaks the cap for long lists; `Automatic` fixes the cap but reintroduces the gap for short
  ones. Dug into GTK's C source again looking for a real "why", but this time the AI web-fetch
  summaries contradicted each other and one was internally inconsistent (claimed `CLAMP` of an
  already-small value against a 0–600 range somehow inflates it, which clamping cannot do) — not
  trustworthy enough to build a fix on. Went pragmatic instead: `refilter` now flips
  `scroller`'s `vscrollbar_policy` dynamically per call, `Never` when the row count is
  conservatively estimated (`ROW_HEIGHT_ESTIMATE_PX = 30`) to fit under `MAX_LIST_HEIGHT_PX`
  anyway, `Automatic` otherwise. Short lists get the no-gap behavior (and don't need the cap,
  since they're guaranteed to fit); long lists get the real cap (and can't show a "gap" bug
  either way, since they already fill/exceed the space). Not a fix for the underlying GTK
  behavior, just a way to stay on whichever side of it doesn't matter for the current content.

- **2026-08-09 (S1, same branch)** — Padding fix confirmed. New bug on the click-to-select
  feature: the committed command text showed up with the whole thing text-selected (blue
  drag-select highlight), not just a plain cursor — different from the fuzzy-match
  bold/color highlighting, a literal `GtkEditable` selection. Cause: `entry.grab_focus()` in the
  click handler triggers GTK's default select-all-on-focus behavior for entries, which ran after
  the `set_position(-1)` call and clobbered it. Fixed in `src/main.rs`: replaced
  `set_position(-1)` with `entry.select_region(-1, -1)` *after* `grab_focus()` — equal start/end
  bounds collapses any selection to a plain cursor at the end, and ordering it after grab_focus()
  is what makes it actually stick.

- **2026-08-09 (S1)** — Feedback: drop the Tab-cycles-selection trial entirely — "no more of this
  tab-to-scroll stuff" — and have Tab act like clicking the selected result instead (commit it to
  the prompt), since that's more intuitive. Finalizes what the earlier entry called a trial, in a
  different direction than either side of that trial went. Implemented in `src/main.rs`: factored
  the click handler's commit logic out into `commit_to_prompt` (and row-lookup into
  `selected_row_text`, also now shared with `selected_or_typed`), and `Tab`/`Shift-Tab` call it on
  the currently-selected row instead of `move_selection`. Guarded to Search stage only — `list_box`
  isn't cleared on the Search→Args transition, only hidden, so an unguarded Tab in Args stage could
  commit a stale pre-space selection over whatever args the user has since typed.

- **2026-08-09 (S1)** — Follow-up: both commit actions (click and Tab) should append a trailing
  space so committing drops straight into Args stage (the doc hub), rather than leaving the user
  to type the space themselves. Implemented in `src/main.rs`: `commit_to_prompt` now sets the
  entry text to `"{name} "` instead of bare `name` — the cursor, placed at the end via
  `select_region(-1, -1)`, then already sits past the program-name token, so `stage_for` reads it
  as Args immediately.
