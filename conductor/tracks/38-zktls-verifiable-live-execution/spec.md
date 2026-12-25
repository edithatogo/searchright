# 38: Bounded live search, recovery and source receipts

## Objective

Searchright owns systematic search and provenance-rich CSL-JSON corpus. Sourceright reconciles references; CiteWeft extracts; ASReview screens; pybibx/bibliometrix/VOSviewer/tobac/voiage analyse.

- Authorised provider contracts and explicit query/source/budget policy
- PubMed and Europe PMC cursor paging through the existing shared runtime
- Atomic checkpoints, resume and idempotent record emission
- CLI/MCP parity with denied-by-default consequential operations
- Canonical CSL export plus source-record retention and loss receipts
- Authorised two-source live run and independent retained-input replay

## Scope

- **38.1** Authorised provider contracts and explicit query/source/budget policy
- **38.2** PubMed and Europe PMC cursor paging through the existing shared runtime
- **38.3** Atomic checkpoints, resume and idempotent record emission
- **38.4** CLI/MCP parity with denied-by-default consequential operations
- **38.5** Canonical CSL export plus source-record retention and loss receipts
- **38.6** Authorised two-source live run and independent retained-input replay

## Requirements owned

`SR-094`

## Acceptance contract

- All source deliverables exist, are contract-linked and pass the named network-free checks.
- Higher evidence is promoted only by current reproducible receipts at the claimed level.
- Remote, downstream, human and publication work remains approval-gated and reversible.
- Safety, privacy, migration, support and public-claim boundaries are reviewed.

## Granular Agent Execution Playbook

This playbook is written for deterministic, step-by-step execution by an autonomous coding agent. Follow the tasks in exact sequence. Do not skip tests or weaken existing authority checks.

### Task 1: Define zkTLS Transcript Attestation Contracts (`crates/evidence-search-contracts` & `crates/searchright-contracts`)

1. **Target Files**:
   - `crates/evidence-search-contracts/src/lib.rs`
   - `crates/searchright-contracts/src/lib.rs`
2. **Data Structures to Add**:
   - In `crates/evidence-search-contracts/src/lib.rs`, define `TlsTranscriptCommitment`:
     - `protocol_version: String` (e.g. `"org.searchright.zktls-commitment.v1"`)
     - `server_name: String` (e.g. `"eutils.ncbi.nlm.nih.gov"` or `"www.ebi.ac.uk"`)
     - `cipher_suite: String`
     - `cert_chain_sha256: Vec<String>` (SHA-256 hex digests of the DER-encoded server X.509 chain)
     - `request_commitment_sha256: String` (SHA-256 of canonical HTTP request bytes after credential-header redaction)
     - `response_merkle_root_sha256: String` (SHA-256 Merkle root over 4 KiB chunks of the HTTP response body)
     - `notary_signature_hex: Option<String>` (Optional hex-encoded secp256k1/Ed25519 notary signature over `(server_name, request_commitment_sha256, response_merkle_root_sha256, timestamp_utc)`)
     - `redacted_byte_ranges: Vec<(usize, usize)>` (Byte offsets of redacted API keys or bearer tokens in the request stream)
   - Derive `Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema`.
3. **Validation Logic**:
   - Implement `pub fn validate_commitment(&self) -> Result<(), String>` on `TlsTranscriptCommitment`:
     - Reject empty `server_name` or `cert_chain_sha256`.
     - Verify `request_commitment_sha256` and `response_merkle_root_sha256` are valid 64-character lowercase hex strings.
     - Verify every `(start, end)` in `redacted_byte_ranges` satisfies `start < end`.
4. **Verification Command**:
   - `cargo test --locked -p evidence-search-contracts -p searchright-contracts`

### Task 2: Extend Shared Pagination, Retry Admission and Resume State (`crates/evidence-search-core`)

1. **Target Files**:
   - `crates/evidence-search-core/src/provider.rs`
   - `crates/evidence-search-core/src/lib.rs` only for required exports
