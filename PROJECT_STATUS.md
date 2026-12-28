# Project status

- **Status date:** 28 December 2026
- **Observed default branch:** `main`
- **Observed main revision:** `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`
- **Last fully admitted revision:** `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`
- **Evidence ceiling:** fixture-proven technical alpha with exact-head
  cross-platform CI, 94.32% measured workspace line coverage (90% admission
  floor), and open external live, consumer, human and publication gates
- **Maturity decision:** not ready

The machine-readable source for this bounded observation is
`verification/receipts/project-status-snapshot.json`.

## Headline

Searchright is a substantial technical alpha. Its contract catalogue, shared
execution core, product facade, CLI, MCP server, agent skill and review-domain
services have working source implementations backed by a committed
`Cargo.lock`, cross-platform compiler checks, `94.32%` measured workspace line
coverage (`44,762 / 47,457` lines on `49817a792daa3abf2e44ad8933cfb24af8cece93`,
with the governed PR admission floor ratcheted from `61%` to `90%`), and exact
revision-bound hosted workflow runs on `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`.

Tracks `38`–`44` have been promoted to `fixture_proven` against independent
read-only Conductor reviews and hosted 3-OS CI (`CI` run `52232912644` on
`124867340d3ae0492c524614a3595dcb690eda13`), while remaining `active` for all
open external, live-provider, real-consumer, human-assessment, R7 study and
publication gates.

Searchright is **not** yet a validated systematic-review product, authenticated
hosted service, release candidate or published package. Live provider behaviour,
methodological performance, downstream cutover, usability, operational recovery,
32-shard mutation triage, release signing and registry acceptance remain
separate open gates.

## Evidence boundary

The status model distinguishes three evidence surfaces:

1. **Observed source:** repository content and source-bound counts at
   `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`.
2. **Bounded exact-head workflow observations:** 9 completed GitHub Actions
   push/dynamic workflows (`CI` `52246189152`, `Coverage` `52246189038`,
   `Clean-room reproducibility` `52246189013`, `Formal and adversarial assurance`
   `52246189186`, `Security` `52246189012`, `Privacy and secrets` `52246189343`,
   `Public API and SemVer` `52246189046`, `FAIR research software assessment`
   `52246189069`, and `CodeQL` `52246187482`) for that exact revision. Each
   individual workflow observation is scoped strictly to its own check surface.
3. **Exact-revision admission record:** 25 successful hosted check runs for
   `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`, with zero failures and zero
   pending push/dynamic admission workflows in the committed snapshot. Results
   apply to that exact revision only and do not transfer automatically to later
   commits.

## Remote-state reporting policy

Committed documentation does not assert volatile local or GitHub state such as:

- whether a local working tree is clean;
- whether local and remote branches are identical;
- whether pull requests or delivery branches are open;
- whether a later workflow or registry operation has completed.

Those facts must be read from GitHub or a timestamped, exact-revision receipt.
This prevents static prose from becoming an unlabelled live dashboard.

## Required environment and bootstrap disclosures

- **Rust compilation:** hosted compilation, formatting, Clippy, tests and docs
  succeeded across Ubuntu, macOS and Windows on
  `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`.
- **Coverage & fuzzing:** hosted `Coverage` run `52239946574` on
  `49817a792daa3abf2e44ad8933cfb24af8cece93` measured `94.32%` workspace line
  coverage (`44,762 / 47,457`); `verification/coverage-policy.json` and
  `codecov.yml` enforce a `90%` project admission floor (below the open `91%`
  Track 16 maturity target). Dispatched `fuzz.yml` run `52241459357` passed all
  3 bounded fuzz targets on `49817a792daa3abf2e44ad8933cfb24af8cece93`.
- **Live provider calls:** none is claimed by this status snapshot. Provider
  support remains bounded to fixtures and separately authorised, redacted
  canaries.
- **GitHub repository creation/push:** the public repository and its
  control-plane artefacts exist; remote apply operations (`sync_github_*
  --apply`) remain approval-gated.
- **Dependency exemptions:** temporary `cargo-vet` exemptions under owner
  decision `SR-20261226-232` expire on `2026-12-31`.
- **Conductor plugin installation:** prior host receipts reported an installed
  Conductor version. This snapshot validates repository contracts only and does
  not claim current host installation or general host-version compatibility.

## Current source surface

At the observed revision, the repository contains:

- a 30-crate Rust 2024 workspace, with publication disabled by default in
  `release/public-packages.json`;
- 80 JSON Schema 2020-12 contracts and canonical examples;
- 36 catalogue-backed product operations exposed through the shared interface
  model;
- neutral `evidence-search-contracts` and shared `evidence-search-core` layers;
- Tracks `38`–`44` promoted to `fixture_proven` (bounded two-source paging and
  replay, conditional dialect semantics and `BddArena` retention, canonical
  CSL-JSON and sidecars with downstream consumer projections, temporal
  living-search identities and narrow invalidation, deterministic RO-Crate 1.3 /
  W3C PROV-O evidence packages and integrity notices, PRESS/PRISMA-S location
  audits and draft SEARCH-REPLAY contracts, generic versioned CSL handoffs and
  neutral `tobac`/`voiage` adapter contracts);
- deterministic open-provider fixtures, shared Rust facade, CLI, local stdio
  MCP server, default-deny external writes, human-only final screening
  authority, and receipt redaction;
- CiteWeft and Sourceright integration passports, consumer contracts, migration
  packets, parity machinery and rollback boundaries.

