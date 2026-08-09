# zmenu — Pre-Release Checklist

Run through this list, in order, on a release's `release-X.Y.Z` branch (see docs/SCOPE.md §7 for
what's in each milestone) before it's considered ready. Each item should pass cleanly before
moving to the next — don't batch fixes across steps. Add new steps to the end as they come up;
note the release they were introduced for.

1. **`cargo check` — no warnings.** (Since 0.1.0.)
2. **`cargo clippy` — no issues.** (Since 0.1.0.)
