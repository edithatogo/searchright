# Cargo-vet trust governance

Searchright requires `safe-to-deploy` for normal dependencies and
`safe-to-run` for development-only dependencies. An advisory, licence scan or
successful build does not satisfy this source-review requirement.

## Peer audit imports

The repository imports audit evidence from four established Rust projects:

- Bytecode Alliance's Wasmtime audit registry;
- Embark Studios' Rust ecosystem audit registry;
- Mozilla's supply-chain audit registry; and
- Zcash's Rust ecosystem audit registry.

The exact URLs are allowlisted by `scripts/check_cargo_vet_governance.py` and
the fetched evidence is pinned in `supply-chain/imports.lock`. These are peer
audit claims with preserved attribution. They are not Searchright-authored
audits and do not establish that every locked dependency has been reviewed.

At the locked dependency graph on 2026-08-12, these imports reduced the
unreviewed set from 273 dependency versions to 242: 225 require
`safe-to-deploy`, 17 require `safe-to-run`, across 229 unique crate names.
Before accountable backlog acceptance, `cargo vet --locked` therefore failed
closed.

## Residual review path

The preferred resolution is a dependency-review campaign:

1. remove unused or unnecessarily duplicated dependencies;
2. upgrade or constrain versions to audited paths when that is compatible with
   the MSRV and public contract;
3. import additional authoritative peer audits only after reviewing their
   ownership, criteria mapping and URL stability; and
4. perform and record Searchright audits for the exact residual versions,
   prioritising cryptography, TLS, native build scripts, proc macros and network
   runtimes.

An exemption is a temporary risk acceptance, not audit evidence. The accountable
owner authorised the August 2026 baseline only as exact crate-version-and-criterion entries with a
linked GitHub issue, rationale, risk summary, replacement plan, decision
evidence and an expiry no more than 90 days after proposal. Wildcard publisher
trust is prohibited. Those historical baseline exemptions were linked to issue
#241 and expired on 2026-11-10. Their original decisions remain in the ledger;
the separate 17 December decision below does not rewrite that deadline. The
dependency-review backlog remains open until qualifying audits replace the
temporary risk acceptances.

## Obsolete exemption retirement (2026-11-06)

The all-features locked dependency graph no longer contains eleven exact versions
covered by historical exemptions. Those exemptions were removed, and their
original proposal IDs, approvals and expiry dates remain in the ledger with
`status: retired` and a linked retirement receipt. A retired proposal cannot
authorise a reintroduced exemption.

This reduces effective exemptions from 258 to 247; it does **not** reduce the
247 active source-review gaps. The remaining deadline is still 2026-11-10.
Refreshing the four approved peer registries in a temporary store did not close
additional exact-version gaps. No refreshed imports, publisher trust, new audit
certifications or expiry extensions are part of this retirement.

The governance checker rejects effective cargo-vet exemptions without matching,
unexpired approvals. Even an approved exemption must be added separately to
`config.toml`; a proposal alone has no effect on CI.

## Peer audit promotion and exemption retirement (2026-11-08)

Twelve exact versions covered by temporary backlog exemptions were proved fully
audited by authoritative upstream peer maintainers in the allowlisted Bytecode
Alliance, Mozilla, and Zcash registries:

- `futures 0.3.34` (Bytecode Alliance: Pat Hickey)
- `futures-channel 0.3.34` (Bytecode Alliance: Pat Hickey)
- `futures-core 0.3.34` (Bytecode Alliance: Pat Hickey; Mozilla: Alex Franchuk)
- `futures-executor 0.3.34` (Bytecode Alliance: Pat Hickey)
- `futures-io 0.3.34` (Bytecode Alliance: Pat Hickey)
- `futures-macro 0.3.34` (Bytecode Alliance: Pat Hickey)
- `shlex 2.0.1` (Bytecode Alliance: Alex Crichton; Mozilla: Emilio Cobos Álvarez)
- `signature 2.2.0` (Zcash: Jack Grigg)
- `simdutf8 0.1.5` (Mozilla: Henri Sivonen)
- `sync_wrapper 1.0.2` (Mozilla: Alex Franchuk)
- `tracing-core 0.1.36` (Bytecode Alliance: Alex Crichton; Mozilla: Alex Franchuk)
- `untrusted 0.9.0` (Mozilla: Alex Franchuk)

