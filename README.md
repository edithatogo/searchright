# Searchright

<!-- mcp-name: io.github.edithatogo/searchright -->

**Programmable, auditable systematic literature searching — from a research question to a versioned, reusable corpus.**

Searchright is a Rust-core research tool for designing, translating, validating, executing and updating multi-source literature searches. It preserves source observations, search strategies, record identity, provenance and the information needed to independently inspect a search. Its outputs are intended for evidence synthesis **and** bibliometric/scientometric analyses.

> **Project status: technical alpha (`not_ready` for 1.0).** Source implementations, deterministic fixtures, contracts, Rust API, CLI, local MCP server and agent skill exist. A complete live multi-source search-to-consumer workflow, methodological superiority, independently validated reproducibility, production hosting and publication/registry acceptance are **not** established. Consult [the evidence model](docs/vertical-slice-definition-of-done.md), [Conductor](conductor/tracks.md) and [GitHub Actions](https://github.com/edithatogo/searchright/actions) for revision-bound evidence. The [status snapshot](PROJECT_STATUS.md) (source: `verification/receipts/project-status-snapshot.json`) records the **observed 28 December 2026 main revision** `410cd31b569d7b7ec2bb9a5ce13cf47339a536da` and **last fully admitted revision** `410cd31b569d7b7ec2bb9a5ce13cf47339a536da` (25 passing check runs across 9 workflows; `94.32%` measured workspace line coverage on `49817a792daa3abf2e44ad8933cfb24af8cece93` with a `90%` governed admission floor). It is a dated exact-revision snapshot and is **not** a live dashboard.

## What Searchright does

| Stage | Purpose | Evidence boundary |
| --- | --- | --- |
| **Plan** | Record the research question, concepts, sources, limits, native strategies, changes and approvals | A validated protocol is not proof of a comprehensive search |
| **Translate and inspect** | Parse and compile source-specific strategies; surface unsupported features and possible semantic loss | Cross-database equivalence is conditional, not universal |
| **Acquire** | Apply bounded provider policies, paging, retry, cancellation, receipts and replay | Fixture-backed connectors do not imply authorised live access |
| **Reconcile** | Preserve source observations; conservatively deduplicate records while retaining identity links and disagreements | Bibliographic publications, reports and underlying studies remain distinct |
| **Export** | Produce a canonical CSL-JSON bibliography with versioned provenance/metadata sidecars and derived consumer views | CSV, RIS, BibTeX, Parquet and consumer files are **projections**, not competing canonical references |
| **Update and audit** | Track new/changed records, protocol amendments, update lineage, uncertainty and research artefacts | Historical exact replay needs preserved source responses or snapshots |

The **primary product boundary is systematic search and corpus construction**. Searchright is not intended to replace ASReview's screening/active learning, pybibx's analysis, bibliometrix, VOSviewer, or specialised synthesis tools. It supplies their inputs; optional adapters are independently qualified against real consumer versions.

### Canonical references and provenance

**CSL-JSON is the authoritative bibliographic representation.** Canonical reconciliation and reference integrity belong with [Sourceright](https://github.com/edithatogo/sourceright). Searchright retains stable CSL IDs, source-specific record identifiers, provenance and identity crosswalks. Structured cited-reference edges, authorship–affiliation relations, field-specific source observations, citation counts, licence/access restrictions and run histories belong in **versioned sidecars**, keyed to canonical references and corpus revision; they are not silently compressed into a bibliographic field.

Original source records remain available according to their rights and retention policies. Derived exports must document omitted or transformed fields and preserve a reversible mapping to canonical records where supported. Missing metadata is not interpreted as zero.

## Downstream research tools

| Consumer | Intended handoff | State |
| --- | --- | --- |
| **ASReview** | Deduplicated, identifier-stable title/abstract CSV/RIS export from canonical CSL-JSON + sidecars and return-event reconciliation | **Qualified against `asreview 3.3`** (Track `40.3`, PR `#939`: 3/3 CSV & RIS records, titles, abstracts, DOIs, exact title/DOI parity); full consumer round-trip (`40.6`) remains open. Searchright does not implement competing screening models |
| **pybibx** | Neutral JSON profile export with stable identifiers, explicit field-loss reporting, and refusal of Scopus/WoS/OpenAlex impersonation | **Neutral export verified against `pybibx 5.9.5`** (Track `40.4`, PR `#939`: `pbx_probe.__init__` checked, impersonation refused) |
| **bibliometrix / VOSviewer** | CSV/JSON exporters preserving available citation/affiliation edges and explicit missingness reporting | **Source-implemented** (Track 40); **R `bibliometrix` and VOSviewer GUI qualification (`40.5`, `40.6`) remain open** |
| **Generic CSL / tobac / voiage** | Consumer-neutral versioned CSL-JSON + sidecar + rights + identity manifest, deterministic full/delta corpora with typed change notices, and optional neutral `tobac`/`voiage` handoffs (no invented effect, risk-of-bias, or VOI calculations) | **Neutral handoffs & SemVer/tamper tests verified** (Tracks `44.3`–`44.4`, PR `#939`: `tobac` `7244045f`, `voiage` `6a5d2be0`, zero forbidden keys); **package/API release (`44.5`) remains open** |
| **Other tools** | Standard, versioned CSL-JSON and neutral provenance-aware projections | Contract-first interface; each adapter must demonstrate compatibility (external `roc-validator 0.14.0` on `ro-crate-1.1` recorded 35/38 passed and 3 findings in Track `42`, PR `#939`) |

The current implementation includes historical screening, ranking and reporting crates. These remain as compatibility and evaluation surfaces until migration is evidenced; **their presence does not change the intended ownership boundary**.

## Architecture

```text
Review question and source strategy
            │
   Searchright orchestration / Rust CLI / MCP / agent skill
            │
  evidence-search-contracts + evidence-search-core
            │
       Provider observations
            │
 Searchright source reconciliation and provenance
            │
      Canonical CSL-JSON  + versioned sidecars
            │
    ┌───────┼─────────┬────────────┐
 ASReview  pybibx  bibliometrix  Other consumers
```

- **[CiteWeft](https://github.com/edithatogo/citeweft)** owns document extraction and source spans; it is an optional one-way integration.
- **[Sourceright](https://github.com/edithatogo/sourceright)** owns canonical reference verification and reconciliation.
- **[Searchright](https://github.com/edithatogo/searchright)** owns systematic-search orchestration, search-specific evidence and corpus preparation.
- **`evidence-search-contracts` and `evidence-search-core`** provide neutral query/provider/receipt/runtime interfaces shared with appropriate consumers.

Network and consequential actions are deny-by-default, with explicit authorisation, budgets and source rights. Agent recommendations cannot silently amend strategies or assert human screening decisions. No source index is assumed immutable.

## Try the existing local interfaces

The following are source-backed CLI examples; they exercise local contracts and compilation, **not a validated live systematic review**. The workspace pins Rust 1.97.1 and uses a committed `Cargo.lock`.

```bash
./scripts/bootstrap.sh
cargo test --workspace --locked

cargo run --locked -p searchright-cli -- validate-plan contracts/examples/review-plan.yaml
cargo run --locked -p searchright-cli -- compile contracts/examples/search-strategy.yaml --dialect pubmed
cargo run --locked -p searchright-cli -- prisma contracts/examples/prisma-flow.json --format mermaid
cargo run --locked -p searchright-mcp
```

For broader repository verification run `./scripts/verify.sh` after installing the documented prerequisites. See [the docs index](docs/README.md), [architecture](docs/architecture.md), [contracts](docs/contracts.md) and [vertical-slice definition of done](docs/vertical-slice-definition-of-done.md). Live access requires separate provider policy, explicit authority and actual execution evidence.

## Research and development direction

Tracks `38`–`44` are **source-implemented and `fixture_proven`** (independent read-only Conductor reviews and hosted 3-OS CI recorded on `124867340d3ae0492c524614a3595dcb690eda13`), while remaining **active** for open external/live/consumer/human/publication gates:

- **Track 38**: bounded two-source PubMed/Europe PMC paging, atomic checkpoints, CSL export receipts and local retained replay.
- **Track 39**: declared-assumption conditional dialect semantics, witness verification and OxiDD/SMT baseline-retention evaluation (retaining zero-dependency pure-Rust `BddArena`).
- **Track 40**: canonical CSL-JSON with versioned sidecars and downstream projections (ASReview, pybibx, bibliometrix, VOSviewer).
- **Track 41**: distinct temporal/run identities, observation deltas, narrow safe invalidation, full-replay equivalence and Rust/CI baseline qualification over Salsa/DVC.
- **Track 42**: sidecar disclosure, deterministic evidence package manifests with RO-Crate 1.3/W3C PROV-O exports, non-destructive integrity notices and preserved-input replay.
- **Track 43**: evidence-location-aware PRESS/PRISMA-S audits, frozen reconstruction scenarios, uncertainty envelopes, deterministic verification of optional agent audits and draft SEARCH-REPLAY (R7) protocol contracts.
- **Track 44**: generic versioned CSL handoff manifests, deterministic full/delta corpora with typed change notices, optional neutral `tobac`/`voiage` handoffs and reproducible release-package contract checks.

Authorised live provider runs, real-consumer qualification, independent human assessment, held-out real expert strategies, R7 registration/owner approval/execution, optional TLSNotary/Salsa/DVC external adoption, and publication/registry acceptance **remain open**. The actively evolving [frontier roadmap](conductor/frontier-plan.md) and [research programme](docs/research/programme.md) cover search-translation fidelity, error/loss in reconciliation, the effects of corpus construction on bibliometrics, temporal search updates and external reconstruction.

The [CSL-first refinement and SEARCH-REPLAY protocol (PR #799)](https://github.com/edithatogo/searchright/pull/799) describe the proposed boundary and a metaresearch study of missing details in published search strategies, plausible reconstructions and retrieval uncertainty. **Source-implemented draft protocol contracts (Track 43) are not a registered study, an owner-approved execution or an accepted publication.**

Existing libraries and frameworks are preferred **only after** demonstrated behavioural parity and a practical advantage in maintenance, security, performance or interoperability. Track 39 retains the zero-dependency pure-Rust `BddArena` baseline over OxiDD/SMT under explicit revisit triggers (no external solver added); Track 41 retains the existing Rust/CI baseline (Salsa/DVC not added; DVC optional external only). Optional TLSNotary attestation, advanced semantic reasoning and workflow integrations have separate value and evidence gates.

## Evidence, maturity and limitations

Searchright separates *contracted*, *source implemented*, *compiler verified*, *fixture proven*, *authorised live proven*, *externally validated* and *publicly accepted*. A passing static check does not prove a live database search; a matching hit count does not prove identical records; a portable research package does not establish search completeness.

The repository's Conductor inventory currently includes **45 track identities** (38 archived, 7 active), **475 top-level tasks** (449 completed, 26 open external/archival gates), **100 requirements** and **237 acceptance assertions** (`237` individually mapped to source symbols, tests and evidence; `track_level_only: 0`) under a bounded 73-gate catalog. The launch-preparation roadmap tracks **1 completed** (`LP-001`), **6 partially evidenced** (`LP-002`, `LP-005`, `LP-006`, `LP-007`, `LP-008`, `LP-010`) and **9 externally gated `not_started`** packages (`LP-003`, `LP-004`, `LP-009`, `LP-011`–`LP-016`). These counts are planning/traceability facts, not measures of research validity; see [the canonical track index](conductor/tracks.md) for changes.

Searchright does not certify whole-literature recall, scientific truth, medical decisions, legal compliance or journal acceptance. It does not bypass licensed access, silently discard ambiguous records or claim autonomous human-equivalent systematic reviews.

## Licence

MIT OR Apache-2.0. Third-party source records, abstracts, full texts, data and proprietary database access retain their own terms.
