# zmenu — Decision Log

A running, dated log of implementation decisions, bugs chased, and feedback applied. Use this
alongside `git log` (not instead of it) to recover the reasoning behind a change when a commit
message alone doesn't carry it — the entries below predate this file; they were originally kept
in docs/STYLE.md's own "Log" section and were moved here as-is when docs/STYLE.md was split into
a current-rules-only description and this history. Append new entries at the bottom, keep them
dated, and don't delete a superseded entry — note the supersession so the history stays legible,
same convention as before.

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

- **2026-08-10** — Docstring/README refactor, per the docs/FEEDBACK.md 0.1.0 review and its
  docs/TODO.md follow-up under 0.2.0. Applied the review's naming diagnosis directly: several
  comments referred to the help-capture feature only by its keybinding ("Alt-h") rather than a
  standing concept name, making the prose brittle to a rebind and ungreppable by behavior. Fixed
  in `src/main.rs` (the doc-cycling and render_doc_hub comments now say "help capture"/"doc
  cycling", keeping the literal key only at the two sites — the key-match arm and the empty-state
  copy — where naming the physical key is the actual job) and `src/doc_hub.rs` (dropped a "per the
  user's request" clause that cited an off-stage conversation instead of the engineering reason,
  already stated in the same comment). Also cut a "see git history on this line" pointer and a
  "that was a trial" historical aside from two other `main.rs` comments, replacing both with
  self-contained statements of the current behavior, and added the missing "why" (not just the
  trigger) to the doc-title-stale comment. `src/cli.rs`'s `Cli` doc comment — which is the literal
  shipped `zmenu --help` text via clap's `about` — was rewritten to lead with the inline-help
  differentiator instead of the dmenu/fzf lineage credit. README.md was rewritten wholesale:
  leads with the doc-hub differentiator, names rofi/wofi/fuzzel/tofi and says why zmenu is
  different, explains what help capture actually does and its lack of sandboxing/timeout plainly
  instead of glossing over it, documents the real keybindings in a table sourced from
  docs/SCOPE.md §5.3, and reframes the Milestones section around what already works rather than
  reading as an internal roadmap. Left a placeholder for a doc-hub screenshot/gif rather than
  generating one — capturing it requires actually running the GUI, which per standing preference
  for this project is the user's step, not this session's.

