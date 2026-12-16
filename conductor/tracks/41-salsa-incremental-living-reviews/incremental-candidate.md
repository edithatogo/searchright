# Track 41: demand-driven review projection candidate

This increment implements part of original Track 41 / SR-097. The original track,
requirements, assertions and acceptance gates remain open. It does not adopt the
narrowed scope of issue #810, archive the track, or claim the original three-wave
25-plus-eight-observation fixture or its less-than-35-percent recomputation target.

## Implemented path

`searchright_living::IncrementalReviewDag::evaluate` accepts a complete explicit
`ReviewRevision` and `ReviewDemand`. It validates the supplied records, criteria,
human evidence and existing study graph, then evaluates requested screening,
study and partial reporting projections. The update is transactional: rejected
input or an unknown demand leaves the previous revision, memos and historical
evidence unchanged.

Topology construction also fails closed on repeated component identities,
overlapping or unknown members, invalid representatives and inconsistent
partition summaries. Every source record must remain represented exactly once;
an ambiguous upstream component cannot silently displace another component.

The graph uses the existing `Deduplicator`, `ScreeningBoard` and study/reporting
crates. The new review-specific DTOs live in `searchright-contracts`. No neutral
crate acquires a review dependency, no third-party package is introduced, and no
frozen living-update, screening, study or PRISMA wire contract is amended.

Each node records its exact upstream output hashes, last verification revision
and last meaningful change revision. A changed input causes a computation only
when demanded. If its output digest remains unchanged, dependent computations
reuse their existing values. An explicit ordered criterion-schedule dependency
prevents priority-only amendments from incorrectly retaining an old ordering of
pending criteria after individual cells cut off.

Canonical SHA-256 fingerprints sort object keys and unordered input collections.
Author order, retrieval-attempt order and other meaningful ordered data remain
unchanged. Screening content omits only `source_receipt_id`; arbitrary provider
metadata, native identifiers and URLs remain meaningful. A source-receipt refresh
therefore changes the full provenance root and dirty-input receipt while allowing
the cluster to cut off before screening. Actual source receipts remain in their
canonical store; the DAG retains and fingerprints their references.

## Human authority and stale evidence

`RecordedCriterionDecision` wraps an original human title/abstract decision with
the complete criterion fingerprint and complete assessed cluster-content hash.
Those bindings must have been recorded with the human assessment; callers must
not retroactively manufacture bindings for old decisions. The wrapper is a
derived-input contract, not an authentication mechanism or substitute for an
externally verified canonical decision ledger.

Only exactly matching human evidence enters a fresh `ScreeningBoard`. The board's
existing independent-review count, conflict and exclusion-reason checks apply.
Agents and adjudicators cannot masquerade as independent human criterion votes.
Unclear outcomes, disagreement and insufficient human evidence remain pending.

Historical evidence is append-only within a DAG instance. An observed decision
identity cannot be rewritten, duplicated or omitted. An observed eligibility
version cannot be assigned different rules. A new version must be supplied for
amended criteria; the DAG performs no protocol amendment itself.

A changed rule, criterion role, cluster membership or meaningful record content
invalidates its bound evidence. In particular, an old exclusion cannot remain
decisive after the assessed content changes. A valid exclusion under an unchanged
earlier criterion short-circuits later cells. Historical stale evidence remains
available to the caller and is never silently modified or rebound.

This candidate projects title/abstract readiness only. It does not replay governed
decision supersession or adjudication events, infer full-text decisions, grant
exclusion authority, delete records, or approve duplicate removal. Duplicate
components remain proposals, including any fuzzy-match evidence retained by the
existing deduplicator. New members require fresh evidence bound to that complete
component before it can supply a current human-backed outcome.

## Study and reporting projections

The study path uses only existing evidence-bearing report/study membership.
Missing source observations remain pending. A report is projected as eligible or
excluded only when all its linked source records agree on that disposition. No
new report-to-study link is inferred and no existing graph is edited.

`LivingScreeningCounts` is intentionally a partial projection of candidate units.
Potential duplicate records are reported as proposals, not removed records.
These counters cannot be substituted for a completed `PrismaFlow`; approved
removal, retrieval outcomes, full-text decisions and final report/study
reconciliation remain separate work. The original cross-wave added/merged/
upgraded/invalidated LSR ledger and final incremental PRISMA reconciliation remain
open acceptance gates.

## Work accounting and limits

Every evaluation validates and fingerprints its supplied input snapshot. A
changed bibliographic corpus runs the existing batch deduplicator. If only a
source-receipt reference changes, the unchanged content fingerprint permits that
batch result to be reused. A genuine corpus change reports `full_dedup_pass` and
the actual `dedup_pair_comparisons` from the existing engine.

`recomputed_nodes` counts derived computation bodies, not input leaves or unused
nodes. Its subset `recomputed_unchanged_nodes` identifies computations that ran
but produced the same meaningful output. `early_cutoff_nodes` instead records
demanded downstream computations actually skipped because an upstream output
remained unchanged. These two lists are disjoint. Unrelated clean memo hits,
undemanded computations and newly demanded computations without a cached value
are not labelled as cutoff work. `reused_clean_nodes` counts all distinct demanded
memo hits, including the skipped downstream computations.

These fields do not measure validation, hashing, dependency traversal, memory
copying, wall time or batch-dedup cost; dividing them is not evidence for the
original performance target. Incremental pair matching, scalable bounded cache
storage and broader performance measurement remain open. The current
implementation uses an in-memory transactional copy and a complete supplied
revision.

## Focused verification

`crates/searchright-living/tests/bisimulation_replay.rs` uses synthetic records and
explicit recorded human votes. Its eager oracle calls the existing batch
deduplicator and every relevant `ScreeningBoard` directly, independently of DAG
memos and the criterion replay adapter. It independently reconstructs meaningful
cluster hashes and recomputes study and partial reporting projections. A fresh
DAG comparison additionally checks canonical projection and state-root identity.

Scenarios cover source-receipt early cutoff; selective criterion amendments;
fresh human reassessment; changed-content invalidation of a prior exclusion;
demand deferred until after an amendment; additions, merging, splitting and
missing records; priority-only edits; deterministic input reordering; atomic
failure; immutable human history; conflicting or incomplete independent votes;
agent rejection; and criterion role changes. These tests do not constitute the
original complete multi-provider acceptance suite.

The cutoff receipt regressions distinguish the recomputed unchanged cluster
from skipped screening cells, record decisions, study projections and partial
counters. They also check ordinary clean memo reuse, first-time demand and a
simultaneously changed criterion so that no executed or unrequested computation
is reported as skipped work.

Two additional internal tests use benign, preconstructed inconsistent deduplication
results to check duplicate component identities and invalid partitions. They do
not exercise identifier-generation collision inputs.

Native test, lint and hosted CI results belong to the exact candidate commit/PR.
Source presence and this document do not assert that an unrun check passed.

## Delivery ownership

Primary track: 41. Its original plan already owns integration with existing
deduplication, screening, study and reporting modules. Those component changes
form this track's incremental-computation delivery unit. This candidate changes
no other Conductor track's lifecycle, requirements or acceptance assertions.
Dependency admission and final repository CI remain mandatory.
