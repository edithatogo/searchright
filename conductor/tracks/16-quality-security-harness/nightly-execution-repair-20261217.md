# Nightly mutation execution repair — 17 December 2026

## Scope and evidence boundary

This is a bounded follow-up to Track 16's archived implementation evidence. It
does not change the track's generated plan, metadata, acceptance status, security
approvals or release claims. The candidate is based on `main` commit
`444c5199c0887c0259fe47c3d2545b5c6b877d6d`.

The failed [Nightly run 49686310982](https://github.com/edithatogo/searchright/actions/runs/49686310982)
was interrupted before a complete mutation assessment. Its previously captured
log reported 4,428 discovered mutants and at least 132 missed mutants before
runner shutdown. The missed count is a lower bound from an incomplete run, not a
complete survivor inventory. The workflow already had an `if: always()` artifact
upload and a 180-minute job timeout; adding that condition or assuming the job
reached its configured timeout would not explain the observed truncation.

## Implementation

`.github/workflows/nightly.yml` now partitions the complete native inventory over
32 deterministic round-robin shards, numbered 0 through 31, with at most four
jobs running concurrently. `fail-fast: false` permits all shards to retain their
evidence when another shard fails. Each shard keeps the existing workspace
scope, two mutation workers and 120-second mutant test timeout, pins Rust 1.97.1
and cargo-mutants 27.1.0, and explicitly runs its baseline. No source, mutation or
test is sampled, excluded, waived or made advisory.

A 45-minute command timeout, 47-minute execution-step timeout and 75-minute job
timeout leave time for local assessment and artifact upload after normal command
expiry. These budgets bound individual attempts; they cannot guarantee execution
or final upload after runner loss, cancellation or an external interruption. The
initial shard plan is uploaded before execution so an interrupted attempt can
still leave its expected inventory. Missing final evidence remains a failure.

`scripts/check_mutation_evidence.py` captures both the full native inventory and
the selected shard, verifies `full[index::count]`, and binds them to the checkout,
Cargo.lock, tool versions, workflow run and attempt. It preserves native exit
failure and independently validates native JSON, successful baseline, phases,
per-scenario logs and mutant diffs, counters, completion marker and exact-once
outcomes. Missed mutants, timeouts, missing outcomes, failed or skipped baselines,
signalled or other unclassified termination, malformed evidence and incomplete
execution all remain failures.

The aggregation job requires the full shard matrix and rechecks raw evidence
instead of trusting each shard's assessment. It compares inventories and tools
across shards and requires their union to cover the full inventory exactly once.
Artifacts are unique to shard and attempt. A failed-job rerun can reuse completed
shards from an earlier attempt of the same workflow run and commit, but a newer
partial attempt cannot fall back to that shard's older successful result. A
failed or cancelled GitHub matrix also prevents aggregate success.

## Validation

The following local checks passed on the implementation candidate:

- `python3 -m unittest discover -s tests -p test_mutation_evidence.py -v` — 33
  regressions covering native outcome boundaries, missing and duplicate
  inventory members, retained evidence, interruption, exact command scope,
  cross-run mixing, failed-job reruns and workflow failure behavior.
- `python3 -m unittest discover -s tests -p test_quality_security_harness_governance.py -v`
  — five existing Track 16 governance tests.
- `python3 scripts/check_workflow_hardening.py` — passed.
- `python3 scripts/check_toolchain_manifest.py` — passed; the existing tool pins
  are unchanged.
- `git diff --check` — passed.

No Rust compilation or native cargo-mutants run was performed for this bounded
local change. Native execution, hosted artifact compatibility, the complete
matrix, `scripts/verify.sh`, required hosted admission checks and post-merge
verification remain unrun. The source SBOM and source hash inventory were regenerated and checked during
final candidate preparation; the SBOM required no content change. The existing missed mutants require their
own complete evidence and test repairs; this execution repair does not claim
they are caught, that Nightly passes, or that security or release admission is
complete.

## Native format and behavior sources

The implementation and fixtures use the actual cargo-mutants 27.1.0 source:

- [Shard selection](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/shard.rs)
  and [command options](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/main.rs).
- [Mutant serialization](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/mutant.rs),
  [listed inventory](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/list.rs)
  and [output directory](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/output.rs).
- [Outcome serialization and exit decisions](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/outcome.rs)
  and [process termination](https://github.com/sourcefrog/cargo-mutants/blob/v27.1.0/src/process.rs).

The independent termination check also covers the upstream
[signalled-build exit-status issue](https://github.com/sourcefrog/cargo-mutants/issues/670).
Its existence is not treated as permission to accept unclassified outcomes.
