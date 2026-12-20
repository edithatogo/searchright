# Document confidence regression coverage — 20 December 2026

## Observed gap

The Nightly mutation run on `1507b28dab3bb05743e6bb4eb7090c5bb8c88114`
reported two surviving changes to `validate_confidence` in
`crates/searchright-contracts/src/document.rs`:

- [Shard 2, job 156062421234](https://github.com/edithatogo/searchright/actions/runs/50577291440/job/156062421234)
  replaced the helper body with `Ok(())`.
- [Shard 3, job 156062421453](https://github.com/edithatogo/searchright/actions/runs/50577291440/job/156062421453)
  replaced the finite/range rejection condition's `||` with `&&`.

The existing document unit-test fixture contained no references or callouts, so
those tests did not reach either confidence-validation call. The authoritative
[document-evidence schema](../../../contracts/json-schema/document-evidence.v1.schema.json)
allows an absent confidence and includes both endpoints of the interval from
zero to one. The Rust validator also requires a supplied value to be finite.

## Bounded Track 16 change

The new [public-contract integration tests](../../../crates/searchright-contracts/tests/document_confidence.rs)
construct a valid document with one reference and one linked callout. Four tests
exercise 18 cases through `DocumentEvidence.validate`: eight acceptance cases
cover absent values, zero, an interior value and one; ten rejection cases cover
finite values immediately below zero and above one, NaN and both infinities.
Each field is varied independently while the other remains valid at `0.5`.
Rejections require the exact typed invariant error for the reference or callout
confidence field, so an unrelated fixture error cannot satisfy the assertion.

The production validator, schema, manifests, lockfiles, dependency approvals,
workflows and mutation inventory are unchanged. This delivery is stacked on
PR864 head `4db1a2369d59748e9022c033f6e2242e49e11b41`, whose tree is
`3d8a8c2df7b42a9fec2669e9bcdb272b1daec18c`, and is limited to this confidence gap.
An independent agent source review found no material blocker in the test source
with SHA-256 `11d5017808db153cd96b815ef537019e4586d0415abd3763d06c2de695fe8b1f`.

## Validation boundary

The available local compiler is Rust 1.100.1
`20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`; the pinned Rust 1.97.1 was not
available in the inspected toolchains. The existing 1.100.1 formatter accepted
the test file, with warnings for the repository's nightly-only formatting
options.

The targeted command was
`cargo test --package searchright-contracts --test document_confidence --locked --offline`.
Three attempts using existing offline caches stopped before compilation: the
first lacked `schemars`, the second lacked the locked CiteWeft Git checkout, and
a task-owned combination of those existing caches lacked `blake3` metadata.
No dependency was downloaded and no locked input was changed. No native test
pass or caught-mutant result is claimed.
These attempts preceded the parent compiler repair. The confidence test source,
production document validator and `Cargo.lock` remain byte-identical after the
ordinary merge of that corrected parent; no fresh native execution is claimed.

The candidate record retains the exact commands, environment, input and log
hashes, source review, generated inventory checks and clean-tree static-harness
result. Pinned native tests, Clippy, complete `scripts/verify.sh`, required
receiving checks and new-head mutation evidence remain outstanding. Passing
these focused tests will establish only their stated confidence cases, not
resolution of other survivors in the historical mutation run.