## Current source-bound Conductor and launch position

The canonical source reports:

- 45 tracks: 7 active (`38`–`44`) and 38 archived;
- 475 top-level tasks: 449 completed and 26 open evidence tasks (12 external
  Phase 3 gates and 14 Phase 4 live-acceptance/archival gates);
- 100 requirements checked by the roadmap-coverage validator;
- 237 acceptance assertions, all individually mapped (`track_level_only: 0`),
  under a bounded 73-gate catalog (57 static harness gates);
- Launch-preparation roadmap (`conductor/launch-preparation-roadmap.json`):
  1 `completed` (`LP-001`), 6 `partially_evidenced` (`LP-002`, `LP-005`,
  `LP-006`, `LP-007`, `LP-008`, `LP-010`), and 9 externally gated `not_started`
  (`LP-003`, `LP-004`, `LP-009`, `LP-011`, `LP-012`, `LP-013`, `LP-014`,
  `LP-015`, `LP-016`).

These are source-bound planning and evidence-debt counts. They are not a quality
score, release decision or claim that open external gates are satisfied.

## Admitted hosted checks on `410cd31b569d7b7ec2bb9a5ce13cf47339a536da`

The 25 successful hosted check runs across the 9 push/dynamic workflows covered:

- Rust 1.97.1 on Ubuntu, Windows and macOS (`CI` run `52246189152`);
- declared Rust version gate, formatting, Clippy, tests, docs and static
  contracts harness;
- LLVM line coverage enforcement at the `90%` admission floor (`Coverage` run
  `52246189038`);
- CodeQL across Actions, JavaScript/TypeScript, Python and Rust (`52246187482`)
  plus privacy and secret scanning (`52246189343`);
- Rust dependency, advisory, unused-dependency and `cargo-vet` policy
  (`52246189012`);
- vendored clean-room build and install smoke (`52246189013`);
- candidate public API and SemVer checks (`52246189046`);
- Kani, Miri, Loom and standard-library precondition suites (`52246189186`);
- FAIR research software metadata checks (`52246189069`).

Those checks establish compiler and repository-admission evidence for that exact
revision only. They do not establish live-provider correctness, methodological
validity, production security, usability, operational recovery, downstream
adoption or publication acceptance.

## Open critical evidence domains

### Providers and methodology

- Authorised, redacted live canaries for each claimed provider (`LP-004`, `38.6`,
  `41.2`).
- Completed provider terms, licence and data-handling review.
- DNS resolution and connection-pinning evidence for live endpoint security.
- Held-out real expert strategies, rights-cleared gold corpora, PRESS review and
  SEARCH-REPLAY (R7) registration/owner approval/execution (`LP-005`, `39.5`,
  `43.5`).
- Sealed retrieval, translation, deduplication and prioritisation evaluation
  (`LP-012`), plus methodology, usability and information-specialist calibration
  (`LP-011`).

### Interfaces, access and operations

- Authenticated Streamable HTTP with issuer, principal, tenant, region, scope,
  rate, replay, isolation and rollback evidence (`LP-003`).
- Durable, resumable and multi-replica task state with lossless subscription
  delivery and production load/cache evidence (`LP-002`).
- Durable retention/export policy closure (`LP-006`) and encrypted backup
  restore, incident and cancellation rehearsals (`LP-013`).
- 32-shard `nightly.yml` mutation triage (`verification/receipts/mutation-and-fuzz.json`)
  and `SR-20261226-232` `cargo-vet` exemption renewal before `2026-12-31`
  (`LP-010`).

### Ecosystem and distribution

- Real downstream consumer execution and round-trip qualification for ASReview,
  pybibx, bibliometrix, VOSviewer, `tobac`, `voiage` and external RO-Crate
  validators (`40.3`–`40.6`, `42.5`, `44.3`–`44.4`).
- CiteWeft and Sourceright producer/consumer canaries, dual-run parity, cutover
  and rollback rehearsal (`LP-009`).
- Generated SDK compilation, install smoke and tutorial walkthroughs (`LP-014`).
- Bounded institutional pilots, release signing, attestations, package
  publication and registry acceptance (`LP-015`, `LP-016`, `44.5`,
  `release/public-packages.json`).

## Permitted description

Searchright may be described as a **fixture-proven technical alpha with
exact-head cross-platform CI, 94.32% measured workspace coverage (90% admission
floor) and 14 open critical maturity domains**.

It must not be described as live-provider-proven, methodologically validated,
authenticated-hosted, production-ready, restore-proven, independently evaluated,
published or registry-accepted.

## Next evidence sequence

1. Review or renew expiring `SR-20261226-232` `cargo-vet` exemptions before
   `2026-12-31` and triage the 32-shard `nightly.yml` mutation matrix.
2. Execute legal provider policy review and authorised redacted live canaries
   (`LP-004`, `38.6`, `41.2`).
3. Qualify real external downstream consumers (`40.3`–`40.6`, `42.5`,
   `44.3`–`44.4`) and complete CiteWeft/Sourceright dual-run parity (`LP-009`).
4. Complete authenticated Streamable HTTP (`LP-003`), durable retention/export
   policy (`LP-006`) and encrypted restore/incident drills (`LP-013`).
5. Run human accessibility/usability calibration (`LP-011`), sealed evaluation
   (`LP-012`) and R7 SEARCH-REPLAY registration/execution (`43.5`).
6. Complete SDK install smoke (`LP-014`), bounded pilots, signed release and
   separately approved publication (`LP-015`, `LP-016`).