2. **Shared Runtime and Checkpoint Extensions**:
   - Extend `ProviderRegistry`, `PageExecutionContext` and the existing page-cache path. Reuse `execute_page_with_retries`; do not introduce a second retry calculator or a separate record-ID hashing scheme.
   - Persist the minimum `PaginationCheckpoint` needed to resume the original run: existing request fingerprint, run/provider/version and authority-policy bindings, next cursor, validated completed-page and receipt/transcript-commitment bindings, and cumulative request/retry/time consumption. Reuse existing canonical record digests and storage primitives.
   - Reserve or conservatively account for work that may have occurred before interruption. Reopening a checkpoint must not reset budgets or refund an uncertain request; a process-local monotonic instant is not a portable persisted deadline.
   - Replay validated saved pages without duplicate emission. Retain existing fail-closed behavior for unexpected cursor repetition, record overlap or inconsistent cached-page bindings.
3. **Retry Behavior to Preserve**:
   - An admitted `Retry-After: 3` requires at least `3000` ms before another attempt, subject also to any stricter shared rate-limit floor.
   - If the server-directed wait exceeds the configured maximum or remaining total deadline, stop retrying with the appropriate error. Never clamp it to an earlier retry time.
   - With no usable server delay, retain the existing saturating, capped exponential fallback and shared retry, subrequest, cancellation and deadline guards. A deterministic exponential delay is not full jitter.
   - Reuse the current shared rate limiter. The token-bucket behavior required by this track's scope remains an implementation and evidence obligation; do not label the existing spacing limiter as a token bucket.
4. **Unit Tests to Add**:
   - Test an admitted server delay is honored, an excessive delay permits no further provider operation, and the existing fallback remains capped.
   - Test reopened runs retain cumulative limits and validated page replay produces the same record sequence without duplicate emission; unexpected overlap still fails.
   - Distinguish cache reopening, interrupted-process recovery and deployment-level crash durability in the evidence. A cache-hit test alone does not establish the latter outcomes.
5. **Verification Command**:
   - `cargo test --locked -p evidence-search-core -p searchright-store`

### Task 3: Wire Two-Source Live Adapter for PubMed and Europe PMC (`crates/searchright-connectors` & `crates/searchright-store`)

1. **Target Files**:
   - `crates/searchright-connectors/src/lib.rs`
   - `crates/searchright-store/src/lib.rs`
2. **Functions to Implement**:
   - In `crates/searchright-connectors/src/lib.rs`:
     - Implement deterministic chunk Merkle root builder `pub fn compute_response_merkle_root(body: &[u8]) -> String` that splits `body` into 4096-byte slices, hashes each leaf with SHA-256, and folds pairwise up to a single 64-char hex root.
     - Implement `pub fn redact_request_headers(raw_request: &[u8], secrets: &[&[u8]]) -> (Vec<u8>, Vec<(usize, usize)>)` that replaces any occurrence of `secrets` in `raw_request` with `0x2A` (`'*'`) of equal byte length and records exact `(start, end)` byte offsets.
   - In `crates/searchright-store/src/lib.rs`:
     - Add checkpoint persistence helper `save_pagination_checkpoint` and `load_pagination_checkpoint` writing atomically to `<store_dir>/checkpoints/<run_id>-<provider_id>.json`.
3. **Unit Tests to Add**:
   - Verify `redact_request_headers` masks NCBI `api_key` values without shifting byte offsets of subsequent headers.
   - Verify `compute_response_merkle_root` is deterministic and changes if 1 byte in a 16 KiB XML payload is flipped.
4. **Verification Command**:
   - `cargo test --locked -p searchright-connectors -p searchright-store`

### Task 4: Expose Live Two-Source Execution in Facade, CLI, and MCP (`crates/searchright`, `crates/searchright-cli`, `crates/searchright-mcp`)

