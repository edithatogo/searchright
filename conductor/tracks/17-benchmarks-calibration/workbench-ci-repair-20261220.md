# Workbench historical-text CI repair — 20 December 2026

The public teaching archive in PR #866 failed repository text hygiene because
two recorded prompts omit a final newline. `audit-question.txt` is bound by the
edition's `FROZEN.sha256`; `correction.txt` is bound by its `SHA256SUMS`. Both
files are also covered by the public export's root checksum inventory. The
archive's local instructions require earlier experiments to remain frozen.
Appending a newline and replacing those historical digests would rewrite the
recorded inputs.

The validator now preserves only these two exact path-and-SHA256 identities for
the final-newline rule. It rejects changed or missing historical bytes, including
an appended newline, and continues checking trailing whitespace and placeholders.
The same bytes at any other path and new files in the same directory still need
a final newline. No archived prompt, answer, label, observation, licence or
checksum file is changed. Eight focused regressions exercise these boundaries.
The generated repository source inventory is refreshed from the actual candidate.

This repair follows the failed static job
[155796634219](https://github.com/edithatogo/searchright/actions/runs/50492063363/job/155796634219).
The candidate receives the current main revision through an ordinary merge; its
main-relative change remains the public teaching archive and bounded CI repair.

The separate privacy job
[155796633679](https://github.com/edithatogo/searchright/actions/runs/50492063388/job/155796633679)
still needs its four exact source findings reviewed and qualified through the
shared producer. No privacy or secret rule, severity, review registry or scanner
pin is changed here. Source-role inspection links the three identifier findings
to two public publication identifiers and the numerical finding to a published
hazard ratio and confidence interval. Those observations alone do not replace a
native scanner identity replay or protected producer and consumer admission.

The existing sealed-case identifiers do not occur in the public export, and the
current methodology and benchmark-governance checks pass. These checks do not
make the archive an eligible unseen evaluation set. Its supplied teaching keys,
historical answers and review records must remain unavailable to a system being
evaluated; the local research instructions continue prohibiting reuse of old
answers to construct a new baseline. No benchmark, scientific, clinical,
screening, release or publication acceptance is inferred from this CI repair.

## Shared Rust documentation receiving — 20 December 2026

This candidate receives the shared documentation repair in
[PR 872](https://github.com/edithatogo/searchright/pull/872), published at
`6fd5371d308094ba70dc08118702a5748e9d79af`, through an ordinary merge.
The imported helper, regression tests, CI command and complete verifier command
retain the shared parent's bytes and preserve both workspace and CLI rustdoc
outputs. All 669 public Workbench archive paths, modes and bytes are preserved;
the exact historical-text validator, its eight regressions and existing privacy
scanner pin remain unchanged.

Only the source manifest is regenerated for the combined tree. Existing
evidence remains tied to its original revision; native documentation, the
complete verifier and required receiving checks remain pending for the new
candidate. This merge does not adopt a new shared privacy producer or qualify
the outstanding Workbench findings.

## Restore recorded inputs after main reception — 21 December 2026

The main reception at `1768a2ac01ff81770779f259ffcc9cd6e720ae27` appended one
newline to each of the two recorded input files. Three frozen-text regressions
failed in [CI run 50719017063](https://github.com/edithatogo/searchright/actions/runs/50719017063),
and the Reliability policy rejected the same changed identities. The repair
restores the original 2,323-byte question and 800-byte correction. The validator,
its eight regressions and the archive checksum declarations remain unchanged.

All 667 other current archive blobs and modes are preserved, including ten
later received changes that distinguish this tree from the original export.
The resulting Workbench subtree is `0d74026dc37b92926427ab437cccf71ffe9ae4c6`.
No historical answer was used to construct a new evaluation baseline. The
candidate record and receiving checks remain attached to
[PR 872](https://github.com/edithatogo/searchright/pull/872); earlier verification
receipts retain their original source scope.
