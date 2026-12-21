# Dataset collection integration work package

The shared ExecutionResult now reports whether the provider ended before page/record truncation and, for first-page runs, whether the returned
sequence met every reported total. Missing later cursors below the observed
maximum total produce an explicit partial-result warning. Dataset collection reuses registry admission, receipts, retries and transport limits; the GEO adapter admits each NCBI subrequest in the existing shared rate group. No second runtime is introduced.

Coordinating scope, acceptance and exact producer/consumer qualification pins are owned by
[Track 20](../20-broader-discovery/dataset-collection-20261218.md). This additive
package preserves existing track identities and historical acceptance evidence.
See [the collection contract and operation](../../../docs/dataset-collection.md)
for limits, failure states and ownership.
