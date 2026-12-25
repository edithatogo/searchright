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

### Executed source outcomes and bounded page-size comparison — 21 December

At `efc702feb615a727a7217d090969e9709c4fd272`,
[qualification run 50578614424](https://github.com/edithatogo/searchright/actions/runs/50578614424)
passed 105 connector tests (one separate live test ignored) and 26 facade
library/integration tests. The coverage run passed 983 tests with one ignored;
workspace line coverage was 88.32%, above the 61% admission floor but below the
91% maturity target. The sole failing required context was native formatting:
[job 156066521382](https://github.com/edithatogo/searchright/actions/runs/50578614549/job/156066521382)
requested one multiline getter chain in a facade test. Apply that exact
whitespace repair without changing behavior or lint policy.

The live diagnostic tested merge `71a998b57fbb1b587d877f4c628b9c4f639398be`,
whose tree matched the authored head. All six OmicsDI requests failed
`invalid_response.omicsdi.page_count`; both DataCite requests timed out.
Artifact 17349059646 (1,168 bytes) was independently verified at SHA-256
`054ff8527f45cc6889b0b6ec838d7bbe58719eab72487b9d35f770eec5734978`.
Its failed outcomes have no record or relationship counts. They are not
zero-result successes. The separate strict OmicsDI test retained the
count-7/offset-2/requested-2/returned-0 failure.

The existing one-record three-source canary passed with partial outcomes.
Artifact 17349148657 was independently verified at SHA-256
`f4c348cc03147ba1c25c5e8ba37c24239ce0d969e9ba966c635dd2914bbba850`.
DataCite Fabry returned parser version 3, one retained/reported relationship
and a false truncation marker. This proves a real response carries the new
pair; it does not qualify the page-size-50 queries or a live list over 128.

The same qualification workflow now appends two explicitly identified
DataCite comparisons at page size 10. Preserve the original eight requests
unchanged, including page size 50 and their separate DataCite assertion.
The comparison retains each original native query and every per-request
record/page/time/retry/response-size ceiling. Its ten-page ceiling permits at
most 100 returned records; exhaustion remains partial. Report each request's
page size and retain all outcomes before either DataCite assertion. A separate
comparison assertion runs even if the original profile fails. The strict
OmicsDI check remains unchanged. This experiment does not itself change the
consumer profile or establish page size as the timeout cause.

Rare Venomics [PR450](https://github.com/edithatogo/rare-venomics/pull/450)
received the paired-marker receiver at `f5193d0a3946ede63641c7973b5aa521bca53e5e`.
The five receiver/test/documentation paths remained byte-identical from the
reviewed candidate through current main
`682c55dec6a9929eed90ffb8bf2cc15cf0313836`.
Current-main Strict CI passed all 44 native checks. Its existing publisher
[50632713944](https://github.com/edithatogo/rare-venomics/actions/runs/50632713944)
verified nine immutable objects at Hub revision
`76acee9120d853a578c9feed5422211181270e2d`.
That archive still pins producer `9869bb68fd37c573727ab80e8790bd5556e41f37`.
It qualifies the received receiver and existing publication path, not adoption
of this producer continuation. Immediate receiving runs cancelled after main
advanced remain recorded as cancellations, not passes.

- [ ] Execute the exact repaired candidate's required checks and bounded replay.
- [ ] Record original and smaller-page DataCite outcomes separately.
- [ ] Adopt only the accepted producer/profile in the existing consumer package.
- [ ] Verify the resulting exact-revision archive and retain unresolved holds.

### Diagnostic comparison received; preserve original source holds

Run [50653524265](https://github.com/edithatogo/searchright/actions/runs/50653524265)
tested merge `50eb31c1d33b78c54b43c8bb7c9af49640fae835`, with the same tree
as authored candidate `b1d36b2a16d7b7b5fc5de15a029744bf6f545b6e`.
The regression job passed. The live job retained the strict OmicsDI failure
and the failed original-profile DataCite assertion. Its separate smaller-page
assertion passed: both DataCite comparisons returned 100 records as partial
outcomes, with no reported relationship truncation. Fabry reported/retained
104 relationships and Gaucher 213; these are query observations, not counts
of unique datasets or participants. Artifact 17376823195 (1,414 bytes) was
independently verified at SHA-256
`6adf1ff7af42a4405260a7eea1e74f2cc7992327f26257e393ea7df56a1b0487`.

All eight original requests failed: six OmicsDI page-count failures,
DataCite Fabry `invalid_response.datacite.identity`, and DataCite Gaucher
`budget_exceeded.response_bytes`. Failed counts remain absent. The original
profile is not qualified by retrieving only the first 100 comparison records.
No consumer query, page size, source ceiling or filtering decision changes.

The Fabry code does not identify the failing source field: the shared text
validator previously mapped missing/malformed record IDs, title text and
three relationship fields to the same identity category. The combined row
guard also collapsed row type, DOI binding/shape, duplicate, resource type and
Findable state. Refine only fixed literal diagnostics, preserving the exact
accepted/rejected values and guard order. Keep arbitrary messages generic and
never export source identifiers or text. Regressions exercise each category,
unchanged optional-null acceptance, text limits and malformed relationship
entries beyond the retained prefix. Replay the original manifest again before
inferring a source cause or making a semantic repair.

### Native diagnostic execution and retained operational hold

At `6ff3147612fd0f7605726679316986dc5c921386`,
[qualification 50655195135](https://github.com/edithatogo/searchright/actions/runs/50655195135)
passed 105 connector tests (one opt-in live test ignored) and 27 facade
library/integration tests, including the field-specific diagnostic controls.
The source-manifest/static check passed. Native
[formatter job 156305432180](https://github.com/edithatogo/searchright/actions/runs/50655195111/job/156305432180)
requested five whitespace hunks across the facade tests and one parser return;
apply its exact output and requalify. No validation predicate changes.

The live job tested merge `fd0292628b9262b481f4e8dc65b2721972c4e386`,
with the same tree as the authored head. The original DataCite assertion
reported `invalid_response.datacite.related_identifier.identifier`.
This establishes the failing field category, not its value, record position
or per-query attribution: that assertion did not print the request ID.
Both smaller-page queries again passed the positive complete-or-partial
assertion; exact counts were not printed and are not inferred from a prior
run. The strict OmicsDI count-7/offset-2/requested-2/returned-0 failure remains.

Diagnostic artifact 17378395486 reports 1,413 bytes and SHA-256
`cf8dd6a67a297c84252830f041d35ebf30f79459659d6d3a22e2926f28716f2b`.
The API and upload log agree; the offline workspace prevented independent
ZIP inspection, so this is reported-digest corroboration only. The workflow
now also prints its already validated, fixed redacted diagnostic projection
to the job log. The same artifact is retained. No raw response, dataset row,
source identifier, contact or arbitrary error text is added to logging.

The existing Security workflow, ID 332018446, reports
`disabled_manually`. Required Rust supply-chain and Workflow policy checks
therefore did not start for the new heads. Existing owner PR876 touches that
workflow; this continuation does not change its code, ownership, protection
rules or selected merge method. Operational re-enablement and fresh current-
candidate checks remain required before protected receiving. Old-head passes
cannot substitute for the absent new-head checks. The consumer producer pin
and the original collection manifest remain unchanged.

## Public reference batch for existing providers, 25 December 2026

Track 20 owns the incremental local collection contract. Tracks 03, 04,
06, 11 and 38 share one outcome, a finite cross-provider search with
an explicit count-only option and typed, source-bound identifiers.
The consumer defines its own questions and the upstream registry runs
all requests. This avoids a second provider implementation downstream.
The existing dataset command and its qualification history remain intact.

The actual CLI regression in `dataset_collection_cli.rs` first failed
with `cli.usage` on the preceding interface. The added command passed
preview, offline empty-page execution, mode conflict and manifest-denial
checks. Library tests cover partial pages, isolated failures, bounded
identifiers, withheld source text and rejected inputs. An offline
consumer exercise accounted for 32 queries across the five adapters.
See the [operator contract](../../../docs/dataset-collection.md#collect-public-references-or-counts)
and [compatibility note](../../../contracts/compatibility/dataset-collection-v1.md#additive-public-reference-projection).
The candidate CI and consumer receipts carry the exact revisions and
verified outcomes. Live provider support, recall, screening, archive
transfer and new scientific claims remain unqualified by fixture tests.
