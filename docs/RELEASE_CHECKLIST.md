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
