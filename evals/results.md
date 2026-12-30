# Results

## December 29, 2026

One large model, which had never seen Kariri, answered with only the guide and the errors of `kariri check`.

| Attempts | Tasks solved |
| --- | --- |
| 1 | 45 of 50 |
| 2 | 50 of 50 |

A review by hand of the 50 answers found that they do what was asked for one caller at a time. Five of them (28, 32, 33, 36 and 38) read a row and then write based on it, so two requests at the same moment can break the rule they enforce. The language had no way to prevent it then. It now has `atomic` and `unique`.

What failed on the first attempt, and what changed:

| Tasks | Mistake | Change |
| --- | --- | --- |
| 28, 32, 37 | `.or_fail("message", status: 404)`, like `fail` | `or_fail` now takes `status` |
| 41 | `x?.body?.len`, repeating `?.` | The guide explains that one `?.` skips the rest of the chain |
| 26 | Took `duration.days` for an Int | The guide says it is a Float |

What this does not prove yet: smaller models were not tested, the tasks are short, and the programs were checked but not run.
