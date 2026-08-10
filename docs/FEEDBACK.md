# FEEDBACK.md — 0.1.0

Scope: this document covers the **0.1.0** release only (README, `src/`,
`CLAUDE.md`/`docs/SCOPE.md`/`docs/STYLE.md` as they stood at that
milestone). It's a point-in-time review, not a living document — treat it
as input that already produced concrete follow-up (see the 0.2.0
docstring/README refactor task in [docs/TODO.md](TODO.md)), not as an
authoritative description of current state. A later milestone's review
should get its own dated `docs/FEEDBACK-<version>.md` rather than being
appended here.

Notes from a fresh read of this repo, no prior context, evaluating as a
Linux user deciding whether this is worth installing. Starting with
README.md only.

## Cross-cutting theme: keybinding-as-concept conflation

Flagged by the project owner as the throughline running through the
STYLE guide and, on inspection, through `src/` and `CLAUDE.md` too — not
a one-off nit, the pattern that sets the tone for the rest of this list.

**The pattern.** "Alt-h" is a keybinding: an arbitrary, rebindable
trigger for a real feature — run the currently-typed command, capture
its stdout, persist it, and show it in the doc hub. The feature has
conceptual weight (it's the thing 0.1.0 was built around); the key that
fires it does not. But across the codebase the feature is never given a
name of its own — every reference to it *is* a reference to "Alt-h":

- `main.rs:631` — the handler itself is commented "`// Alt-h: run
  whatever's currently typed...`" — the label on the behavior is its
  trigger, not what it does.
- `main.rs:286` — a *different* function's doc comment justifies its own
  design by saying "the Alt-h handler needs to force this regardless of
  cursor position" — cross-referencing the feature with no name for it
  other than the key.
- `main.rs:659` — the doc-cycling handler describes itself as "mirrors
  Alt-h" — same thing, a second call site with no standing vocabulary to
  reach for besides the keybind.
- `CLAUDE.md`'s own status section (not just source comments) lists the
  milestone deliverable as "Alt-h capture-to-doc-hub" — so the
  conflation reaches all the way up to project-status writing, which is
  exactly why it reads as tone-setting rather than a local slip.

The one legitimate use is `main.rs:264`, the doc hub's empty-state
copy — "press Alt-h to capture and save the output here" — where the
text is instructing an end user which physical key to press, and naming
the key *is* the job.

**Why it's a real cost, not just an aesthetics complaint.** A feature
that only exists in prose as "Alt-h" makes rebinding it (or adding a
second trigger, or describing it in a changelog to a user who hasn't
memorized the shortcut yet) a find-and-replace across every comment that
mentions it, rather than a one-line change to a binding under a stable
name. It also means a contributor can't grep for the feature by what it
*does* — there's no `capture_help`-adjacent noun anywhere in the
prose layer to search for, even though the function itself is named
correctly.

**What's notable about where this does and doesn't happen.** It isn't
uniform across the codebase. `Stage`, `DocEntry`, `DocSelection`, and
`doc_hub::capture_help` are all real, well-chosen concept names — when
the agent had to synthesize a name from scratch (a data structure, a
function), it did that work competently. The conflation shows up
specifically for *input-triggered actions* — Alt-h capture, Ctrl-Shift
cycling, Ctrl-jk/du scrolling — where the request that produced the
feature came with a ready-made token attached (a keybinding) that could
be reused as an identifier with zero synthesis effort. The path of least
resistance was to let that supplied token stand in for the concept
instead of doing the (small, but real) extra step of naming the concept
itself and treating the keybinding as one detail of it. That's a more
precise diagnosis than "the agent didn't think about naming" — naming
did happen, selectively, exactly where the instruction didn't hand over
a free label to lean on instead.

## README.md

### 1. Doesn't engage with actual competitors
Opens with "a play on `dmenu` and `fzf`" — fine as an inspiration credit,
but those aren't what a Wayland user is actually choosing between. The
real alternatives are rofi, wofi, fuzzel, tofi — all GTK/GTK-adjacent or
lighter, all mature. The README never acknowledges them, so it never
makes the case for *why this one*. Citing lineage isn't the same as
justifying the choice against the tools people already run.

### 2. "currently captured `--help` output" doesn't parse on first read
This is roadmap shorthand that only makes sense after reading the
Milestones section further down — cold, it's not customer-facing prose,
it's an internal status note. It also elides the actually interesting
(and risky) questions:
- Captured *how*? Shelling out to `<binary> --help` for everything on
  `PATH`? At startup, lazily, on first select?
- What happens with binaries that don't support `--help` cleanly — hang
  on stdin, have side effects, dump huge output? Is there a timeout or
  sandboxing? The README's confident one-liner glosses over what is, in
  practice, running arbitrary programs on the user's PATH with an
  assumed-safe flag. That assumption deserves a sentence, not silence.

### 3. The actual differentiator is buried and undemonstrated
Inline argument help instead of dropping to a terminal is a real, sellable
idea — it's the one feature here that isn't just "another dmenu clone."
But it's stuffed into a parenthetical inside the second sentence, not
stated as the headline. And it's a *GUI* app — a screenshot or gif of
this in action isn't optional polish, it's the only way to actually judge
whether the affordance is good. There isn't one.

### 4. Zero interaction model is documented
For a tool that markets itself as "keyboard-driven," the README does not
name a single keybinding. How do you launch a result? How do you switch
into whatever view shows argument help? How do you quit? None of this is
here. A reader can't form a mental model of the tool from this document
alone — they'd have to install it and guess.

### 5. "Milestones" section undersells rather than sells
Placed right after Install, where a reader's actual question is "can I
use this today, and for what," the Milestones list instead reads as an
internal roadmap: 0.1.0 in progress, 0.2.0/0.3.0 planned. It signals
unfinished-ness without saying what already works well enough to be
worth trying right now. This is useful information for a contributor
picking up work, not for a user deciding whether to `cargo install`. It's
the wrong content for this position in the document.

### 6. No performance or indexing claims backed up
"Fast" is asserted in sentence one but nothing substantiates it — no
mention of whether `PATH` is indexed/cached or rescanned per launch, no
numbers, no comparison. Not a huge deal on its own, but combined with
the above it reinforces the sense that this README was extracted from
internal planning docs rather than written for someone outside the
project.

## src/ (apps.rs, cli.rs, doc_hub.rs, main.rs — 1174 lines total)

Focus: do the doc comments help a contributor, do they stay on-topic, and
has agent chain-of-thought/session context leaked into them.

### Baseline: the doc comments are, on the whole, good
Worth saying plainly since it cuts against the "vibe coded" prior: most
`///` comments in `main.rs` explain the non-obvious *why* — a GTK layout
quirk, an invariant, a UX tradeoff — rather than restating what the code
already shows. `scroll_to_index`, `stage_for`, `commit_to_prompt`,
`launch`, `derive_key` are all self-contained and precise. That's the
right instinct and above the bar for this kind of codebase. The problems
below are real but they're the exception, not the rule.

### 1. Session/conversation leakage into a doc comment
`doc_hub.rs:9`, on `DocEntry`: content-addressed storage is justified as
"per the user's request." This is a direct residue of the agent's own
session — it cites an off-stage conversation instead of an engineering
reason, and a contributor has no way to know what was requested or
whether it's still authoritative. The comment already states the actual
reason one clause later (byte-identical captures share one file instead
of duplicating). The "per the user's request" clause adds nothing but
evidence of where it came from and should be deleted.

### 2. A comment that outsources its own explanation to git-log archaeology
`main.rs:462`: "`vscrollbar_policy(Automatic)` (not `Never` — see git
history on this line for why that matters)." Pointing a future reader at
`git blame`/`git log -L` to recover a design rationale is fragile (lost
across rebases/squashes) and here it's also redundant — the same comment
goes on to correctly and completely explain the real mechanism
(`gtk_scrolled_window_measure()`'s Never-vs-Automatic behavior with
min/max-content-height) in the very next sentences. The git-history
pointer should be cut; the comment doesn't need it.