1. **Target Files**:
   - `crates/searchright/src/engine.rs`
   - `crates/searchright-cli/src/main.rs`
   - `crates/searchright-mcp/src/lib.rs`
2. **Behavior to Implement**:
   - Require an explicit `LiveExecutionAuthorization` containing `principal_id`, `allowed_providers: Vec<String>`, `max_requests: u32`, and `allow_network: bool`.
   - Fail closed with `SearchrightError::AuthorityDenied` if `allow_network` is `false` or if a requested provider is not in `allowed_providers`.
   - When authorized, execute PubMed and Europe PMC in sequence, persisting `PaginationCheckpoint` after each page, deduplicating retrieved records conservatively, and attaching `TlsTranscriptCommitment` entries to the run receipt.
3. **Verification Command**:
   - `cargo test --locked -p searchright -p searchright-cli -p searchright-mcp`

### Task 5: Offline `.srpack` zkTLS Proof Verifier (`crates/searchright-provenance`)

1. **Target Files**:
   - `crates/searchright-provenance/src/lib.rs`
2. **Functions to Implement**:
   - Implement `pub fn verify_zktls_receipt_chain(commitments: &[TlsTranscriptCommitment], expected_Bodies: &[(&str, &[u8])]) -> Result<(), ProvenanceError>`:
     - Check each `TlsTranscriptCommitment::validate_commitment()`.
     - Recompute `compute_response_merkle_root(body)` for each stored payload and verify exact equality with `response_merkle_root_sha256`.
     - Reject any receipt where redacted byte ranges overlap with the URL path or query parameters rather than header/query secret values.
3. **Verification Command**:
   - `cargo test --locked -p searchright-provenance`

## Out of scope

Claims or capabilities owned by later evidence gates remain explicit blockers rather than inferred completion.
## Implementation ownership

- `crates/evidence-search-core/src/lib.rs`
- `crates/searchright-connectors/src/lib.rs`
- `crates/searchright/src/engine.rs`
- `crates/searchright-cli/src/main.rs`
- `crates/searchright-mcp/src/lib.rs`

## Acceptance and exclusions

TLSNotary optional and must be real notary evidence, not local Merkle/hash claims.

Source-level planning or implementation is not compiler, authorised live, real-consumer or independent methodological evidence. Screening/stopping, extraction/entailment and VOI remain with their own tools; track closure requires independently verifiable admission.

### 38.1: Authorised provider contracts and explicit query/source/budget policy

**Prerequisites:** Provider contract fixtures; fail-closed unauthorized requests.

**Acceptance command:** `cargo test --locked -p evidence-search-core`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 38.2: PubMed and Europe PMC cursor paging through the existing shared runtime

**Prerequisites:** 38.1; retry/429, failed-page, duplicate-page fixtures.

**Acceptance command:** `cargo test --locked -p searchright-connectors`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 38.3: Atomic checkpoints, resume and idempotent record emission

**Prerequisites:** 38.2; crash/restart and cancellation fixture.

**Acceptance command:** `cargo test --locked -p evidence-search-core -p searchright-store`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 38.4: CLI/MCP parity with denied-by-default consequential operations

**Prerequisites:** 38.3; same query, source, identity and approval semantics.

**Acceptance command:** `cargo test --locked -p searchright-cli -p searchright-mcp`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 38.5: Canonical CSL export plus source-record retention and loss receipts

**Prerequisites:** 38.4 and 40.1; no dropped/native source records.

**Acceptance command:** `cargo test --locked -p searchright-interchange`.

**Verification:** Pending exact-head acceptance and applicable external evidence.

### 38.6: Authorised two-source live run and independent retained-input replay

**Prerequisites:** 38.5, rights and access; externally checked redacted receipts.

**Acceptance command:** `./scripts/verify.sh`.

**Verification:** Pending exact-head acceptance and applicable external evidence.


Follow `conductor/refinements/38-44-search-scope-20261110.json` for task identity and sequence. Keep any optional integration outside the critical path and never advertise an untested source or a paper result.
