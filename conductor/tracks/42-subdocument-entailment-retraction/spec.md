# 42: Search provenance, integrity notices and independent evidence packages

## Objective

Searchright owns systematic search and provenance-rich CSL-JSON corpus. Sourceright reconciles references; CiteWeft extracts; ASReview screens; pybibx/bibliometrix/VOSviewer/tobac/voiage analyse.

- Reference-field provenance and rights sidecars with source observation links
- Deterministic manifest of native query, source, CSL, sidecar, code and environment revisions
- Correction, withdrawal and retraction notices, without changing downstream conclusions
- Independent preserved-input replay and missing/tampered asset rejection
- Evaluate RO-Crate compatibility, optional TLSNotary and OpenLineage

## Scope

- **42.1** Reference-field provenance and rights sidecars with source observation links
- **42.2** Deterministic manifest of native query, source, CSL, sidecar, code and environment revisions
- **42.3** Correction, withdrawal and retraction notices, without changing downstream conclusions
- **42.4** Independent preserved-input replay and missing/tampered asset rejection
- **42.5** Evaluate RO-Crate compatibility, optional TLSNotary and OpenLineage

## Requirements owned

`SR-098`

## Acceptance contract

- All source deliverables exist, are contract-linked and pass the named network-free checks.
- Higher evidence is promoted only by current reproducible receipts at the claimed level.
- Remote, downstream, human and publication work remains approval-gated and reversible.
- Safety, privacy, migration, support and public-claim boundaries are reviewed.

## Scope Reconciliation

The earlier sub-document extraction, PDF bounding-box, entailment checking (`searchright-citeweft`), and transitive synthesis quarantine playbook previously recorded here is superseded by `conductor/refinements/38-44-search-scope-20261110.json`. Under that authoritative scope split:

- Document extraction and entailment belong to CiteWeft.
- Canonical reference verification belongs to Sourceright.
- Track 42 owns reference-field provenance and rights sidecars (`42.1`), deterministic evidence manifests (`42.2`), non-mutating correction, withdrawal, and retraction integrity notices (`42.3`), preserved-input replay and missing/tampered asset rejection (`42.4`), and RO-Crate/PROV-O/TLSNotary/OpenLineage evaluation (`42.5`).

## Out of scope

Claims or capabilities owned by later evidence gates remain explicit blockers rather than inferred completion.
## Implementation ownership

- `crates/searchright-provenance/src/lib.rs`
- `crates/searchright-living/src/lib.rs`
- `crates/searchright-interchange/src/csl_corpus.rs`

## Acceptance and exclusions

Document extraction stays with CiteWeft, canonical reference verification with Sourceright.

Source-level planning is not compiler, authorised live, real-consumer or independent methodological evidence. Screening/stopping, extraction/entailment and VOI remain with their downstream owners; track closure requires verified acceptance.

### 42.1: Reference-field provenance and rights sidecars with source observation links

**Prerequisites:** 40.2/38.5; fail unresolved identities and restricted disclosures.

**Acceptance command:** `cargo test --locked -p searchright-provenance`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 42.2: Deterministic manifest of native query, source, CSL, sidecar, code and environment revisions

**Prerequisites:** 42.1; cross-platform content and tamper tests.

**Acceptance command:** `cargo test --locked -p searchright-provenance`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 42.3: Correction, withdrawal and retraction notices, without changing downstream conclusions

**Prerequisites:** 42.2; notification propagation tests.

**Acceptance command:** `cargo test --locked -p searchright-living`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 42.4: Independent preserved-input replay and missing/tampered asset rejection

**Prerequisites:** 42.2–3; non-author verifier fixture.

**Acceptance command:** `./scripts/verify.sh`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 42.5: Evaluate RO-Crate compatibility, optional TLSNotary and OpenLineage

**Prerequisites:** 42.4; independently validated versions and no fabricated proof.

**Acceptance command:** `python scripts/validate_repository.py`.

**Verification:** Pending exact-head acceptance and applicable external evidence.


Follow `conductor/refinements/38-44-search-scope-20261110.json` for task identity and sequence. Do not advertise an untested source or research result.
