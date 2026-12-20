# Reusable workflow timeout qualification — 20 December 2026

## Failure and scope

[PR 867's static job](https://github.com/edithatogo/searchright/actions/runs/50494680399/job/155804776955)
rejects its reusable caller because the checker requires `timeout-minutes` on
every job. GitHub assigns execution settings to the called workflow: the
[current supported caller keywords](https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations#supported-keywords-for-jobs-that-call-a-reusable-workflow),
checked on 20 December 2026, include `cache-mode` and exclude
`timeout-minutes`, `runs-on` and `steps`. Adding a caller timeout or an
undeclared timeout input would not be a valid repair.

This bounded Track 16 change corrects static validation. It does not add or
activate PR 867's maintenance workflow, modify that PR's ownership declaration,
change any dependency or approval, or promote the archived track's evidence.

## Exact source qualification

The only admitted reusable reference is
`edithatogo/repository-standards/.github/workflows/reusable-merge-conflict-reconcile.yml@3723466f0686592669a08f1d5f0df8f0b5e0cfa0`.
That producer revision was received through
[repository-standards PR 606](https://github.com/edithatogo/repository-standards/pull/606).
Its prior consumer qualification was for Digital Equity; it is not treated as
SearchRight runtime receiving evidence.

The inert snapshot in `verification/workflows/` retains the exact 3,496 source
bytes: Git blob `d63877df190fcf1fc0ab3e91d91c70144d552582` and SHA-256
`742ec8df3eca6ccb9685eab3995240d61cd003f0597d277c05e56e9ebff90653`.
The callee has one `reconcile` job with a 12-minute timeout on the standard
`ubuntu-24.04` runner. Its permissions are read-only; checkout credentials are
not retained, action references are immutable and the only input is the exact
`standards_revision` matching the caller's pin.

The qualification catalogue binds the source bytes, full workflow revision,
fixed inputs, complete job set, individual timeout and maximum timeout.
Unknown or unpinned callees, missing or changed snapshots, added or unbounded
jobs, overlong timeouts, undeclared or changed inputs, nested unqualified
workflows and unsupported caller keys fail. Qualified callers retain explicit
`cache-mode: none`, read-only token permissions and no forwarded secrets.
Executable jobs keep their existing timeout, checkout, write-authority,
installation and curl-to-shell controls. The same executable controls are
applied to the reviewed callee source, including immutable action pins.

## Evidence and remaining gates

The [source qualification record](../../../verification/receipts/track-16-reusable-workflow-source-qualification-20261220.json)
binds the original caller at SearchRight commit
`8327fab96a513a40700407f18036d4132efe62dc`, the original checker and the candidate.
A local replay of those exact caller bytes fails under the original checker and
passes under the corrected checker. Both snapshots are outside executable
workflow directories; validation makes no network request and runs neither
workflow.

All 24 focused regressions pass, including source, input, timeout and authority
negative cases; eight existing Track 16 governance tests also pass. Native
generated source inventories are checked separately during candidate admission.
Full candidate verification and required hosted checks remain necessary. Static
source qualification does not establish GitHub runner execution, producer
services, reconciliation results, rollout, or merge success.

## Rustdoc prerequisite integration

An ordinary merge receives [PR 872](https://github.com/edithatogo/searchright/pull/872)
at `6fd5371d308094ba70dc08118702a5748e9d79af`, qualified source tree
`6e47c755b1c61e2ff8e0381b895cf60da7441399`, onto PR 869's reviewed reusable-policy
tree `9237edc5c210154cc9bc851cef78e705ac75373f`. Both ancestries are retained.
The only conflict was the generated source manifest, resolved by regeneration.

The checker, its 24 regressions, the exact callee snapshot and qualification
catalogue remain byte-identical. PR 869 receives the docs branch as its base so
its reviewable diff remains the reusable-policy delivery unit. The inherited
[rustdoc repair](rustdoc-output-collision-20261220.md) changes the complete
verifier's documentation step; an earlier full-verifier result cannot qualify
this merged candidate. Native rustdoc, complete verification and exact-head
required hosted checks remain receiving gates.
