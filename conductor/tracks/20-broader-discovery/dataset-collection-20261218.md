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
