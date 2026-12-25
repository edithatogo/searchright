# Bounded dataset metadata collection

`searchright source collect` executes an explicit local metadata manifest through
the shared provider registry. This first collection route covers OmicsDI,
DataCite's public Findable Dataset records, and NCBI GEO DataSets discovery. Other
entries in the source-selection catalogue remain advisory until they have their
own adapter and qualification evidence.

The operation prints JSON to standard output. The caller owns the output file,
archive publication, scheduling, provenance pins and downstream subscription.
Rare Venomics consumes the export using its existing catalogue and deterministic
candidate filter. It owns primary accession resolution, molecular file selection,
rights assessment, biological identity and scientific admission. Searchright
does not duplicate those receivers or downloaders.

## Run a preview or a deterministic fixture

The checked-in example is synthetic and has network access disabled. Run from
the repository root, supplying the full revision of the checkout you built:

```sh
searchright source collect contracts/examples/dataset-collection-manifest.v1.json \
  --producer-revision FULL_40_CHARACTER_GIT_SHA

searchright source collect contracts/examples/dataset-collection-manifest.v1.json \
  --producer-revision FULL_40_CHARACTER_GIT_SHA \
  --fixtures tests/fixtures/dataset-collection-pages.json > collection.json
```

The first command only validates and previews the native requests. The second
executes normalized fixture pages through the same provider runtime; receipts
say `fixture`. `--fixtures` and `--live` are mutually exclusive. A fixture run
refuses a live-enabled manifest.

## Explicit live execution

Build the CLI with the facade's existing opt-in `searchright/live` dependency feature. Use an operator-owned manifest
whose `policy.live_enabled` is true, then select live execution explicitly:

```sh
cargo build --locked -p searchright-cli --features searchright/live
target/debug/searchright source collect collection-manifest.json \
  --producer-revision FULL_40_CHARACTER_GIT_SHA --live > collection.json
```

The version and exact query/profile are part of the export. The caller pins
SHA-256 of the exact UTF-8 `collection.json` bytes in its existing archive
manifest. It need not reproduce JSON serialization. The full producer revision
is supplied by the checkout owner; it is not a signed attestation of the binary.
No credential is required by these public endpoints. No credential or private
endpoint can be supplied through this manifest.

Each request names one of `omicsdi`, `datacite`, or `geo`, a unique `request_id`,
a `source_label`, its unchanged `native_query`, and a page size from 1 to 100.
GEO series-only discovery uses an explicit native term such as
`methylation AND gse[Entry Type]`; the adapter does not silently add that term.
DataCite always declares and uses `resource-type-id=dataset`; opaque cursor
pagination avoids the numbered-page retrieval ceiling. Returned next-page URLs
are validated, and only their cursor is used at the fixed endpoint with the
original query and filter.

The manifest requires a per-source page/record cap, timeout, total timeout and
response-byte cap. Additional hard ceilings are 32 requests, 10,000 records per
request, 100,000 records per collection, 1,000 pages per source, 120 seconds per
request, 3,600 seconds per source, 16 MiB per response, and five retries. These
are ceilings for a bounded in-memory export, not recommended scheduled-job
sizes. A downstream receiver may impose tighter byte/record budgets; the initial
Rare Venomics profile should remain small enough for its own limits. The command
has no persisted resume cursor or catalogue-wide incremental sweep. Larger
collection plans must be explicitly partitioned and separately qualified.

The adapters use the existing HTTPS endpoint/DNS/redirect checks, byte limits,
timeout/retry rules and cooperative rate limits. GEO ESearch and ESummary each
pass through shared subrequest admission and share the NCBI rate group with
PubMed when registered in the same process. This is not a process-global rate
limiter across independent workflow jobs.

## Interpret every source outcome

