# Dataset collection integration work package

Receive the existing OmicsDI candidate from PR #853 and add DataCite cursor pagination plus GEO gds ESearch/ESummary. New adapters are explicitly registered by the dataset collection route, never by the generic MVP default. Parser fixture evidence and candidate CLI live qualification remain distinct.

Coordinating scope, acceptance and exact producer/consumer qualification pins are owned by
[Track 20](../20-broader-discovery/dataset-collection-20261218.md). This additive
package preserves existing track identities and historical acceptance evidence.
See [the collection contract and operation](../../../docs/dataset-collection.md)
for limits, failure states and ownership.

## Observed upstream hold

The first pinned hosted run passed 98 connector regressions. Its strict live
OmicsDI pagination check failed because the public service reported seven
results but returned an empty page at offset two with page size two. Independent
bounded requests reproduced inconsistent subsets, including a short first page
when requesting ten rows. This is retained as a failed source qualification,
not a successful zero-result search or a justified change of cursor semantics.

The parser remains strict and the collection export records this query as a
failed source. Unrelated source outcomes remain usable. The CLI canary runs
independently after an earlier failure so its source evidence is still retained;
the original failing qualification remains a failing job. No live support
promotion follows from the offline regressions or from a different query.

Evidence: [first live qualification](https://github.com/edithatogo/searchright/actions/runs/50254005316/job/154996496560).
