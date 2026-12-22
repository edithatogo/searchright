# Dataset collection integration work package

Collection requires the facade's existing `searchright/live` dependency feature, explicit --live selection and a manifest granting live access. The CLI delegates to the facade, which rejects a live request when that feature is absent. It reuses guarded transport and bounded provider admission. This local metadata route does not alter generic review/MCP live-authority denials, claim zkTLS evidence or produce a signed revision attestation.

Coordinating scope, acceptance and exact producer/consumer qualification pins are owned by
[Track 20](../20-broader-discovery/dataset-collection-20261218.md). This additive
package preserves existing track identities and historical acceptance evidence.
See [the collection contract and operation](../../../docs/dataset-collection.md)
for limits, failure states and ownership.