Refreshing `supply-chain/imports.lock` from the four allowlisted registries
and verifying with `cargo vet --store-path supply-chain --locked --frozen --no-minimize-exemptions`
confirmed these twelve crates satisfy `safe-to-deploy` via qualifying peer
audit chains. Their temporary exemptions were removed from `supply-chain/config.toml`,
and their ledger proposals were updated to `status: retired` with linked
receipt `verification/receipts/track-16-peer-audit-promotion-2026-11-08.json`.

This increases fully audited dependencies from 48 to 61 (+13) and reduces
effective exemptions from 247 to 235 (-12). Note that `openssl-probe 0.2.1` was
inspected but retains its unreviewed exemption as it lacks a complete peer
`safe-to-deploy` chain, and `untrusted 0.7.1` retains its unreviewed exemption.
The remaining 235 exemptions retain the 2026-11-10 deadline.

## Locked dependency reconciliation (2026-11-09)

Automated updates raised the vendored Noyalib minimum versions for `libm` and
`rustix` without updating the workspace lockfile. Restore their original upstream
requirements (`0.2` and `1.1.4`, also recorded in `Cargo.toml.orig`) so the
committed `libm 0.2.6` and `rustix 1.1.4` graph remains usable with `--locked`.
The existing Mozilla audit covers `libm 0.2.6`; `rustix 1.1.4` retains its existing
temporary exemption. This changes neither locked versions nor accepted reviews.
Reintroduce higher minimum versions together with a coherent lockfile, qualifying
review evidence and native checks; the observed `libm 0.2.16` audit gap remains
unresolved for that future upgrade.

## Deadline remediation sequence

