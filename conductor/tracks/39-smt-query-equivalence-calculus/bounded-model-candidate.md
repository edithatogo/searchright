# Track 39 candidate: bounded literal-field model analysis

Status: bounded model candidate; native checks and source review passed;
required hosted admission gates remain pending. Prepared 2026-12-16
against dependency candidate 3709e7b03f5485bc0d49b5fccd908b6a85c46f3d.

Candidate admission metadata is preserved in
[bounded-model-candidate.json](bounded-model-candidate.json). This record describes
this increment only. Generated `plan.md` and `evidence.json` continue to mirror
the canonical roadmap without hand-edited candidate fields.

This increment advances SR-095 within the original Track 39. It does not replace
the original specification, close an acceptance assertion, adopt #810's narrowed
scope, or authorize a cross-provider translation. The track retains its full
vocabulary, proximity, document-witness, receipt, recall-safety and expert-evidence
requirements.

## Candidate surface and claim boundary

The neutral contracts add SemanticRelation, LiteralFieldModelProof,
LiteralFieldPredicate, QueryModelCounterassignment and resource usage. These are
candidate types; existing canonical wire schemas are unchanged.

The core analyze_query_equivalence function consumes existing QueryExpr and
SearchTerm values. It returns a complete model proof or QueryEquivalenceError.
QueryCompiler::analyze_translation_model compares portable strategy expressions
after rejecting actual restrictions. Dialects and workflow metadata do not
supply provider-semantic evidence.

The helper leaves CompiledStrategy, TranslationFidelity, warnings, loss_codes and
review_required unchanged. Even Equivalent cannot dismiss a degraded provider
rendering or expert-review requirement. The regression suite checks a title
predicate whose Crossref rendering retains field-loss diagnostics alongside a
model-equivalent result.

## Explicit model

Primitive variables are independent membership predicates for exact text in
Title and Abstract. TitleAbstract and multiple supported fields lower to their
union. This constraint applies throughout the graph, including negation and
both directional differences: Title(X) AND NOT TitleAbstract(X) reduces to false.

And/Or retain Boolean meaning. QueryExpr::Not is binary set difference: include
AND NOT exclude. Text is an opaque label preserved exactly, including case,
whitespace and Unicode normalization form. The model infers no tokenisation,
stemming, substring or phrase matching from the label.

Unsupported input returns an explicit unproven/error outcome: proximity,
controlled vocabulary/explosion, phrase/truncation flags, implicit or other
fields, and strategy dates/languages/publication types/filters. Identical
unsupported queries remain unsupported. An unrelated contradiction cannot hide
an unsupported child. Invalid contracts and exhausted budgets produce no proof.

The source-only and target-only differences determine Equivalent,
BroadenedSuperset, NarrowedSubset or Incomparable within this model. They do not
establish actual provider recall or methodological safety.

Each nonempty difference supplies the false-before-true lexicographically first
complete Boolean assignment. The original IR is separately interpreted to check
its source/target direction. These are counterassignments, not pseudo-documents,
retrieved records or provider-semantic witnesses. No vocabulary authority,
document realizability or expert approval is invented. Structural validation of
a serialized proof is not proof verification; reproduce it against the original
expressions with the analyser.

## Canonical graph and resource bounds

The arena has false/true terminals, a unique table keyed by (variable, low, high),
Shannon reduction when low equals high, and memoized AND/OR/difference.
Variable order is sorted exact UTF-8 text, then Title before Abstract.

BLAKE3 roots use the domain
evidence-search/literal-field-membership/v1/robdd/blake3. Branch encodings contain
a branch tag, field tag, little-endian u64 text length, exact UTF-8 text and
low/high child digests; terminals have distinct Boolean tags. No allocation IDs
or variable indices enter the hash. Root identity survives different partner
queries and arenas. The hash commits to this model, not a provider theory.

Both inputs share all limits, counting repeated input text twice. Iterative
preflight bounds shape/text before recursive lowering, term validation or
hashing, and rejects wide child lists before allocating traversal storage.

| Resource | Default | Hard ceiling |
| --- | ---: | ---: |
| Combined expression nodes | 2048 | 4096 |
| Depth, root at one | 64 | 128 |
| Combined predicate-text bytes | 65536 | 262144 |
| Primitive variables | 64 | 128 |
| BDD nodes, including terminals | 8192 | 32768 |
| Work units | 250000 | 1000000 |

