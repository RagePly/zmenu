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

## 0.2.0 — Manpage support *(done, released as `v0.2.0`)*

See docs/SCOPE.md §5.6 for the full design.

- [x] `man <name>` lookup, run on a background thread so S2 never blocks on it (§5.6 "Fetching")
- [x] Fetched lazily on S2 entry only — no pre-fetching for every `PATH` binary (§5.6 "Fetching"),
      plus automatically once a typed subcommand word is complete (§5.6 "Adaptive-manpage")
- [x] Rendered as plain text wrapped to the doc hub's actual column width (`MANWIDTH`, §5.6
      "Rendering")
- [x] Man entries merged into the existing per-program doc list/cycle, ordered by relevance to the
      typed args (candidates first, longest/most-specific first, man-before-captured tie-break —
      SCOPE.md §5.5 "Doc ordering"/"Cycling", confirmed working against a real repro)
- [x] Adaptive-manpage (`Alt-m`): subcommand-path lookup (`git commit` → `git-commit`), keyed like
      a captured doc so it participates in the same ordering/staleness/cycling logic, with a brief
      failure message and fallback on a miss (§5.6 "Adaptive-manpage") — confirmed working
- [x] **Refactor the project's docstrings and README.md**, per docs/FEEDBACK.md's 0.1.0 review
      (see docs/LOGS.md for the dated entry). Still outstanding from that pass:
  - Add a real screenshot/gif of the doc hub to the README (left as a placeholder — needs a
    human to capture it, not generated in-session)
- [x] Faster startup: background `PATH` scan, no D-Bus registration or portal query, Cairo renderer
- [x] Multi-monitor support: prompt centered on the monitor it opens on, panel height capped to the
      space above the prompt (STYLE.md)
- [x] Run `docs/RELEASE_CHECKLIST.md` on `release-0.2.0`, merge to `main`
- [x] Tag `v0.2.0`

## 0.3.0 — Autocompletion

- [ ] Argument-completion panel below the prompt (SCOPE.md §5.2's third S2 panel)
- [ ] Resolve the bash-completion-reuse open question (§6) as part of this work, not before it

## 1.0.0 — Catch-all

- [ ] Revisit remaining open questions in SCOPE.md §6 (e.g. `.desktop` entries as a fuzzy-match
      source)
- [ ] Any other low-priority polish that turns up — no fixed scope of its own
