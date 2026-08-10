# zmenu — TODO

Concrete, checkable tasks per milestone — see docs/SCOPE.md §7 for the milestone definitions and
rationale, and docs/FEEDBACK.md for the review that produced some of the 0.2.0 items below. This
file tracks what's left, not history; see docs/LOGS.md for the reasoning behind past decisions.

## 0.1.0 — Doc hub *(done, released as `v0.1.0`)*

- [x] Help capture bound to `Alt-h`, content-addressed storage + JSON index (`src/doc_hub.rs`)
- [x] Multi-doc-per-program keying/default-selection/cycling (SCOPE.md §5.5)
- [x] `Ctrl-jk`/`Ctrl-du` doc hub scrolling (§5.3)
- [x] Click/Tab committing a result to the prompt
- [x] `--clean-cache` CLI flag (§8)
- [x] `docs/RELEASE_CHECKLIST.md` run on `release-0.1.0`, tagged `v0.1.0`

## 0.2.0 — Manpage support

- [ ] Man-page lookup for the current program (resolve via `man -w` or similar)
- [ ] Man-page rendering in the doc hub, reusing the existing `GtkTextView` doc panel
- [ ] Man page sorts first in a program's doc cycle, ahead of its args-keyed `--help` captures
      (SCOPE.md §5.5's "man page, once implemented, sorts first" rule)
- [ ] **Refactor the project's docstrings and README.md**, per docs/FEEDBACK.md's 0.1.0 review:
  - Give keybinding-triggered features (help capture, doc cycling, doc-hub scrolling) a concept
    name independent of their bound key in comments and docs — keep the raw keybind only where a
    table or end-user-facing string genuinely needs to name the physical key
  - Remove session-leakage phrasing from comments (e.g. `doc_hub.rs`'s "per the user's request")
  - Stop citing "see git history on this line" as an explanation — state the reasoning inline
  - Replace historical narration in comments ("that was a trial") with a statement of the
    current invariant instead
  - Apply the self-contained-reasoning-plus-citation standard already used well at
    `main.rs:634`/`main.rs:692` everywhere a comment cites SCOPE.md/STYLE.md as backing
  - Rewrite the README: engage with actual competitors (rofi/wofi/fuzzel), lead with the doc-hub
    differentiator instead of burying it, document the real keybindings, add a screenshot/gif,
    and fix the Milestones section so it reads as a pitch rather than an internal roadmap
  - Rewrite `src/cli.rs`'s `Cli` doc comment (it's the literal `zmenu --help` text via clap's
    `about`) so it describes the tool's differentiator, not just its lineage

## 0.3.0 — Autocompletion

- [ ] Argument-completion panel below the prompt (SCOPE.md §5.2's third S2 panel)
- [ ] Resolve the bash-completion-reuse open question (§6) as part of this work, not before it

## 1.0.0 — Catch-all

- [ ] Revisit remaining open questions in SCOPE.md §6 (e.g. `.desktop` entries as a fuzzy-match
      source)
- [ ] Any other low-priority polish that turns up — no fixed scope of its own