- **2026-08-10 (branch `0.2.0-manpage-support`)** — Man page support (docs/SCOPE.md §5.6, new).
  Design decisions worth recording since none were forced/obvious:
  - **Concurrency**: no async runtime in the dependency tree, and GTK widgets are `!Send`
    (correctly — GTK is single-threaded), so a background `man` fetch can't just hand widgets to
    another thread. Went with `std::thread::spawn` for the blocking subprocess, a plain
    `std::sync::mpsc::channel` to hand the `Option<String>` result back (fully `Send`-safe data
    only), and `glib::source::timeout_add_local` polling the receiver every 20ms, self-cancelling
    (`ControlFlow::Break`) the moment a result lands. Considered `futures-channel` (already in the
    dependency tree transitively via `glib`) + `glib::spawn_future_local` for an event-driven
    version instead of polling — rejected for now since it would've added a direct dependency and
    a second concurrency idiom to the codebase for a barely-perceptible latency win (worst case
    20ms) on a one-shot-per-program fetch.
  - **Width**: `man`'s `MANWIDTH` env var wraps its output to a given column count. Rather than
    hardcode one, `doc_hub_columns` asks Pango for the doc view's actual monospace character
    advance width (`pango_context().metrics()`) and divides the doc hub's real text-area pixel
    width by it — so wrapping stays correct if the font or `WINDOW_WIDTH_PX` ever changes, rather
    than drifting out of sync with a guessed constant.
  - **Overstrike stripping**: `man_page::render` also strips groff's backspace-overstrike bold/
    underline sequences (`col -bx`'s job) before display. Empirically, this dev machine's `man`/
    groff (with `MANPAGER=cat`) doesn't actually emit them — output was already clean plain text
    (verified by hand: `man ls | grep -c $'\x08'` → 0). Kept the stripping anyway since it's a
    correct no-op where unneeded (covered by a unit test) and a real fix on systems/configs that
    do emit it; not verified against such a system since none was available here.
  - **Adaptive-manpage key**: "the subcommands currently typed" was defined as the leading args
    tokens that don't start with `-` (`subcommand_tokens`), stopping at the first flag — e.g.
    `git commit -m "x"` → key `["commit"]` → looks up `git-commit`. This was the one real
    ambiguity in the request: the alternative (join *every* typed token including flags) would
    produce nonsense lookups like `git-commit--m` for no benefit, and real subcommand-keyed man
    pages (`git-commit(1)`, `docker-container-ls(1)`) are always named after the subcommand path
    alone. Verified the naming convention holds on this machine (`man -w git-commit` resolves).
  - **Wiring man pages into selection, not a separate mechanism**: a man page's cache key
    (`Vec<String>`, empty for the plain per-program page, subcommand tokens for an adaptive one)
    reuses the exact same shape as a captured doc's key, so both are merged into one
    `DocPanelEntry` list per program (`doc_panel_entries`) and flow through the *existing*
    longest-prefix `default_doc_index`/staleness/cycling logic unchanged. This is what makes
    Alt-m's "use it while those subcommands are typed, fall back once they're not" requirement
    fall out for free — no bespoke "pinned selection" state was needed, just get the page into
    the cache and force a re-selection (`doc_selections.remove(program)`, same pattern Alt-h
    already used).
  - **Refactor alongside**: `update_view`/`render_doc_hub`/`render_doc_hub_at`/`cycle_doc` were
    already carrying 7-11 positional widget parameters each (two had `#[allow(too_many_arguments)]`,
    flagged as debt in docs/FEEDBACK.md's 0.1.0 review); adding a man-page cache and a doc-view
    reference on top would have made it worse. Bundled the six doc hub widgets into a `DocHub`
    struct instead — cuts every one of those signatures back down to 4-8 args and removes both
    `#[allow]`s, so this lands as a net simplification rather than more of the same debt.
  - Not yet confirmed against a running build — build/clippy/`cargo test` are clean, but per
    standing preference for this project, actually launching and exercising the GUI (S2 entry
    fetch, Alt-m hit/miss, wrapping at the real window width) is the user's step.

  **First real-build feedback, same day** — four issues reported after actually running it:
  1. Man pages wrapped too wide (~10 characters over), rendered as GTK's own word-wrap visibly
     kicking in on top of `man`'s line breaks. Root cause: `doc_hub_columns` used
     `PangoFontMetrics::approximate_char_width`, which Pango's own docs call out as inexact — it
     came out a few pixels narrower than the font's real advance width, so the computed column
     count was too high and `man` wrapped later than the panel could actually fit. Fixed by
     measuring a real run of 40 digits through `Widget::create_pango_layout` +
     `Layout::pixel_size()` instead (the same technique terminal emulators use to size a
     monospace cell) and subtracting a 1-column safety margin for any remaining rounding.
  2. The man page stopped being shown the moment *any* captured `--help` doc had a same-or-longer
     matching key — including ties, which shouldn't lose. Root cause: `default_doc_index` picked
     the doc with `max_by_key(|d| d.key().len())`, and `Iterator::max_by_key` returns the *last*
     element on a tie; `doc_panel_entries` puts man entries first and captured entries after, so
     a tie (both empty keys is the common case — the plain per-program man page vs. a captured
     bare `--help`) silently went to the captured doc instead of the man page. Fixed by sorting on
     `(key.len(), is_man())` instead of key length alone, making the man page win ties explicitly
     rather than relying on vec ordering + tie-break direction lining up by accident (they didn't).
     Documented as an explicit tie-break rule in docs/SCOPE.md §5.6 since it wasn't stated
     anywhere before this bug surfaced it.
  3. Typing `git commit` didn't bring up the `git-commit` man page. This turned out to be the
     same root cause as #4 below, surfacing as "the feature doesn't work" because the crash it
     caused looked like nothing happened.
  4. `Alt-m` panicked with "RefCell already borrowed" whenever subcommands were typed (both when
     the target page existed and when it didn't) but never for the bare program name. Root cause:
     `match man_cache.borrow()....cloned() { ... None => fetch_man_page_async(...) }` — Rust
     extends a match scrutinee's temporaries to live until the end of the *entire* match, all arms
     included, not just until the scrutinee is evaluated. The `Ref` from `.borrow()` was therefore
     still alive when the `None` arm called `fetch_man_page_async`, which does its own
     `cache.borrow_mut()` — an immutable borrow still outstanding across a mutable one, straight
     `RefCell` panic. Confirmed against a minimal repro (`match cache.borrow() {...}` vs. binding
     to a `let` first) before trusting the diagnosis. Only reachable through the subcommand-keyed
     path: the bare-program-name key is always already `Found`/`NotFound` by the time `Alt-m` is
     pressed (S2 entry already triggered its fetch), so that arm never touched `borrow_mut()` and
     never panicked — which is why it looked like "adaptive-manpage works, but only without
     subcommands." Fixed by binding the lookup to a `let cached = ...` before the `match`, so the
     `Ref` drops at the end of that statement instead of being extended.

  **Second real-build pass, same day** — the crash (#4) is confirmed gone, and #3 with it, but two
  issues remain:
  1. Man pages *still* wrapped ~10 characters too wide even with the Pango-layout-based column
     measurement from the first pass. Root cause was the *other* input to that calculation, not
     the per-character measurement: `doc_hub_columns` was dividing by `WINDOW_WIDTH_PX` (a static
     640px constant) instead of the doc view's actual allocated width, and whatever the real gap
     is between those two numbers (scrollbar reservation, theme padding on the
     `textview`/`scrolledwindow` CSS nodes — not confirmed which, since this can't be inspected
     without a running display) was silently eaten. Switched to `Widget::width()` (the real
     allocated value) as the base, falling back to the constant only pre-allocation, and bumped
     the trailing safety-margin from 1 to 3 columns (`SAFETY_MARGIN_COLUMNS`) as an
     empirically-motivated cushion for whatever's still unaccounted. Flagged in the function's own
     doc comment as the thing to re-tune first if a report says it's still too wide, rather than
     re-deriving the pixel math from scratch again.
  2. Adaptive-manpage never triggered automatically — only `Alt-m` worked, even though §5.6 always
     intended "use it once those subcommands are typed" to include getting there without a
     keypress at all, the same way the plain per-program page already auto-fetches on S2 entry.
     `update_view` only ever fetched the bare-program key (`[]`); nothing fetched a
     subcommand-keyed page unless `Alt-m` asked for one explicitly. Fixed by triggering the same
     `fetch_man_page_async` call from `update_view` for `completed_subcommand_tokens(text,
     cursor)` — a new helper that mirrors `stage_for`'s cursor-position reasoning (would a
     character typed right now still extend this token?) applied to the trailing args token
     instead of the program-name boundary, so it fires once a subcommand word is closed off by
     whitespace rather than once per keystroke of one still being written. Specified precisely via
     the user's own test cases (`git commit` mid-word vs. `git commit ` post-space) and locked in
     as unit tests on `completed_subcommand_tokens` directly, since this is pure string/cursor
     logic with no GTK dependency and was worth pinning down exactly rather than re-trusting
     manual reasoning alone. The duplicated "re-read the entry and re-render" closure this and the
     bare-program fetch both needed was factored into a `rerender_doc_hub` helper and reused by
     `Alt-h`/`Alt-m` too, rather than copying it a fourth time.

- **2026-08-10 (same branch)** — Debug logging added on request (`eprintln!` behind no logic
  changes) for the man fetch lifecycle, `completed_subcommand_tokens`' parsing decision, and the
  width/startup-sizing calculations, ahead of chasing the next report — see the function-level
  comments for exactly what each line prints.

  **Third real-build report** — with the crash and auto-trigger both confirmed fixed, a new bug:
  after typing `git commit` (so `git-commit` gets fetched), the doc hub kept showing `git`'s own
  page instead of switching to `git-commit` once it landed. Root cause was in the doc *selection*
  cache, not the fetch or the merge logic: `render_doc_hub` treats a stored `DocSelection` as
  still valid whenever `sel.args == args` — a "keep it, the user hasn't moved on" check meant to
  preserve a manual cycle pick across incidental re-renders like a cursor move. But the background
  fetch's completion handler (`rerender_doc_hub`, called from `update_view`'s `on_fetched`) fires
  with `args` unchanged from the *synchronous* render that ran moments earlier, before
  `git-commit` existed in the doc list — so the stale index (pointing at `git`'s own page, the
  only candidate at that earlier moment) passed the `sel.args == args` check and was kept exactly
  as designed, even though the doc list underneath it had since gained a strictly better match.
  The staleness check had no way to know the *available docs*, not just the *args*, had changed.
  `Alt-h` already avoided this by explicitly clearing the selection before its own re-render
  ("force a fresh auto-selection" — see its own comment), but that pattern wasn't applied to
  `rerender_doc_hub`'s other callers, which is what update_view's fetch-completion path used.
  Fixed by moving the clear into `rerender_doc_hub` itself — every one of its callers (both
  fetch-completion paths, `Alt-h`, `Alt-m`) represents new information becoming available or an
  explicit re-evaluate request, never an incidental re-render, so unconditionally forcing a fresh
  `default_doc_index` there is correct for all of them; the redundant manual
  `doc_selections.remove(...)` calls at the `Alt-h`/`Alt-m` call sites were deleted now that
  `rerender_doc_hub` does it for them. Documented the "re-run on doc-list change, not just
  args-change" refinement in docs/SCOPE.md §5.5, since the original rule only accounted for args
  changing. Width is still open — explicitly deferred by the user to address separately.

- **2026-08-10 (same branch) — cycling ignored args relevance entirely.** Fourth real-build
  report, and the first one where the default-selection logic (verified against the reported
  scenarios via unit tests last round) genuinely wasn't the problem: with `git log` typed
  (correctly showing `man git-log`), cycling right landed on `git add --help` instead of `git log
  --help`. Root cause: `cycle_doc` cycled through `doc_panel_entries`'s raw storage order — man
  pages sorted by key, then captured docs sorted by key, a fixed order *independent of what's
  typed* (this was the documented behavior, from the original open-question answer, not a
  regression) — so stepping past the best match for the current subcommand could land on a
  *different* subcommand's docs before reaching the current one's own less-specific-but-still-
  relevant match. Fixed by making `doc_panel_entries` itself order every entry by relevance to
  `args` (prefix-matching candidates first, longest first, man-before-captured tie-break;
  everything else alphabetical by key after that) rather than a fixed program-wide order — this
  is also what the default selection wants, so `default_doc_index` collapsed to "index 0 if it's
  actually a candidate, else fall back to `previous`/index 0", since the list is now pre-sorted to
  put the right answer at the front. One mechanism now serves both default-selection and cycling
  instead of two. Extracted the sort comparator into `doc_relevance_order` so it's unit-testable
  directly (sorting a hand-built list and asserting the resulting order) without `doc_hub`'s
  on-disk captured-doc lookup in the way; added a test reproducing the exact reported `git
  log`/`git add` scenario, plus updated the two prior tests that had asserted against
  `default_doc_index`'s old (pre-sort, full-search) contract. Documented the new cycle order in
  docs/SCOPE.md §5.5, superseding the "alphabetical by key" open-question answer it came from.

- **2026-12-12 (branch `fix-multi-monitor-centering`)** — Prompt was off-center when opened on a
  second, smaller monitor. Root cause: both margins were computed from `monitors().item(0)`, while
  the compositor opens the window on the *focused* monitor (e.g. margins for a 2880×1800 laptop
  panel applied on a 1920×1080 external one). A Wayland client can't ask which monitor is focused
  before its surface is shown, so: the left anchor/margin is gone (layer-shell centers a surface on
  an unanchored axis by itself), and the bottom margin is corrected on the surface's first
  `enter-monitor` signal. The initial margin uses the *shortest* monitor, so the surface is
  on-screen everywhere and the signal can fire. Known trade-off: on a taller monitor the prompt may
  appear slightly low for a frame before it's corrected.

- **2026-12-12 (branch `fix-man-page-width`)** — Root cause of the man page width overshoot: not
  hidden scrollbar/theme chrome, as guessed on 2026-08-10, but integer division in
  `doc_hub_columns`. The measured character width (8.8px with the current font) was truncated to
  8px, so `MANWIDTH` came out as 75 columns (660px) when only 70 fit in the 624px text area. The
  width is now kept fractional, and the empirical 3-column safety margin became a 2-column reserve
  for the scrollbar. `man` was checked separately and does respect `MANWIDTH`, except for
  preformatted lines, which it never wraps.

- **2026-12-12 (branch `fix-panel-height-small-monitor`)** — Feedback: the doc hub is too tall on a
  smaller display; capping it right at the top edge is fine there, and the height on the larger
  screen should stay. With the prompt centered on a 1080px-high monitor only ~515px remain above
  it, less than `MAX_LIST_HEIGHT_PX` (600) plus the hub's title. The cap is now lowered to the
  available space in the same `enter-monitor` handler that centers the prompt. Applied to the
  search list too, which overflowed the same way; `refilter`'s `Never`/`Automatic` scrollbar switch
  compares against the lowered cap, since `Never` would ignore it.

- **2026-12-12 (same branch)** — Feedback: a panel touching the top edge of the monitor looks
  cramped; leave around 5px. Added `SCREEN_TOP_GAP_PX`, subtracted in `panel_height_cap`.
