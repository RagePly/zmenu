# zmenu — Pre-Release Checklist

Run through this list, in order, on a release's `release-X.Y.Z` branch (see docs/SCOPE.md §7 for
what's in each milestone) before it's considered ready. Each item should pass cleanly before
moving to the next — don't batch fixes across steps. Add new steps to the end as they come up;
note the release they were introduced for.

1. **`cargo check` — no warnings.** (Since 0.1.0.)
2. **`cargo clippy` — no issues.** (Since 0.1.0.)
3. **`cargo test` — full suite passes.** (Since 0.1.0.) Skippable if the crate has no unit
   tests at release time (confirm with `cargo test`, don't just assume from a quick grep) — but
   check every release, since that'll stop being true eventually and this step needs to actually
   run once it does.
4. **Verify project documentation — scoped to `README.md` for 0.1.0.** (Since 0.1.0.) Confirm
   the project description is current, install instructions work (`git clone` + `cargo install
   --path .`), and the milestone list (short, topical names, 1.0.0 excluded — it's a catch-all,
   not a topical milestone) has each entry's status (done/in-progress/planned) up to date. If
   this step's scope grows beyond `README.md` in a later release, update this line to say so.
5. **`Cargo.toml`'s `version` matches the release tag.** (Since 0.1.0.)
