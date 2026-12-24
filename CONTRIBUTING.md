# Contributing

Thank you for looking. What helps most is a report from a real workshop: what you cut, what the plan said, and what happened at the saw.

## Reporting a mistake

Use the [issue form](https://github.com/fabwaseem/kerfline/issues/new/choose). For a bad plan, add the parts list as CSV and the size of the sheets. Remove
clients' names first. Security problems go to [private reporting](SECURITY.md).

## Changing the code

1. For anything larger than a small fix, open an issue first, so that no work is wasted.
2. Set up as described in [Development](docs/DEVELOPMENT.md).
3. Keep to these rules:
   - Sizes are whole nanometres and money whole cents. No floating point in the plan.
   - The checker (`check.rs`) and the search share no code.
   - The page asks for nothing outside `commands.rs`. No network calls.
   - Messages say what happened and what to do next, in plain words.
   - New files start with the licence header. `node scripts/headers.mjs --fix` adds it.
4. Run the checks listed there, add a test, and add a line to `CHANGELOG.md`.

Your contribution is published under the same licence as Kerfline, AGPL-3.0-only. Everyone here follows the
[code of conduct](CODE_OF_CONDUCT.md).
