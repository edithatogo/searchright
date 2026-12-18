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
