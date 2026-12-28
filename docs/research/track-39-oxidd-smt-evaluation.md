# Track 39.4 Evaluation: OxiDD and SMT/SAT Reuse vs. Baseline Pure-Rust ROBDD

**Status:** Source-implemented evaluation (`RetainBaseline`). Local deterministic
tests execute across `evidence-search-core`, `searchright-validation` (including
`cargo test --locked -p searchright-validation --test engine_measurement`), and
`searchright`, with `Cargo.lock` and all `Cargo.toml` files kept frozen under
`cargo-vet` governance (`SR-20261226-232`), while hosted exact-head CI and
held-out real expert strategy scaling remain open. No wall-clock latency or peak
RSS numbers are invented or extrapolated in this document.

## Decision Summary

**Decision:** `AdoptionDecision::RetainBaseline` (do not adopt `oxidd`, `z3`,
or an external SAT/SMT solver into `evidence-search-core` or
`searchright-validation`).

The existing pure-Rust ROBDD kernel in
[`crates/evidence-search-core/src/bdd.rs`](../../crates/evidence-search-core/src/bdd.rs)
and [`crates/evidence-search-core/src/dialect_model.rs`](../../crates/evidence-search-core/src/dialect_model.rs)
already satisfies Track 39.1–39.3 requirements within explicit bounded
ceilings, preserves `#![forbid(unsafe_code)]`, respects the `1.88` neutral-crate
MSRV, and avoids expanding the workspace's `cargo-vet` risk-acceptance surface.

## Baseline Architecture and Hard `QueryEquivalenceBudget` Ceilings

The baseline implementation in `evidence-search-core` uses an arena-allocated
reduced ordered binary decision diagram (`BddArena`) with:

- Single-threaded `Vec<Node>` storage, `BTreeMap` unique table and apply cache,
  and Shannon reduction (`low == high` elision).
- Deterministic variable order: sorted `DeclaredPredicate` (`Text` before
  `SubjectHeading` before `Proximity`), yielding deterministic
  false-before-true lexicographic `first_assignment` witness seeds.
- Domain-separated `blake3:` root digests
  (`evidence-search/literal-field-membership/v1/robdd/blake3`) independent of
  internal arena IDs.
- Explicit step-by-step `WorkBudget` metering (`work_units`) and fail-closed
  `SemanticClassification::Unknown { reason: BudgetExceeded, .. }` on any bound
  exhaustion.

Exact bounds enforced by
[`QueryEquivalenceBudget`](../../crates/evidence-search-core/src/equivalence.rs)
and [`DeclaredSemanticsAssumptions`](../../crates/evidence-search-contracts/src/equivalence.rs):

| Resource | Default | Hard Ceiling | Enforcement Layer |
| --- | ---: | ---: | --- |
| Combined expression nodes (`max_input_nodes`) | 2,048 | 4,096 | Iterative preflight |
| Expression depth (`max_depth`) | 64 | 128 | Iterative preflight |
| Combined predicate text (`max_input_text_bytes`) | 65,536 | 262,144 | Iterative preflight |
| Primitive predicates (`max_variables`) | 64 | 128 | Variable collection |
| Allocated BDD nodes (`max_bdd_nodes`) | 8,192 | 32,768 | `BddArena::make_node` |
| Charged work units (`max_work_units`) | 250,000 | 1,000,000 | `WorkBudget::charge*` |
| Expansion map entries / values per key | — | 64 / 32 | Contract `Validate` |
| Synthesized witness items per field | — | 128 | Witness verification |

## Deterministic Measurement Suite (`engine_benchmark.rs`)

[`evaluate_bdd_engine_measurements`](../../crates/searchright-validation/src/engine_benchmark.rs)
validates caller-supplied `WorkloadMeasurement` records (tested directly in
[`crates/searchright-validation/tests/engine_measurement.rs`](../../crates/searchright-validation/tests/engine_measurement.rs)),
while the five deterministic query-family workloads execute live through
`evidence_search_core::analyze_declared_query_model` in
[`crates/evidence-search-core/tests/dialect_differential.rs`](../../crates/evidence-search-core/tests/dialect_differential.rs)
and end-to-end into `evaluate_bdd_engine_measurements` in
[`crates/searchright/tests/track39_validation_integration.rs`](../../crates/searchright/tests/track39_validation_integration.rs):

| Workload ID | Query Family | Target Variables | Expected Classification | Live `bdd_nodes` / `work_units` |
| --- | --- | ---: | --- | --- |
| `simple_4var` | Literal `Title` / `Abstract` / `TitleAbstract` equivalence | 4 | `equivalent` | Recorded live by `track39_validation_integration` |
| `pico_16var` | 4-facet PICO Boolean conjunction vs. omitted-comparator broadening | 16 | `broadened_superset` | Recorded live by `track39_validation_integration` |
| `vocab_trunc_24var` | MeSH explosion (12 headings) + `Title`/`Abstract` truncations (6 + 6) | 24 | `broadened_superset` | Recorded live by `track39_validation_integration` |
| `proximity_32var` | 6 ordered/unordered proximity pairs (`Title` + `Abstract`) + 2 `Keyword` terms | 32 | `broadened_superset` (or `unknown:budget_exceeded` if `max_variables < 32`) | Recorded live by `track39_validation_integration` |
| `budget_stress_probe` | 12-variable Boolean query under tightened `max_variables <= 4`, `max_bdd_nodes <= 4` | 12 (capped) | `unknown:budget_exceeded` (`within_budget: false`) | `0` / `0` (fail-closed) |

