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

## Granular Agent Execution Playbook

Follow these step-by-step instructions to implement proof-carrying sub-document spans, entailment checking, and transitive retraction propagation.

### Task 1: Define Sub-Document Coordinate & Retraction Notice Contracts (`crates/searchright-contracts`)

1. **Target Files**:
   - `crates/searchright-contracts/src/document.rs`
   - `crates/searchright-contracts/src/study.rs`
2. **Contract Extensions**:
   - Reuse `DocumentSpan`, `DocumentEvidence` and extraction provenance for existing coordinates and source identity. Add only missing bindings below, with explicit schema compatibility.
   - In `crates/searchright-contracts/src/document.rs`:
     - `PdfBoundingBox`:
       - `page_number: u32` (1-indexed)
       - `x0_pt: f32`, `y0_pt: f32`, `x1_pt: f32`, `y1_pt: f32`
     - `ProofCarryingSpan`:
       - `doc_sha256: String` (digest of the original source artifact, such as a PDF)
       - `text_sha256: String` (digest of the exact retained UTF-8 text artifact)
       - Reference to extraction evidence binding both digests to the extraction backend/version and configuration
       - `byte_start: usize` (offset into the text artifact)
       - `byte_end: usize` (exclusive offset into the text artifact)
       - `verbatim_quote: String`
       - `quote_sha256: String`
       - `bbox: Option<PdfBoundingBox>`
     - `EntailmentVerdict`:
       - Enum variants: `Entailed`, `Neutral`, `Contradicted`, `Unverified`
     - `GroundedClaim`:
       - `claim_id: String`
       - `study_id: String`
       - `report_id: String`
       - `field_name: String` (e.g. `"sample_size"`, `"primary_endpoint_hr"`, `"blinding_method"`)
       - `extracted_value: String`
       - `supporting_span: ProofCarryingSpan`
       - `entailment_verdict: EntailmentVerdict`
       - `entailment_score_bps: u16` (`0..=10000` basis points)
   - In `crates/searchright-contracts/src/study.rs`:
     - `IntegrityNoticeKind`:
       - Enum variants: `Retraction`, `ExpressionOfConcern`, `Erratum`
     - `IntegrityNotice`:
       - `notice_id: String`
       - `target_doi: Option<String>`
       - `target_pmid: Option<String>`
       - `kind: IntegrityNoticeKind`
       - `published_date: String`
       - `source_authority: String` (e.g. `"retraction_watch"`, `"crossref_update"`, `"pubmed_erratum"`)
     - `SynthesisQuarantineFlag`:
       - `study_id: String`
       - `triggering_report_id: String`
       - `notice: IntegrityNotice`
       - `affected_claim_ids: Vec<String>`
       - `requires_human_adjudication: bool`
3. **Verification Command**:
   - `cargo test --locked -p searchright-contracts`

### Task 2: Implement Byte-Slice & Entailment Verifier (`crates/searchright-citeweft`)

1. **Target Files**:
   - `crates/searchright-citeweft/src/lib.rs`
2. **Verification Boundaries to Implement**:
   - `verify_proof_carrying_span` must receive or resolve the original source bytes, retained text bytes and verified extraction evidence binding them:
     - Match the source digest to `doc_sha256` and the retained text digest to `text_sha256`; verify their extraction-evidence relationship. Two independently supplied hashes do not establish that relationship.
     - Apply offsets to the exact retained UTF-8 text, not to compressed PDF bytes. Do not normalize, reflow or otherwise change text after computing its digest.
     - Check `byte_start < byte_end <= text_bytes.len()`, UTF-8 boundaries and exact byte equality with `verbatim_quote`; verify its `quote_sha256`.
     - Validate finite bounding-box coordinates, page bounds and the coordinate convention against extraction evidence. A geometrically valid box alone does not prove that a quote came from that page.
   - Keep literal consistency checks distinct from `verify_claim_entailment`:
     - Numeric/term mismatches and negation checks may reject or flag a claim. Their success cannot alone establish `Entailed`; matching tokens can refer to different subjects, outcomes or relations.
     - Bind an entailment result to the exact claim and verified span, verifier method/model/configuration and evaluated threshold. Support `Entailed`, `Neutral`, `Contradicted` and `Unverified`; unavailable or unqualified verification must remain `Unverified` or fail admission.
     - A score/verdict supplied inside `GroundedClaim` is not self-authenticating. The full evaluated entailment gate remains required; byte matching and literal consistency are only prerequisites and do not grant final research authority.
3. **Unit Tests to Add**:
   - Test off-by-one/out-of-range offsets, split UTF-8 characters, altered quotes and altered retained text fail closed, including changed extraction text with unchanged original PDF bytes.
   - Test numeric mismatch (e.g. `n=450` against `enrolled 405 patients`) fails the consistency check. Shared numbers/terms with different subjects, relationships or negation must not become entailment solely through token matching.
   - Test unavailable or mismatched verifier evidence cannot admit an `Entailed` claim; exercise all verdicts on labelled cases with declared thresholds. Report byte-integrity results separately from semantic-verification performance.
4. **Verification Command**:
   - `cargo test --locked -p searchright-citeweft`

### Task 3: Implement Transitive Retraction Poisoning Graph (`crates/searchright-study` & `crates/searchright-living`)

1. **Target Files**:
   - `crates/searchright-study/src/lib.rs`
   - `crates/searchright-living/src/lib.rs`
2. **Functions to Implement**:
   - `pub fn propagate_integrity_notices(studies: &[StudyAggregate], claims: &[GroundedClaim], notices: &[IntegrityNotice]) -> Vec<SynthesisQuarantineFlag>`:
     - Match each `IntegrityNotice` by normalized DOI or PMID against every `Report` linked inside `studies`.
     - Whenever a report matches a `Retraction` or `ExpressionOfConcern`, quarantine the parent `StudyAggregate`, collect all `GroundedClaim` IDs derived from that report or study, and emit a `SynthesisQuarantineFlag` with `requires_human_adjudication: true`.
     - Never silently delete the retracted report; preserve the historical inclusion record alongside the quarantine flag so PRISMA living flow charts can report `"Studies retracted post-inclusion (n = k)"`.
3. **Unit Tests to Add**:
   - Test a multi-report study (1 primary trial report + 1 follow-up subgroup report): when the primary trial report receives a `Retraction` notice, verify the parent study and all claims anchored to it are flagged in `SynthesisQuarantineFlag`, while unrelated studies remain unflagged.
4. **Verification Command**:
   - `cargo test --locked -p searchright-study -p searchright-living`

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