As of 7 November 2026, the active set is 230 `safe-to-deploy` and 17
`safe-to-run` exemptions. The existing checker accepts their 10 November expiry
through that runner calendar date and rejects them from 11 November. This plan
does not renew an exemption or certify a dependency. Keep work in Track 16 and
issue [241](https://github.com/edithatogo/searchright/issues/241), using the
existing Cargo Vet store and proposal history.

Budget 2–4 agent hours for the first triage, plus native execution/download time.
Estimate actual source-review work after the first measured batch; there is no
evidence supporting completion of all 247 reviews within three days.

1. Reproduce the locked graph and Cargo Vet result, then use a temporary copy of
   the store for suggestions, one refresh of the four approved registries and
   pruning analysis. Preserve command failures separately from audit gaps.
2. Compare the refreshed suggestions with the committed snapshot. Inspect any
   imported change before promoting it and preserve peer attribution. The
   6 November refresh found no additional complete paths; do not assume a new
   refresh will resolve the backlog.
3. Assign at most two review batches in parallel, prioritising security exposure
   and then the actual full/delta review size. Retire an exemption only after the
   resolver proves it unnecessary or qualifying audit evidence replaces it.
4. Record the measured residual set and revised estimate by 9 November, using the
   existing issue/PR and CI artifacts. Where gaps cannot be resolved by the
   deadline, present the exact versions, exposure, proposed duration and next
   remediation to the owner for a concrete decision. Existing expiry enforcement
   continues until such a decision actually exists.

| Review batch | Starting scope |
| --- | --- |
| Network, authentication and cryptography | TLS/runtime audit roots below; `aws-lc-rs`, `aws-lc-sys`, `ring`, `jsonwebtoken`, `reqwest`, `rmcp` and certificate verification/discovery |
| Build execution and generated code | `cc`, `cmake`, `jobserver`, `pkg-config`, `proc-macro2`, `quote`, `syn`, `serde_derive` and `rmcp-macros` |
| Short residual reviews | Select from actual Cargo Vet suggestions; small utility crates are candidates, not automatically safe |
| Remaining data/platform and development dependencies | Preserve all 17 development-only gaps; build/test dependencies execute code too |

Do not equate absence from `Cargo.lock` with an obsolete exemption. Three current
exempted versions support delta-audit chains to locked versions:

| Exempted root | Existing audit path to the locked version |
| --- | --- |
| `rustls 0.23.43` | Local delta to `0.23.46` |
| `rustls-webpki 0.103.13` | Bytecode Alliance deltas through `0.103.15` to `0.103.16` |
| `tokio 1.53.1` | Local delta to `1.54.1` |

A qualifying full review of the root, another complete qualifying audit path,
or a full review of the locked version is needed before removing those roots.

### Use existing Cargo Vet commands

Run from the repository root with the pinned native tools. The temporary store
keeps exploratory refresh/pruning away from accepted records:

```bash
vet_review_dir="$(mktemp -d)"
mkdir "$vet_review_dir/supply-chain"
cp supply-chain/config.toml supply-chain/audits.toml supply-chain/imports.lock "$vet_review_dir/supply-chain/"
cargo fetch --locked
cargo metadata --locked --offline --all-features --format-version 1 > "$vet_review_dir/metadata.json"
cargo vet --store-path "$vet_review_dir/supply-chain" --locked --frozen --no-minimize-exemptions
cargo vet --store-path "$vet_review_dir/supply-chain" --locked --no-registry-suggestions --output-format=json suggest > "$vet_review_dir/suggestions-before.json"
cargo vet --store-path "$vet_review_dir/supply-chain" --no-minimize-exemptions --no-registry-suggestions
cargo vet --store-path "$vet_review_dir/supply-chain" --locked --no-registry-suggestions --output-format=json suggest > "$vet_review_dir/suggestions-after.json"
cargo vet --store-path "$vet_review_dir/supply-chain" --locked --frozen prune --no-imports --no-audits
```

Inspect each command's result before proceeding; the unlocked check performs the
single configured-registry refresh. Review selected packages with `cargo vet
inspect --mode local` or `cargo vet diff --mode local`, preserving exact versions
and published source identity. See the official [command reference](https://mozilla.github.io/cargo-vet/commands.html).
These are execution instructions, not a claim that the new triage was run.

Each completed batch must bind reviewed source to its published crate/checksum,
attribute the actual reviewer, identify any qualifying delta base, and retire
only resolved proposal entries without changing historical decisions. Run the
existing governance regressions/checker and `cargo vet --locked --frozen
--no-minimize-exemptions`; dependency/feature changes also need native behaviour
checks. Report remaining review gaps separately from obsolete exemptions removed.
Do not use publisher trust, automatic renewal or regenerated exemptions to turn
an unresolved review into a passing claim.


## December 2026 correction and review

See [measured December triage and exact source review](cargo-vet-december-triage-2026-12-05.md). Three expired audit-chain roots were reclassified accurately without restoring their removed exemptions. The original deadline remains expired; current security admission still requires qualifying exact evidence or a separate accountable decision under the unchanged policy.

## Exact owner decision of 17 December 2026

The owner explicitly approved the presented **232 exact current dependency
tuples**, with the statement "I approve". The immutable approved inventory has
SHA-256
`cec90b4644f0282a34b4263f9983abed13ee7b9f08a37daf8974bca20c6194b3`.
The [separate owner decision](../../verification/receipts/track-16-dependency-risk-approval-20261217.json)
preserves the received statement and its recording metadata; the recording
timestamp is not represented as the user's unavailable message-send timestamp.
The [approved inventory](../../verification/receipts/track-16-dependency-risk-inventory-20261217.json)
is retained byte-for-byte, including its original proposal status. That proposal
file does not itself grant authority: the separate decision does.

The acceptance covers **214 safe-to-deploy and 18 safe-to-run tuples**, each bound
to its exact crate, version, registry and archive checksum. It applies only to
the graph at source revision
`83431d632ec01ce51af1ea5eb49e9feb86cf6a5b`,
whose Cargo.lock SHA-256 is
`8bbb29a9386fc2bbd13a96197271e85552bb814b3e8f9da89ead7a6448387e85`.
The decision binds all 32 relevant workspace/path manifests, the Rust toolchain
selection, and relevant present or absent Cargo configuration files. A feature
or dependency-kind change therefore cannot inherit the acceptance merely by
leaving Cargo.lock unchanged.

The deadline is **2026-12-31 under the existing runner-calendar rule**:
the checker accepts that calendar date and rejects the decision from
**2027-01-01**. There is no automatic extension. The proposed dates differ by
14 days and span 15 inclusive calendar dates. This is temporary acceptance of
unresolved source-review risk, not source-audit evidence, publisher trust or
a safety certification.

### Separate records and preserved history

New proposals CVX-0260 through CVX-0491 record decision SR-20261217-232.
All 259 prior proposal records remain in the ledger with their original
owner, rationale, risk summary, replacement plan, issue, decision evidence,
proposal/decision timestamps and expiry. An additive history_transition closes
the old approved status without replacing those original fields. Reconstructing
the prior ledger from those transitions must match its recorded canonical hash.

Of the 218 previously approved records, 212 are now explicitly expired and six
are retired independently of the new acceptance:

| Historical proposal | Exact version | Retirement basis |
| --- | --- | --- |
| CVX-0058 | futures-sink 0.3.34 | Pinned Bytecode Alliance full audit at 0.3.27, Mozilla delta to 0.3.28, then Bytecode Alliance deltas to 0.3.31 and 0.3.34 |
| CVX-0113 | pastey 0.2.3 | Pinned Bytecode Alliance full audit at 0.2.1 and Mozilla delta to 0.2.3 |
| CVX-0161 | serde 1.0.229 | Absent current lock; no retained local or pinned full/delta/wildcard audit-root role |
| CVX-0162 | serde_core 1.0.229 | Same absence and audit-root finding |
| CVX-0163 | serde_derive 1.0.229 | Same absence and audit-root finding |
| CVX-0165 | serde_json 1.0.151 | Same absence and audit-root finding |

The two peer paths are qualified with the pinned resolver in the
[candidate admission record](../../verification/receipts/track-16-dependency-admission-20261217.json).
The six retired versions are excluded from the new approved inventory.
No old exemption deadline was extended.

The already expired rustls 0.23.43, rustls-webpki 0.103.13 and tokio 1.53.1
roots remain expired. The new decision names their current targets directly.
The November description of untrusted 0.9.0 as fully audited was incomplete:
its pinned delta depends on the still-unreviewed 0.7.1 root. Both current
untrusted versions are included independently in the new exact acceptance.
The windows-result 0.4.1 scope is narrowed to safe-to-run.

### Enforcement and evidence boundaries

The checker pins the complete owner receipt and approved inventory digests,
requires the complete 232 active ID/tuple set, validates every locked source
and checksum, and verifies the original ledger history and graph inputs.
Removing a current record, relabelling it, silently marking it retired, or
stripping all mutable decision markers cannot turn the current decision into
a successful zero-exemption metadata check. A later scope change requires its
own reviewed reconciliation with qualifying evidence; this implementation
does not silently prune the recorded decision.

The existing four-peer allowlist, publisher-trust prohibition, 90-day maximum,
historical November deadline and Track 06 special restriction remain intact.
The ledger schema names the new decision/history fields explicitly and retains
additionalProperties=false; its positive and adversarial regressions run in the
existing CI Python validation environment with exact-pinned dependencies.
The production governance scripts remain standard-library-only.

All acceptance and test results, source/tool identities, pinned Cargo Vet 0.10.2
qualification and receiving-head CI status belong in the single
[candidate admission record](../../verification/receipts/track-16-dependency-admission-20261217.json).
The owner decision does not waive Cargo Vet, advisory, build, test, coverage,
thread-resolution or branch-protection gates, and does not promote the archived
Track 16 evidence level. The substantive source-review campaign remains open.


## 2026-12-26 graph re-approval

Dylan approved re-approval of the current cargo-vet graph on 2026-12-26. Decision `SR-20261226-232` supersedes `SR-20261217-232` for the current graph; expiry remains 2026-12-31 with no automatic renewal. Receipt: `verification/receipts/track-16-dependency-risk-approval-20261226.json`. Inventory: `verification/receipts/track-16-dependency-risk-inventory-20261226.json`. Baseline: `b1ff55c6b6e1766158f71da41c4c0e97ddc2ac65`. Approved tuples: 232. Identity updates: [('anyhow', '1.0.104', '1.0.105'), ('blake3', '1.8.6', '1.8.9'), ('constant_time_eq', '0.4.2', '0.6.2'), ('rmcp', '3.12.0', '3.16.0'), ('smallvec', '1.15.2', '1.16.7')]. Temporary acceptance of unresolved source-review risk, not an audit or safety certification.