`complete` means the provider ended this particular query during the run; it
does not establish exhaustive discovery, recall, rights or scientific suitability.
Every collection starts at the first page. If a provider ends with fewer records
than any total it reported during the run, the result is `partial` and its receipt
contains a count-mismatch warning. This includes a missing later DataCite next
link and a decreasing source total. GEO and OmicsDI offset pages additionally
reconcile individual page counts. A matching total still does not prove a stable
corpus or full recall. Shared-runtime callers starting from a nonempty resume
cursor have no known prefix count and cannot use this whole-run check.
`partial` means a page/record budget truncated a successful result sequence or
provider exhaustion contradicted a reported total.
`failed` means that source did not produce a trustworthy complete sequence for
export. A failed source has a stable error code, no receipt and no records;
successful independent sources remain in the export. Known parser failures
use fixed redacted rule codes (for example,
`invalid_response.omicsdi.page_count` or `invalid_response.datacite.cursor`).
Unknown failures retain `invalid_response`; runtime record-contract failures use
`invalid_response.record_contract`. No raw provider message is exported.
These categories do not relax any validation rule. A network or parsing
failure after earlier pages does not turn those pages into a complete snapshot.

The process returns a valid export even when one or every source failed, so its
caller must check `sources[].status`; a zero exit code alone is not a live-source
success gate. A malformed manifest or invalid output binding fails the command.
Do not infer deletion from records missing in a partial or failed run. Refresh
and archive logic must preserve the last successful release and retain the new
failure/partial receipt as separate evidence.

Records are exported before candidate filtering or deduplication. Their exact
count matches their source receipt. Non-series GEO entries and OmicsDI literature
mirrors retain explicit non-dataset kinds so the consumer can exclude them.
Two queries or providers can return the same accession or DOI; both source
assertions remain. The unique binding is `(source_receipt_id, record_id)`.

Dataset DOIs remain dataset identifiers. Related publication DOI/PMID values and
version links are typed relationships in `provider_metadata.related_identifiers`
with `relation_type`, `identifier_type`, and `identifier`. A version relation is
not a deduplication instruction. The GEO ESearch UID is reconciled against ESummary and then omitted in favor of
the source accession. The initial projection does not include BioProject or
unqualified relation-array hierarchies; downstream primary metadata resolution
remains responsible for those links. A GEO source sample count is labelled
`source_samples`, never interpreted as independent people or cohorts. Literal source-declared modality labels are retained in `assay_labels` (GEO
`gdstype`, OmicsDI `omicsType`; DataCite unknown is an empty list) for downstream
metadata matching. They are not inferred from the query. Taxonomy
is source-declared; a human organism label does not fabricate a taxonomy ID.

The allowlisted export omits raw provider bodies, descriptions, authors, contacts,
source file lists and molecular data. Rights and file availability are explicitly
unverified. Raw-page hashes computed by the transport remain page diagnostics;
the initial collection export carries the existing normalized result digest,
not a byte-replay snapshot. The outer exact-file SHA-256 binds the exported
artifact. `scientific_admission` is always false.

## Collect public references or counts

Use `source references` for a finite set of public native queries across
PubMed, Europe PMC, GEO, OmicsDI and DataCite. The caller owns the reviewed
search protocol. Searchright owns execution, pagination, rate limits and
retries. The two NCBI connectors share a rate group.

```sh
manifest=contracts/examples/reference-collection-manifest.v1.json
searchright source references "$manifest" --producer-revision "$(git rev-parse HEAD)"
searchright source references "$manifest" --producer-revision "$(git rev-parse HEAD)" --fixture
```

Preview validates the manifest offline. The built-in fixture requires
`live_enabled` to be false. It runs one empty synthetic page per request,
which checks integration without measuring retrieval. Live mode requires
the existing `searchright/live` build feature, an operator-approved
manifest with `live_enabled` set to true and the explicit `--live` flag.
The local CLI prints JSON. It has no review-store or archive write.
Generic review and hosted MCP execution policies remain unchanged.

