# StandardFlow integration boundary

SearchRight and StandardFlow are complementary systems, not interchangeable implementations.

## Authority

SearchRight owns review planning, source selection, query translation, retrieval, deduplication, screening, record–report–study linkage, living-update lineage and the authoritative PRISMA count ledger. StandardFlow owns standards identity and versions, applicability, normalized requirements, evidence expectations and standards-derived artefact rendering.

## Exchange

SearchRight may consume an exact-pinned, rights-cleared Canonical Standard Pack and artefact recipe. It may emit a versioned `review_flow` evidence envelope containing its authoritative counts and lineage reference. StandardFlow may validate the envelope against the selected recipe and render it; it cannot alter screening decisions, silently repair inconsistent counts or infer absent lineage.

## Failure and rollback

The integration is local, read-only, network-off and write-off by default. SearchRight retains its current versioned standards packs and native rendering path as the degraded mode. Pin changes require review of schemas, rights, fixtures and semantic differences. A failed canary restores the prior pin and preserves the receipt.

The verified StandardFlow foundation is pinned at `f1e7b6c6e283865c1b7dbb34dbe33d8bf6f6c799` from `edithatogo/standards_check#59`. The primary foundation contract and Rust gates passed at this revision; merge, consumer parity and external validation remain separate evidence.

## EQUATOR published-directory discovery candidate (not active)

[StandardFlow PR #112](https://github.com/edithatogo/standards_check/pull/112) has merged and provides a published-only directory, pinned at producer revision `f02701c4b6139c6d588b3bfcccbf2e7ef3069bb9` with **719** source paths, Git blob IDs and links. [`integration/candidates/equator-directory-20261123.json`](../integration/candidates/equator-directory-20261123.json) records a **proposed, read-only consumer reference** without changing the older active StandardFlow integration passport or SourceRight search/reporting contracts.

To validate explicitly acquired producer bytes offline:

```sh
python scripts/check_equator_directory_reference.py --catalogue /path/to/standards_check/source/equator/discovery.json
python -m unittest tests.test_equator_directory_reference
```

The producer's existing 56-entry legacy reconciliation is maintained separately by [StandardFlow PR #127](https://github.com/edithatogo/standards_check/pull/127); candidate guideline identity is not source-text or methodological validation. The existing integration lock remains unchanged.

The validator checks the exact Git blob hash, pinned producer/upstream revisions, identity conservation, and unknown-content/rights rejection. It **does not fetch source data**, recommend standards, transcribe checklists, approve licence rights, change review policy, or claim an executing cross-repo adapter. Runtime selection and real downstream evidence remain with [#843](https://github.com/edithatogo/searchright/issues/843); only a subsequent rights-qualified producer/consumer contract can activate the integration.

## Optional analytical discovery snapshot (Track 13 / Track 08)

A separate experimental, read-only consumer accepts the producer's
`dev.standardflow.equator-analytical-snapshot.v1` manifest with four typed
Parquet tables. It requires the manifest digest, producer commit and upstream
source revision as explicit arguments; historical replay additionally requires
opt-in. No canonical pack, review state, screening decision or PRISMA count
can change. All rights remain unassessed and conflicts remain held. The
existing canonical integration passport and lock are deliberately unchanged.

The initial qualification input is [producer historical replay 14918300555](https://github.com/edithatogo/standards_check/actions/runs/45388593899/artifacts/14918300555):
720 identities, 145 acquisitions, 95 item fingerprints and 2241 review
findings. Manifest SHA-256
`d8bc7e97d1644967e90f7ff6b1b61f3cdba30e43f8e5b1a3e94be1c4b716f893`,
producer tested merge revision `e68ece5dfdbeb1a312cea632686e3c58a9125003`,
source revision `d74413b15d266334067e1e5c104957601be3ba6c`.
This is an immutable historical replay, not a fresh acquisition or a
production integration pin. The artifact is retained for 90 days; promotion
requires an approved durable publication and consumer evidence. A new
manifest requires explicit review and pins, never automatic substitution.

```sh
python -m pip install -r requirements/standardflow-analytics.txt
python scripts/check_standardflow_analytical_snapshot.py /path/to/unpacked-snapshot \
  --manifest-sha256 d8bc7e97d1644967e90f7ff6b1b61f3cdba30e43f8e5b1a3e94be1c4b716f893 \
  --producer-revision e68ece5dfdbeb1a312cea632686e3c58a9125003 \
  --source-revision d74413b15d266334067e1e5c104957601be3ba6c \
  --allow-historical-replay
```

The output is a JSON validation receipt, not imported review state.
The optional hosted canary retrieves the exact historical artifact and
runs the same local checker; it cannot select or approve a reporting
guideline. The consumer and producer qualifications are separate.
Tracked by [#843](https://github.com/edithatogo/searchright/issues/843)
and [StandardFlow #142](https://github.com/edithatogo/standards_check/pull/142).

### Observed cross-repository evidence

The historical consumer canary [run 45389077100](https://github.com/edithatogo/searchright/actions/runs/45389077100) passed. Its [receipt 14918081392](https://github.com/edithatogo/searchright/actions/runs/45389077100/artifacts/14918081392) records all four counts, two held identity conflicts, zero pack promotions and zero review-state mutations. Receipt SHA-256 `8a567602a2e2f930f6587bda08b00a77ca0e6d52ac71d04cfd267ed5328e1b7e`.

The producer also completed a separate [fresh acquisition snapshot 14916344312](https://github.com/edithatogo/standards_check/actions/runs/45388593899/artifacts/14916344312), manifest SHA-256 `7cf2f7505805d4577ce735c9db2a8c99afef0a2f87afe87f0604602510e3f5af` at the same producer and source revisions. It contains 720 identities, 160 acquisition records, 52 item fingerprints and 2267 review findings. The fresh acquisition observed TRIPOD+AI 52 rows while five priority editions were held; do not replace the historical CONSORT/SPIRIT fingerprints merely because this snapshot is newer. Both artifacts are candidate evidence, not standards pack releases.
