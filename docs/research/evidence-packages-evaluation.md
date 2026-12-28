# Track 42.5 Evaluation: RO-Crate 1.3, W3C PROV, TLSNotary, and OpenLineage

**Status:** Source-level technical evaluation (`RetainBaseline` for Rust workspace
dependencies; no new crates added). Cross-linked with
[evidence-packages.md](evidence-packages.md). `Cargo.lock` and all `Cargo.toml`
manifests remain frozen under `cargo-vet` governance (`SR-20261226-232`).
Exact-head Rust compilation, hosted CI, and independent external validator
execution remain open gates. No benchmarks, wall-clock latencies, RSS numbers,
or cryptographic proofs are fabricated or extrapolated in this document.

## 1. RO-Crate 1.3 & Process Run Crate Compatibility

Building on the minimal standards profile in
[evidence-packages.md](evidence-packages.md), Searchright targets
[RO-Crate 1.3](https://www.researchobject.org/ro-crate/specification/1.3/) as
its primary research-object metadata container and aligns execution descriptions
with the [Process Run Crate](https://www.researchobject.org/workflow-run-crate/)
profile without adopting heavier workflow-provenance layers prematurely.

### Conformance Gaps Fixed in `crates/searchright-provenance/src/manifest.rs`

`build_compliant_ro_crate_1_3` addresses the structural and semantic gaps
identified in the initial exporter:

- **Root Data Entity (`./`) `datePublished` and contextual `license`:** The
  root `./` `Dataset` declares `datePublished` from package metadata and links
  `license` to an explicit contextual metadata-only `CreativeWork` node. This
  satisfies RO-Crate root metadata requirements without inventing or broadening
  rights claims over underlying bibliographic records, abstracts, or restricted
  full text.
- **Receipt cardinality vs. byte length (`numberOfItems` vs. `contentSize`):**
  Search receipts record retrieved record counts using `numberOfItems` rather
  than misusing `contentSize`.
- **Byte-length `contentSize` restricted to local `File` entities:**
  `contentSize` is emitted strictly as an integer byte count on local `File`
  entities whose payload bytes are actually packaged in the crate.
- **Reference-only asset descriptors (`CreativeWork`):** Unbundled or restricted
  upstream assets are represented as `CreativeWork` nodes with
  `accessMode: "reference_only"` and explicit acquisition instructions/notes,
  never masquerading as local `File` entities.
- **Internal `@id` graph resolution verification:** Structural export tests
  verify that internal `@id` references (`about`, `hasPart`, `mainEntity`,
  `license`, `provider`, `agent`, `result`, and referenced assets) resolve
  within the emitted JSON-LD `@graph`, rather than checking only JSON syntax.

### Backward Compatibility & Open External Gates

- **Legacy exporter preserved:** Legacy `build_ro_crate` in
  [crates/searchright-provenance/src/lib.rs](../../crates/searchright-provenance/src/lib.rs)
  is retained unchanged for backward compatibility with existing callers and
  unit tests.
- **Open external validation gates:** Independent external validator execution
  (for example, `ro-crate-validator` or `rocrate`) and Process Run Crate
  profile verification against independent third-party consumers remain
  explicit open gates. Generating `ro-crate-metadata.json` internally does not
  constitute independent conformance certification.

## 2. W3C PROV-O & PROV-JSON Member Submission

### Relation Fix in `build_compliant_prov_o`

`build_compliant_prov_o` in `crates/searchright-provenance/src/manifest.rs`
separates activity sequencing from entity derivation:

- **Activity-to-activity predecessors use `wasInformedBy`:** Sequential audit
  events (`sr:event-*` activities) link to predecessor activities via
  `wasInformedBy`, correcting the legacy `build_prov` defect where
  `wasDerivedFrom` linked activity identifiers.
- **Entity-only `wasDerivedFrom`:** `wasDerivedFrom` connects `prov:Entity`
  nodes exclusively (`sr:csl-corpus-*`, `sr:sidecars-*`, `sr:receipt-*`, and
  `sr:manifest-*`).
- **Legacy `build_prov` preserved:** Legacy `build_prov` in
  [crates/searchright-provenance/src/lib.rs](../../crates/searchright-provenance/src/lib.rs)
  remains intact for existing tests and callers.

### Normative Distinction: PROV-O vs. PROV-JSON

Conformance statements must distinguish the provenance data model from its JSON
serialization:

- **[W3C PROV-O](https://www.w3.org/TR/prov-o/):** A formal W3C Recommendation
  defining the OWL2 provenance ontology (`Entity`, `Activity`, `Agent`,
  `wasDerivedFrom`, `wasInformedBy`, `wasAssociatedWith`).
- **[PROV-JSON](https://www.w3.org/submissions/prov-json/):** A W3C Member
  Submission (2013), **not** a W3C Recommendation. Searchright uses PROV-JSON
  as a compact, human-inspectable interchange serialization of PROV-O
  relations and does not represent PROV-JSON itself as a W3C Recommendation.

## 3. Optional `TLSNotary` Evaluation

- **Decision:** **NOT adopted** into frozen `Cargo.lock` / `Cargo.toml`
  (`SR-20261226-232`).
- **Integrity vs. authenticity boundary:** Local BLAKE3 and SHA-256 byte
  commitments and retained transcript hashes (such as
  `verify_retained_transcript_chain` and `verify_retained_source_evidence` in
  [crates/searchright-provenance/src/lib.rs](../../crates/searchright-provenance/src/lib.rs))
  are **byte-integrity checks only**. They prove that retained local bytes match
  recorded digests; they are **never** `zkTLS` proofs, TLS session attestation,
  or independent notary authenticity guarantees.
- **Requirements for real adoption:** Meaningful [TLSNotary](https://tlsnotary.org/)
  verification requires independent notary key management and attestation
  infrastructure, verified TLS transcript parsing, clean compilation at MSRV
  (`1.97.1` / `1.88`), `#![forbid(unsafe_code)]` boundary preservation, and a
  complete `cargo-vet` `safe-to-deploy` security audit across MPC/TLS/crypto
  dependencies. `TLSNotary` therefore remains strictly optional and outside core
  Track 42 release gates.

## 4. Optional `OpenLineage` Evaluation

- **Decision:** **`RetainBaseline`** inside Rust crates; optional
  out-of-process runtime telemetry projection for CI/pipeline observability only
  ([OpenLineage](https://openlineage.io/)).
- **Archival boundary:** `OpenLineage` event emission (`RunEvent` / dataset
  facets) is suited to live CI or workflow-orchestrator observability, never as
  a substitute for self-contained RO-Crate 1.3 and W3C PROV-O archival evidence
  packages.
- **Dependency and privacy boundary:** No `openlineage` client crate enters
  `Cargo.toml` or `Cargo.lock`. Any optional out-of-process adapter in CI or
  external wrappers remains disabled by default and must never emit sensitive
  identifiers, credentials, or restricted full-text payloads.

## 5. Summary Decision Matrix

| Technology | Decision | Compatibility & Value | `cargo-vet` (`SR-20261226-232`) Impact | MSRV (`1.97.1` / `1.88`) & `#![forbid(unsafe_code)]` | Honest Claim Boundary | Rollback Plan |
| --- | --- | --- | --- | --- | --- | --- |
| **RO-Crate 1.3 + Process Run Crate** | Adopt schema fixes (`build_compliant_ro_crate_1_3`); keep `build_ro_crate` legacy API | High interoperability for research-object packaging via pure JSON-LD emission; aligns with [evidence-packages.md](evidence-packages.md) | Zero new crates; reuses existing `serde_json` / `schemars` in frozen `Cargo.lock` | Full compatibility (`1.97.1` workspace, `1.88` neutral contracts); `#![forbid(unsafe_code)]` preserved | Internal `@id` graph checks pass at source level; independent `ro-crate-validator` / `rocrate` and third-party Process Run Crate consumer checks remain open | Remove or gate `build_compliant_ro_crate_1_3`; legacy `build_ro_crate` remains undisturbed |
| **W3C PROV-O / PROV-JSON** | Adopt relation fixes (`build_compliant_prov_o`); keep `build_prov` legacy API | Fixes `wasInformedBy` vs. `wasDerivedFrom` typing for accurate entity/activity lineage | Zero new crates; pure `serde_json` output | Full compatibility (`1.97.1` / `1.88`); `#![forbid(unsafe_code)]` preserved | PROV-O is a W3C Recommendation; PROV-JSON is a 2013 W3C Member Submission; external RDF/PROV validator checks remain open | Revert to or preserve legacy `build_prov` adapter without altering manifest contracts |
| **`TLSNotary` (`zkTLS`)** | **Not adopted** in workspace manifests; strictly optional future profile | Local byte commitments cover tamper detection on retained captures; `TLSNotary` adds value only when third-party proof of live TLS provenance is mandated | Avoids unvetted MPC, cryptographic, and async-TLS dependency subgraphs outside `SR-20261226-232` | Upstream MPC/crypto crates risk `unsafe` blocks, `build.rs`, and MSRV > `1.88` / `1.97.1` breaks | Local BLAKE3/SHA-256 commitments are **never** `zkTLS` or notary proofs; real notary verification requires external notary infrastructure | None required (not added); any future feature-flagged crate can be dropped without touching core receipts |
| **`OpenLineage`** | `RetainBaseline` in Rust crates; optional out-of-process CI telemetry projection only | Useful for external CI/pipeline observability; redundant and incomplete for self-contained offline archival packages | Zero impact on `Cargo.toml` / `Cargo.lock` or `cargo-vet` surface | Zero impact on Rust MSRV (`1.97.1` / `1.88`) or `#![forbid(unsafe_code)]` | Optional CI observability projection only; never replaces RO-Crate/PROV-O archival provenance and remains disabled by default | Delete optional out-of-process CI emitter/projection step without touching Rust crates |

## Quantitative Revisit Triggers

Reopen any part of this evaluation only when at least one measurable trigger is
observed:

1. **External RO-Crate / Process Run Crate Validator Failure:** Running a
   pinned external validator (`ro-crate-validator` or `rocrate`) or an
   independent Process Run Crate consumer against real exported Searchright
   packages surfaces `>= 1` structural, `@context`, or profile-conformance error
   that cannot be resolved inside `build_compliant_ro_crate_1_3`.
2. **Third-Party Cryptographic Attestation Mandate (`TLSNotary`):** Formal
   editorial, regulatory, or SEARCH-REPLAY study governance requires
   cryptographic proof of origin against an external TLS server for `>= 1`
   supported source, backed by operational notary key/attestation infrastructure,
   `cargo-vet` `safe-to-deploy` audits for every added crate, clean compilation at
   MSRV `1.97.1`, and `#![forbid(unsafe_code)]` preserved at the
   `searchright-provenance` boundary.
3. **Institutional Pipeline Observability Requirement (`OpenLineage`):** An
   external orchestrator consumer requires machine-readable `OpenLineage` run
   events across `>= 2` production review pipelines with verified schema parity
   against Searchright `Manifest` / `AuditEvent` records and an explicit
   redaction allowlist.
4. **Consumer Compatibility Target Shift:** Downstream consumers (Sourceright,
   CiteWeft, ASReview, or archival repositories such as Zenodo) require a new
   provenance serialization (for example, Turtle/RDF-XML or BagIt wrappers)
   verified on `>= 2` independent consumer imports.
