# Work package: bounded research dataset collection

Primary owner: Track 20. Affected owners: 03/04 provider runtime and adapters,
06 record identity, 11 source selection, 38 live execution. This is an additive
work package; historical track acceptance and archived task identities are unchanged.

## Contract

Receive the existing source register (#844), discovery design (#852) and OmicsDI
candidate (#853). Implement one local CLI/library operation using
`evidence-search-core::ProviderRegistry`, initially for OmicsDI, DataCite and
NCBI GEO metadata. Native queries, source-qualified identities, relation types,
unknown rights and incomplete retrieval remain explicit. Source failures do not
discard successful unrelated queries.

The versioned metadata export is consumed by Rare Venomics' existing catalogue.
It does not acquire molecular files or admit a cohort to a scientific analysis.
The configured GitHub Actions workflow is an execution host, not another provider
implementation. Publication remains with the existing archive owner and scope.

## Acceptance

- [ ] Freeze additive collection manifest/export contracts and a receiving fixture.
- [ ] Reuse #853 OmicsDI; add cursor-based DataCite and GEO ESearch/ESummary with
  shared NCBI rate admission, fixed endpoints and minimized record projections.
- [ ] Add `searchright source collect`: preview by default; fixture replay or
  explicit manifest-authorized live collection; preserve generic review/MCP guards.
- [ ] Verify incomplete pages, invalid identities, related-publication separation,
  resource limits, failure isolation and receipt-to-record counts.
- [ ] Run the actual CLI against a bounded public metadata query for each adapter;
  retain exact producer revision, native query, counts, status and export digest.
- [ ] Receive the exact export at the pinned Rare Venomics consumer and record
  compatibility and held/selected metadata outcomes without scientific admission.
- [ ] Pass required candidate checks and record merged producer/consumer revisions.

## Local-only interface boundary

This increment adds a local CI metadata collection/export operation. It does not
add a hosted MCP network capability or widen `execute_search` authority. The
library and CLI use the same collection implementation; fixture and live paths
use the same provider registry and contracts. The compatibility note explains
this deliberate boundary rather than claiming unimplemented MCP parity.

## Validation record

Use the candidate PR/CI record for commands, observed results and unrun checks.
Link the final producer and consumer commit plus the SHA-256 of the exact UTF-8
export. A source response or an offline fixture is not a live adapter receipt;
an archived export is not evidence of exhaustive discovery or cohort independence.

## Follow-up: held live-source queries

The first independently verified downstream archive recorded ten completed
queries and eight invalid responses (six OmicsDI, two DataCite). The original
export remains immutable. Continue this work package without reopening the
archived parent track or changing its historical acceptance.

- [ ] Reproduce the collapsed failure category with parser-driven regressions.
- [ ] Export fixed redacted rule categories via the existing error-code field.
      Unknown messages remain generic; no raw text, identities or cursors.
- [ ] Verify the exact candidate with pinned Rust and existing live checks.
- [ ] Replay the eight held native queries using the unchanged reviewed
      consumer profile; retain statuses, rule codes and source evidence.
- [ ] Repair only demonstrated provider defects with deterministic regressions.
- [ ] Receive the verified producer revision in Rare Venomics and verify
      the next archive; preserve the prior archive and unresolved holds.

No additional provider, dependency, scheduler, schema, publication authority
or scientific admission is introduced. A diagnostic category is not evidence
of a root cause until the live query is replayed. Native confirmation remains
pending until the actual hosted checks complete.

The existing qualification workflow includes a bounded diagnostic replay of the
eight held requests at their original page, record, retry and timeout budgets.
It runs on same-repository Track 20 evidence-open PRs or on explicit main
workflow dispatch. The diagnostic artifact contains the input manifest, source
outcomes and export/receipt digests, not record metadata or raw messages.

### First replay and pagination correction candidate

Run [50290545881](https://github.com/edithatogo/searchright/actions/runs/50290545881)
produced diagnostic artifact 17222568851. The artifact's recorded digest was
independently matched. Four OmicsDI queries failed identity validation, two
failed pagination, and both DataCite queries failed related-identifier array
validation. No held query completed. The strict Fabry methylation test again
reported count 7, logical offset 2, requested 2 and returned 0.

The [published REST-interface paper](https://pmc.ncbi.nlm.nih.gov/articles/PMC7319562/)
describes start as a page number, whereas the API help describes a row offset.
The candidate translates aligned logical row offsets to zero-based page indices
for the wire request, retaining strict count validation, query, page size and
receipt semantics. Reject unaligned resume offsets rather than skip rows.
Retain the unchanged two-page/four-distinct-record live qualification as the
acceptance gate. A passing fixture alone does not establish live semantics.

Identity diagnostics distinguish source, accession, title and organism failures;
DataCite diagnostics distinguish a malformed array from its existing 128-entry
projection budget. No identifier format or relationship budget is relaxed.
Use the next exact-revision live replay to determine those remaining causes.

- [ ] Verify the page-index candidate against the unchanged strict live test.
- [ ] Record refined source outcomes and resolve demonstrated remaining holds.
- [ ] Verify receiving-main publication and only then receive a new producer pin.

### Refined taxonomy diagnostic continuation — 19 December

The latest diagnostic from run
[50307473395](https://github.com/edithatogo/searchright/actions/runs/50307473395)
was received independently: artifact 17232506659, 1,181 bytes, SHA-256
`8703264f5b24dbcb92fb7f04c3b910a98970b0caa7ca8f862e81fe4e08a7f251`.
All six OmicsDI queries failed taxonomy validation; both DataCite queries
exceeded the unchanged 128-related-identifier metadata budget. The strict
two-page OmicsDI check separately returned one row where two were required.

The existing parser and redacted collection error field now distinguish absent,
empty, non-text, numeric, non-decimal and oversized taxonomy accessions, and
invalid array/object shape. The existing eight-query replay supplies the next
observation without extra requests or a second HTTP implementation. The
[provider example](https://omicsdi.readthedocs.io/en/latest/ws.html)
declares a decimal string accession. No coercion, guessed organism, skipped
record, larger relationship allowance or relaxed pagination is introduced.

Keep PR 865 in its existing draft owner lane until the strict live gate passes.
Follow the observed specific category before any contract repair. A diagnostic
pass proves neither source completeness nor scientific admission; the consumer
pin remains unchanged until producer and receiving evidence qualify it.

### Evidence-supported unknown-taxonomy normalization

The next exact candidate, `f3300cedf67cc431acc0456846fd1e4a6ca1d78f`,
passed connector and facade regressions in job 155637391368. Its strict live
job 155638249563 retained the count-7/offset-2/size-2/returned-1 failure.
Diagnostic artifact 17290773021 was independently checked at 1,196 bytes and
SHA-256 `4544179e06dbadf9500e45a94932cb85f0ff66ba129f41fe5ab90d272438dab6`.
Five OmicsDI queries reported an explicitly empty taxonomy accession; ADNP
timed out. Both DataCite relationship-budget holds remained.

Normalize only explicitly blank optional accessions to unknown. When an
organism list mixes known and blank accessions, emit an empty taxonomy list
after validating every entry. Never infer species from a name or title.
Missing or null organism fields already produce an empty list; missing/null
accession fields and nonblank malformed values still fail. The Rare Venomics
receiver at `47969442d67cce94f3c332eeb828d7d7c15c46dd` holds this normalized
unknown state as `taxonomy_unreported`, independently of title matches.

Regressions cover blank and whitespace text, both mixed-list orders, absent
and null organism fields, multiple valid taxa, and malformed entries before
or after a blank. The observed four formatter differences are repaired in
the same candidate. Preserve the failed attempt and requalify the exact new
head; pagination, identity and the 128-relationship budget are unchanged.

### Bounded source repair and independent receiving — 20 December

PR [865](https://github.com/edithatogo/searchright/pull/865) was received as
`b3a0435d45fcb8d0268bf3a2c4b71e0c5fd7e593`. Its nine non-live workflows passed;
[dataset qualification 50443108888](https://github.com/edithatogo/searchright/actions/runs/50443108888)
retained a failed strict OmicsDI test. Diagnostic artifact 17291387518 was
independently verified (1,185 bytes; SHA-256
`ff0946a75c54eff23d9526469858f91d41dd89569554a667ff69b497fc33a6f5`).
Kabuki/Sotos exhausted an unspecified budget, the other four OmicsDI queries
timed out, and both DataCite queries exceeded the relationship projection limit.
No held query completed in that historical run.

The [current OmicsDI documentation](https://omicsdi.readthedocs.io/en/latest/ws.html#pagination)
defines start as the first record's zero-based ordinal. A separate bounded
public observation found overlapping identities for starts 0 and 1 at size 2.
Restore the documented row offset rather than keep the unsupported page-index
translation. The strict count and four-distinct-record live check remains
unchanged; inconsistent source pages remain an external qualification hold.
Fixed budget categories now distinguish response bytes, total duration and
subrequest admission without changing limits or exposing error text.

[DataCite's schema](https://datacite-metadata-schema.readthedocs.io/en/4.7/properties/relatedidentifier/)
permits 0..n relationships. Validate every entry and retain the first 128 with
explicit paired total/truncation metadata. A malformed omitted entry still fails.
The receiver must validate and preserve the pair and keep incomplete relationship
interpretation separate from dataset-query exhaustion.

This continuation has a narrower acceptance boundary than the earlier
all-provider pagination milestone: exact code/consumer compatibility and
observed DataCite recovery can be received independently while OmicsDI remains
held. This uses the existing per-source failure isolation and does not waive a
required check, rewrite historical failure evidence, change queries or budgets,
or grant scientific/payload admission. The parent OmicsDI milestone stays open.

- [ ] Pass the exact candidate's connector/facade regressions and required checks.
- [ ] Replay the same eight requests; record actual DataCite outcomes and
      relationship projection counters, retaining OmicsDI failures.
- [ ] Receive the paired metadata contract in the existing Rare Venomics package.
- [ ] Pin the exact accepted producer and verify the existing immutable publisher.
- [ ] Preserve unresolved OmicsDI completeness and source-specific holds.

Focused independent reviews covered source semantics, bounded projection and
receiving compatibility. They are agent reviews, not independent institutions.
Native Rust is unavailable in the local session; the actual hosted commands and
results will be linked in the candidate PR before code acceptance.

The active receiving candidate is [PR868](https://github.com/edithatogo/searchright/pull/868).
Its initial source commit is `ffe778da93ec9030f816265c50740384c95ec517`;
subsequent review repairs remain in that same candidate. The exact current-head
CI and live replay, rather than this source note, determine acceptance.

### Native formatter finding and repair

The first native macOS execution at candidate
`a23f03b7164dedee191cef63ee20d32c0c8845d7`,
[CI 50575666289 job 156057375424](https://github.com/edithatogo/searchright/actions/runs/50575666289/job/156057375424),
failed `cargo fmt --all -- --check`. Its pinned formatter requested four diff
hunks across the facade tests and DataCite parser. Apply those exact whitespace
changes and regenerate the corresponding source-manifest entries; no parser,
budget or source-query behavior changes. This failed attempt remains retained.
The earlier privacy workflow passed; fresh native and source qualification are
required for the repaired candidate.

### Native lint finding and repair

At `f496a7482ccd0265487ac5d0b59e23b89e36f047`,
[native macOS job 156061282331](https://github.com/edithatogo/searchright/actions/runs/50576922766/job/156061282331)
passed formatting, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`
rejected six unchecked JSON accesses in the new facade unit tests.
Replace those reads with `get` and those mutations with checked object access
and `insert`. Keep the existing lint policy unchanged. These are test repairs;
the producer/parser behavior and reviewed source boundaries are unchanged.
The earlier formatting failure and this lint failure remain retained, and the
repaired candidate requires fresh native and source execution.
