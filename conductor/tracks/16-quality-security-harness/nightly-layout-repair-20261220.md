# Nightly forward-compatibility repair — 20 December 2026

## Observed failure

On head `1507b28dab3bb05743e6bb4eb7090c5bb8c88114`,
[Nightly job 156062420939](https://github.com/edithatogo/searchright/actions/runs/50577291440/job/156062420939)
installed Rust `1.103.0-nightly (1e69bab43 2026-12-19)` and ran the unchanged
`cargo +nightly check --workspace --all-targets --all-features`. It exited 101
because the denied `variant_size_differences` lint reported the 24-byte
`GreenChild::Node` variant at `third_party/noyalib/src/cst/green.rs:52`.
This was a compiler diagnostic, not a mutation-inventory or artifact failure.

## Bounded Track 16 repair

The vendored enum keeps its existing inline node and compact token fields. An
enum-local, reasoned allowance handles the relative layout heuristic, while
compile-time 24-byte ceilings enforce the actual storage budget for both whole
types. The documentation now distinguishes token payload size from enum stride.
The [fresh fork review](../../../verification/noyalib-fork/layout-review-20261220.md)
binds the source hashes, rationale and qualification limits.

The Nightly command, mutation workflow, full inventory, baseline requirements,
outcome validation and aggregation remain unchanged. All dependency manifests,
locks, optional features and existing approval files remain byte-identical.
This follow-up does not alter archived Track 16 acceptance, widen dependency
approval or claim that surviving mutants have been repaired.

## Validation boundary

The exact-source Rust 1.100.1 module probe retains 24-byte whole-type sizes and
passes with the size-ratio lint denied. Its temporary negative probes confirm
that an exceeded absolute ceiling and another oversized enum still fail. This
is supplemental evidence, not execution of the failed Rust 1.103 command. The
local locked fork-suite attempt stopped before compilation because exact cached
dependencies were unavailable. The fork review lists the existing parse/clone
tests and their separate-workspace execution boundary.

The PR scope check accepts the actual vendor source and review/note paths under
the existing single Track 16 declaration. Workflow hardening, toolchain pins,
source SBOM, Cargo-vet governance and whitespace checks pass. The source hash
inventory is regenerated with both new notes; 49 dependency, optional-feature
and approval inputs remain byte-identical. A separate assistant review found no
blocking issue in the exact source delta and evidence. New-head hosted
compilation, native tests, complete verification and complete mutation evidence
remain required. The live run on the previous head is preserved as evidence of
that head; it is not candidate qualification.

## Windows qualification follow-up

[Windows job 156078798088](https://github.com/edithatogo/searchright/actions/runs/50582585312/job/156078798088)
on published head `258a5eb34d068b1ad81ad30c7ea70522f3e29ea1` reached strict Clippy
with pinned Rust 1.97.1 and rejected the two `core::mem::size_of` calls as
unnecessary qualifications. This bounded repair uses the compiler's suggested
`size_of` spelling at those two sites, preserving both 24-byte ceilings and
every lint, workflow and dependency input.

The Rust 1.100.1 exact-source module probe reproduces both errors with
`-D unused_qualifications -D variant_size_differences` and passes after the
spelling change, retaining 24-byte whole-type sizes. Earlier failure and review
evidence remains above; the fork review binds the new source hash. New-head
pinned/native, full Nightly, complete verification and receiving checks remain
required. No mutation run was cancelled, restarted or treated as a pass.

## Rustdoc prerequisite reception

An ordinary merge receives [PR 872](https://github.com/edithatogo/searchright/pull/872)
at `6fd5371d308094ba70dc08118702a5748e9d79af`, source tree
`6e47c755b1c61e2ff8e0381b895cf60da7441399`, onto the corrected Nightly tree
`3d8a8c2df7b42a9fec2669e9bcdb272b1daec18c`. Both ancestries are retained.
The merge applied without conflicts; the source manifest is regenerated natively.

The Nightly workflow, mutation validator and its tests, corrected CST source and
fork review remain byte-identical. The inherited rustdoc repair changes the
shared CI and complete-verifier documentation step. Its docs branch becomes
PR 864's base so the reviewable diff retains this Nightly delivery unit. Earlier
full-verifier and native results remain historical; complete verification,
pinned native rustdoc, exact-head required checks and complete mutation evidence
remain receiving gates for the merged candidate.