Work charges cover visits, graph operations, digests and assignment traversal,
plus 64-byte text blocks during input processing and hashing. Node/work ceilings
bound unique/apply caches. BudgetExceeded never supplies an approximate relation.

## Mapping to the original assertions

| Assertion | Candidate contribution | Original acceptance still open |
| --- | --- | --- |
| T39-A001 | Bounded canonical ROBDD and literal field union | Vocabulary/explosion trees and full predicate semantics |
| T39-A002 | Explicit rejection of unsupported theories | Relational proximity, dates and publication-type theory |
| T39-A003 | Four directional model relations | Provider-semantic subsumption and expert recall interpretation |
| T39-A004 | Complete deterministic Boolean counterassignments | Realizable minimal document witnesses with evidence |
| T39-A005 | Compiler model-analysis helper preserving losses/review | Proof/witness attachment to every cross-provider receipt and recall-policy enforcement |

No original assertion is marked complete by this candidate.

## Source and validation record

Implementation: neutral contracts equivalence.rs and exports; core bdd.rs,
equivalence.rs, compiler.rs and exports. Tests: core tests/query_equivalence.rs.

A separate set interpreter checks all 2704 pairs of 52 small formulas against all
eight assignments of an independent three-variable universe. The suite also
covers recursive properties, absorption/distributivity/relative De Morgan laws,
field-union constraints, stable roots across arenas, exact text identities,
invalid/unsupported inputs, shared/hard budgets, depth/width bounds, proof
serialization and preservation of compiler loss/review output.

Initial source preservation: git diff --check passed. Native formatting,
compilation, Clippy, tests and repository consistency checks are recorded below
when complete. Required hosted gates and independent review remain necessary
before admission.

The executor reset during preparation and deleted /tmp. Source was recovered
from tool history and preserved in Git. This explains the interrupted initial
validation; it supplies no substitute evidence. Dependencies, Cargo Vet
approvals and required gates remain unchanged.

### Initial native and source checks (2026-12-16)

Executed with Rust 1.97.1 (8bab26f4f 2026-07-14), using the coordinated minimal
runtime, one build job, debug information disabled and incremental builds off:

- cargo fmt -p evidence-search-core -p evidence-search-contracts: passed.
- cargo test --locked -p evidence-search-core --test query_equivalence: passed,
  13 tests including 2704 exhaustive formula pairs and recursive property cases.
- cargo clippy --locked -p evidence-search-core -p evidence-search-contracts
  --tests -- -D warnings: exit 0. Existing configuration warnings remain for the
  clippy.toml/Cargo.toml MSRV mismatch and unknown clippy::assert_is_empty lint;
  no new lint allowance or gate change was made.
- python scripts/validate_repository.py: passed, zero errors.
- python scripts/check_roadmap_coverage.py: passed, 45 tracks/100 requirements.
- python scripts/check_traceability.py: passed, 235 assertions/45 tracks.
- git diff --check: passed.

The initial native compile exposed a missing usize annotation in the root-hash
accessor; the correction and subsequent lint fixes precede the successful runs.
These checks verify the bounded model candidate only. Integrated validation and
source review follow below; required hosted gates remain pending before admission.

### Integrated base and independent review (2026-12-16)

Merged 37237380b4ce43029eb2b0ac98557df1db7cb5b4, the combined dependency,
recovery and retained-source-verification candidate, without rewriting history.
The only merge conflict was the generated source manifest; it was regenerated.
Core RecoveryReservation, source_request_digest and verify_source_receipt_inputs
exports and neutral transcript exports remain present alongside the new model API.

Repeated on the combined tree:

- cargo fmt -p evidence-search-core -p evidence-search-contracts -- --check:
  passed.
- cargo test --locked -p evidence-search-core --test query_equivalence: passed,
  all 13 tests, zero failures or ignored tests.
- cargo clippy --locked -p evidence-search-core -p evidence-search-contracts
  --tests -- -D warnings: exit 0, with only the existing configuration warnings
  described above.
- python scripts/generate_source_hash_manifest.py --check: passed, 2744 tracked
  source files.
- git diff --check: passed.

An independent read-only agent review found no blocking issue in directional
difference, ordered unique-node construction, predicate-bound root hashes,
complete false-first assignments, separate IR interpretation, bounded preflight
arithmetic/resource ceilings, the compiler helper, or independent tests. This
is source review of the declared model; it supplies no human expert acceptance,
provider theory, document-realizability evidence, or completed Track 39 assertion.

The proposed diff against this integrated base contains only Track 39 source,
tests, its candidate narrative and metadata, and the generated source manifest.