> **Measurement Boundary:** Deterministic `input_nodes`, `bdd_nodes`, and
> `work_units` are computed and asserted by local deterministic tests across
> `evidence-search-core`, `searchright-validation` (`engine_measurement`), and
> `searchright`, with `Cargo.lock` and all `Cargo.toml` files kept frozen under
> `cargo-vet` governance (`SR-20261226-232`). Hosted exact-head CI and held-out
> real expert strategy scaling remain open, and no wall-clock timing or RSS
> telemetry is invented or extrapolated.

## Multi-Criterion Solver Reuse Evaluation

| Criterion | Baseline (`evidence-search-core::bdd`) | `oxidd` | `smt_z3_or_sat` (`z3` / SAT) |
| --- | --- | --- | --- |
| **Memory & Boundedness** | Bounded `Vec<Node>` capped at `<= 32,768` nodes + deterministic `WorkBudget`. | Concurrent manager and lock-free tables optimized for `> 10^5–10^6` nodes; manager overhead is unneeded at `4–64` variables. | Native C++ heap (`z3`) or CDCL clause databases allocate outside `WorkBudget` and `max_bdd_nodes`, breaking deterministic cross-platform bounding. |
| **Security & `cargo-vet`** | Zero new crates; `#![forbid(unsafe_code)]`; covered by existing pure-Rust codebase. | Expands the unreviewed `cargo-vet` `safe-to-deploy` graph (workspace currently carries 232 temporary tuples under `SR-20261226-232` expiring `2026-12-31`) and uses unsafe concurrent internals. | `z3` / `z3-sys` requires C/C++ FFI (`unsafe`), violating `#![forbid(unsafe_code)]` and adding a native C++ parser/solver surface outside `cargo-vet`. Pure-Rust SAT adds unreviewed `safe-to-deploy` risk without unmet need. |
| **MSRV** | Neutral crates pin `1.88`; workspace pins `1.97.1` (`edition = "2024"`). | External `0.x` solver and transitive graph risk breaking the `1.88` neutral-layer MSRV floor required for Sourceright reuse. | `z3-sys` pulls in `bindgen`/LLVM/cmake and host C++ compiler dependencies, breaking pure-Rust `1.88`/`1.97.1` reproducibility and Track 24 WASM/WASI portability. |
| **Licence** | `MIT OR Apache-2.0`, zero additional third-party notices. | Core `oxidd` is `MIT OR Apache-2.0`, but transitive crates and optional bindings require additional `cargo-deny` notice checks. | Z3 is MIT and Rust SAT crates are typically `MIT OR Apache-2.0`, compatible in principle, but native static/dynamic linkage complicates binary notice compliance. |
| **Maintenance** | ~300 lines of self-contained pure Rust with zero `build.rs` or upstream churn. | Couples `Cargo.lock` and API stability to an external `0.x` decision-diagram project. | FFI bindings (`z3-sys`) frequently break across host OS toolchains, CI images, and cross-targets. |
| **Semantic & Contract Parity** | Native `first_assignment` false-first order, `blake3:` canonical roots, `WorkBudget`, and `RealizableDocumentWitness` verification. | Lacks native `WorkBudget` metering, Searchright's `blake3:` root encoding, and guaranteed false-first witness parity without wrapper layers. | Track 39.1–39.3 theories are finite propositional logic + bounded proximity axioms; SMT adds no expressiveness here and does not natively emit canonical structural digests. |

## Quantitative Revisit Triggers

Reopen this `RetainBaseline` decision only if at least one of the following
measurable conditions is observed:

1. **Held-out Strategy Exceedance (Track 39.5):** Real expert systematic-review
   strategies that are inside the declared model exceed
   `QueryEquivalenceBudget::default()` (`max_variables: 64` or
   `max_bdd_nodes: 8,192`) on `>= 10%` of valid queries due to BDD node
   explosion rather than unmapped constructs.
2. **Theory Expansion Beyond Propositional Logic:** Approved Track 39 scope
   adds non-propositional theories (for example, linear integer arithmetic over
   publication-date bounds or unbounded string/regex constraints) that cannot
   be lowered into `BddArena`.
3. **Interactive Latency / RSS SLO Breach:** Measured baseline execution on
   admitted `<= 64`-variable strategies breaches interactive CLI/MCP validation
   SLOs even after static variable-ordering heuristics in `BddArena`.
4. **Qualified Candidate Availability:** A candidate passes `cargo-vet`
   `safe-to-deploy` review, preserves `#![forbid(unsafe_code)]` with zero
   C/C++ FFI in `evidence-search-core`, compiles cleanly at MSRV `1.88`, and
   achieves 100% differential parity on witness realizability and fail-closed
   budget enforcement.

## Claim Boundary

This evaluation governs solver architecture selection inside Track 39.4 only.
Bounded declared-model comparison (`Equivalent`, `BroadenedSuperset`,
`NarrowedSubset`, `Incomparable`, or `Unknown`) never proves live database
retrieval equivalence, does not verify real-world study recall, and does not
waive compiler loss warnings or independent PRESS peer review.
