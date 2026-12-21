# Follow-up review

From the repository root, use `node benchmarks/workbench-public/reconcile.mjs`.
The first text result and the JSON field `current` contain the follow-up.
The original three cases retain their earlier cutoff in `items`. Use
`--question` with the follow-up ID and `--json` to inspect just this case.

The first pass uses [the local question](input.json). It compares independently
annotated public observations. [The review](record.json) records the newer
evidence, precise source locations, remaining limits and reopening condition.
The SHA-256 fingerprints in [pins.json](pins.json) bind both files. No reply
is necessary for the calculations. A reviewed external challenge contributes
a separate disposition. It cannot supply missing data or count as another trial.

Run `node --test benchmarks/workbench-public/selective/check.test.mjs` to check
this addition. Numeric source transcriptions are checked against the published
tables during review. The offline checks address consistency, calculation and
scope. They cannot authenticate new source content. Preserve earlier editions
when a source changes. No registry response, article or participant data is
redistributed. Third-party material retains its own terms.

For a new question, follow [the local workflow](../local/README.md). Workbench
remains optional. Repeated evidence from a recorded challenge is held locally.
No command sends a request.

## Timing and component denominators
Run `node clock.mjs` from here to replay the incremental comparison in
[trial.json](trial.json). All times are milliseconds. For the ACS analysis,
`node study.mjs berg.html` checks the exact public PMC HTML edition and
extracts the Table 3 denominators. Updated HTML requires renewed review.