The [example manifest](../contracts/examples/reference-collection-manifest.v1.json)
supplies the consumer revision, profile, protocol digest, policy and uniquely
named requests. Supply the exact checked-out producer commit. The operator
must validate those identities against the reviewed sources. Searchright
binds the exact submitted bytes and each native query with SHA-256.
A native query passes through unchanged. Different indexes may interpret
the same text differently. Keep the original manifest with the export.

The limit is 32 requests with up to six pages of 50 observations each,
300 records, 30 seconds total per query, one retry and 2 MiB per response.
No implicit cache, ad hoc endpoints, licensed sources or credentials are
accepted. Each outcome retains its request ID, query digest, start time
and either a redacted failure or a bounded projection of the source receipt.
A capped or inconsistent page sequence stays partial. A complete empty
page is distinct from a failed request. Warning counts cannot recover
the provider's interpretation or full diagnostics.

Each request must set `counts_only`. When true the response retains
aggregate evidence and an empty reference array. Otherwise the array
has one slot per observation. Allowed values are a PMID, PMCID, GEO
series accession or DataCite dataset DOI in the documented namespaces
`pmid:`, `pmcid:`, `geo:` and `doi:`. The producer restricts identifier
syntax and uses null for records it cannot safely project. An unmatched
identifier can remain unresolved after the last page. Source text stays
inside the parser and never enters this export. Observations and identifier
matches do not establish distinct studies or permission to obtain files.

## Validation and scope

The additive schema and local-only boundary are documented in
[`dataset-collection-v1.md`](../contracts/compatibility/dataset-collection-v1.md).
The coordinating work package is
[Track 20](../conductor/tracks/20-broader-discovery/dataset-collection-20261218.md).
Parser, shared-runtime fixture and actual CLI tests are in
`dataset_parsers.rs`, `dataset_collection.rs` and `dataset_collection_cli.rs`.
Source probes, deterministic fixtures, candidate CLI live runs, and exact
downstream compatibility are different evidence levels. Qualification results
belong to the candidate revision and do not promote the entire source catalogue.

The generic review execution and hosted MCP authority guards are unchanged.
This operation does not persist to a review store, admit candidates, publish to
Hugging Face, or provide hosted MCP networking. Workflows invoke this same CLI
and the existing archive owner; they do not contain another adapter runtime.

For the previously held Rare Venomics requests, the existing dataset collection
qualification workflow can run the reviewed eight-request subset at the original
per-source budgets. On main, explicitly select the `replay_held_queries`
workflow-dispatch input. The diagnostic report preserves each source status,
redacted error code and available receipt evidence. Producing the report does
not qualify a failed or partial source, and the report is not an archive release.

OmicsDI's logical cursor and wire `start` both use the zero-based row offset
described by the [current API documentation](https://omicsdi.readthedocs.io/en/latest/ws.html#pagination).
The earlier page-index hypothesis was contradicted by a bounded live observation
that repeated the preceding page's last identity. Strict page-count and
uniqueness checks remain unchanged; the observed source inconsistency remains
held until a matching live receipt establishes complete pagination.

DataCite's [relationship field](https://datacite-metadata-schema.readthedocs.io/en/4.7/properties/relatedidentifier/)
allows zero or more entries. The bounded projection validates every entry, keeps
the first 128 in source order, and records `related_identifiers_total` and
`related_identifiers_truncated` together when an array was actually reported.
The facade rejects lone markers, inconsistent counts, wrong types and markers
on other providers. Missing/null source fields retain an empty list with unknown
projection completeness. A complete dataset query can contain an explicitly
truncated relationship list; absence from that list cannot establish an absent
relationship. Consumers must retain this distinction before updating their pin.

Budget failures use fixed categories for response bytes, total duration and
subrequests per page. Unknown budget kinds retain `budget_exceeded`; neither
the raw kind nor configured limit is exported. No budget is increased.
