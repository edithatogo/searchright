# Local dataset metadata collection compatibility note

Track 20 adds two opt-in alpha contracts, `dataset-collection-manifest.v1` and
`dataset-collection.v1`. Existing bibliographic records, source receipts, provider
pages, review operations and MCP tools retain their wire shape. The shared Rust
`ExecutionResult` gains an explicit `complete` field; callers constructing that
Rust struct must supply it. It is not a serialized contract change.

The local `searchright source collect` command and `searchright::collection`
library operation reuse the provider runtime. This operation executes only an
explicit bounded metadata manifest and emits JSON on standard output. It has no
review-store mutation, publication, download, or scientific admission authority.
The default is a validated no-network preview. Fixture execution and live
execution are separate explicit modes; live also requires its Cargo feature and
the manifest's `live_enabled` policy. This local/CI operation is intentionally
outside the hosted MCP review-operation catalogue. The existing generic
`execute_search` live denial and CLI write-authority guards are unchanged.

Every requested source has exactly one outcome. `complete` means its provider
ended that particular query during the run, not exhaustive repository coverage
or measured recall. A page/record cap or provider exhaustion below any total reported during a
first-page run yields `partial`; an error yields `failed`
with a stable redacted code and no exported records for that source. Previously
retrieved pages of a failed source are not promoted to a complete snapshot.
Independent successful sources survive. Consumers must retain these states and
must not use absence from a partial/failed source as a deletion signal.

The records are the full normalized sequence named by each successful receipt,
including explicit non-series/literature-mirror record kinds. Selection occurs
downstream. Identity is `(source_receipt_id, record_id)`, not a global DOI, an
accession guessed from a title, a cohort or an independent study. Dataset DOI
identifiers remain distinct from related publication DOI/PMID values. Declared
relations preserve source `relation_type`, `identifier_type`, and `identifier`;
version relations do not collapse records. Taxonomy, access rights, files and
scientific eligibility remain unknown when the source does not establish them.

Metadata projection is allowlisted and bounded. It excludes response bodies,
contacts, author lists, abstracts/descriptions and molecular files. The normalized
export is not a raw source mirror. DataCite is the public Findable Dataset scope;
GEO is native `gds` ESearch followed by reconciled ESummary; OmicsDI retains its
upstream source-qualified accession. NCBI source query translation is preserved
separately from submitted native input. No query-equivalence claim is made.

Downstream provenance pins the full producer revision supplied by the checkout
owner and SHA-256 of the exact UTF-8 export file bytes. Consumers do not reproduce
JSON canonicalization. The existing source receipt retains its separate runtime
BLAKE3 result digest. A supplied revision is a declaration, not cryptographic
attestation of the executable. Fixture input and the static all-failed example
are not live qualification evidence; candidate-specific live results and the
pinned rare-venomics consumer test are recorded with the implementation PR.

## Bounded relationship projection (20 December 2026)

DataCite's optional relationship array permits zero or more entries. The adapter
validates every entry within the unchanged response-byte limit, then retains at
most the first 128 in source order. For a reported non-null array, two paired
metadata fields record the projection: `related_identifiers_total` (unsigned
64-bit source-array length) and `related_identifiers_truncated` (boolean).
The retained length equals `min(total, 128)`; truncation is true exactly when
the reported array exceeds that retained length. Missing/null source arrays
keep the historical empty list without claiming a total or completeness.

This is an additive provider-metadata extension, not a change to the collection
envelope. Consumers with a closed metadata allowlist must receive and validate
the paired fields before adopting this producer. Historical exports remain
valid. DataCite dataset-query exhaustion and bounded relationship completeness
are distinct: a complete query may contain truncated relationship projections.
Neither an untruncated array nor a complete query establishes complete biological
linkage, rights, cohort independence or scientific eligibility.

OmicsDI uses its documented zero-based row offset directly as `start`.
Its strict count/identity checks remain in force. A failed OmicsDI source
qualification is retained independently of a qualified DataCite repair; required
code checks and downstream compatibility still apply to the exact revision.

## Additive public reference projection

`org.searchright.reference-collection-manifest.v1` and
`org.searchright.reference-collection.v1` are opt-in local interfaces for
counts and typed public identifiers. The [operation and example](../../docs/dataset-collection.md#collect-public-references-or-counts)
describe their fields, bounds and failure semantics. The new
`searchright::references` module and `source references`
command leave earlier dataset manifests, export schemas, source receipts,
CLI defaults, stored reviews and hosted interfaces unchanged. Keep the
dataset command for full catalogue metadata. To roll back, stop invoking
the additional command and retain its versioned evidence separately.