### 3. History narrated instead of the current invariant stated
`main.rs:717`: "Tab/Shift-Tab no longer cycle the selection (that was a
trial, see docs/STYLE.md)" — this tells a contributor about a decision
that was tried and reversed, not why the present behavior is correct.
That's decision-log content (appropriate for a running style/decision
log) leaking into a source comment verbatim instead of being translated
into a source-appropriate explanation of the current invariant.

### 4. Inconsistent judgment on what's reasonable to outsource to SCOPE/STYLE
Citing `docs/SCOPE.md`/`docs/STYLE.md` isn't a problem by itself — for a
comment on a genuinely product/UX-level decision (a keybinding scheme, an
intentional empty-state choice, a cycling order), the spec doc is the
right single source of truth, and the code comment's job is just to
state the trigger/behavior and point there for the *why it was decided*.
`main.rs:634` (Alt-h), `main.rs:692` (Ctrl-jk/du), `main.rs:766`/`791`
(empty-state and render-order choices) all do this correctly: they state
the operative reasoning inline in the comment itself and cite the doc
section as provenance on top, not as a replacement for it. A contributor
never has to leave the function to understand what the code does or why.

The judgment gets inconsistent, not systematically wrong, elsewhere.
`main.rs:496` — the doc-title turns red "when the shown doc isn't
actually a prefix match for what's currently typed (docs/SCOPE.md
§5.5)" — states the trigger condition but nothing about why staleness is
worth a visual warning at all; that reasoning is fully deferred to the
spec, unlike the comparable comments above that fold the same amount of
reasoning inline for free. There's no principled line here between "cite
as backup" and "cite as substitute" — it varies comment to comment for
decisions of similar weight, which makes the convention unpredictable
for whoever writes the next one.

### 5. Minor, adjacent to but not a docstring issue
Two `#[allow(clippy::too_many_arguments)]` suppressions (`main.rs:244`,
`main.rs:322`) paper over `render_doc_hub_at`/`cycle_doc` each taking 8
positional GTK-widget arguments, repeated near-identically at every call
site. The comments around these functions are fine; the underlying shape
of the code is what should have been fixed rather than lived with.

## src/apps.rs and src/cli.rs (32 + 10 lines)

### apps.rs: the cleanest file in the codebase, worth naming as the model
`path_executables`'s doc comment ("Names of executable files found on
`PATH`, deduplicated and sorted.") states its contract in one line and
stops. The one inline comment — "Follow symlinks (common for PATH entries
like `python` -> `python3.x`)" — earns its place: it explains *why*
`std::fs::metadata` (which follows symlinks) is the right call here
rather than `symlink_metadata`, something a reader could otherwise easily
"fix" into a bug. Zero references to SCOPE.md/STYLE.md anywhere in the
file, and correctly so: everything this function does is a self-contained
implementation detail (walk `PATH`, filter to executable regular files,
dedup/sort) with no product-level decision underneath it worth pointing
at a spec for. This is what "focused on the task at hand" looks like —
use it as the reference point for the rest of the codebase, not the
exception.

### cli.rs: the struct doc comment is also the shipped `--help` text, and wasn't written as one
`#[derive(Parser)]` + `#[command(name = "zmenu", version, about)]` means
clap pulls the bare `about` text straight from the doc comment on `Cli`.
That comment currently reads "A GUI application launcher (play on
`dmenu` and `fzf`)." — this is not merely a contributor-facing note, it
is *the exact text a user sees* when they run `zmenu --help`. That
raises the stakes on the same problem flagged in the README review: it's
a lineage credit, not a description of what the tool actually does, so
the one line a user is most likely to read before anything else fails to
mention the feature that actually distinguishes zmenu from rofi/wofi/
fuzzel (inline argument help). A contributor editing this for "doc
clarity" could also easily not realize they're editing shipped CLI
output, not just a comment — nothing here flags that this doc comment
has a second, user-facing job. Contrast with the `clean_cache` field's
doc comment two lines down ("Delete all cached documentation (captured
--help output and its index)"), which *is* written like end-user help
text — clear, concrete, names what actually gets deleted — showing the
file's author could do this well and simply didn't apply the same care
to the outward-facing top-level description.

---
*Next: continue logging findings as remaining areas are reviewed.*
