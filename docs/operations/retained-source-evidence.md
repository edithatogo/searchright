# Retained source evidence verification

This candidate workflow checks local derivation for successful Europe PMC JSON
pages. It verifies that the original request, ordered retained responses,
normalized record sequence and source receipt agree. It does not authenticate
a server, TLS session, certificate, timestamp or notary.

The implementation reuses the connector request builder and parser, shared
provider execution engine, existing receipt/byte-commitment checks and the
standard review-bundle verifier. No live request is made.

## Verify one evidence input

Build the normal CLI with its default, network-free features:

```bash
cargo build --locked -p searchright-cli
target/debug/searchright report verify-source-evidence evidence.json
```

The input is the serialized `searchright::RetainedSourceEvidence` type:

| Field | Required content |
| --- | --- |
| `schema_version` | `org.searchright.retained-source-evidence.candidate.v1` |
| `original` | The unmodified `SearchRequest`, including initial cursor and execution policy |
| `receipt` | The `SourceReceipt` for that original request |
| `records` | All ordered normalized records claimed by that receipt |
| `exchanges` | Every successful page consumed by the run, in order |

Each exchange contains `request`, `response` and `commitment`. The request
string must exactly match `EuropePmcRequest::canonical_retained_request()` for
the original query/page size and the cursor obtained from the preceding
response. This is an explicit application-level representation, not a claim
to have captured actual transport bytes. The response string retains the
exact UTF-8 JSON body used for its byte commitment; do not parse and
reserialize it before hashing.

The parser version is selected by the verifier's compiled connector, not an
input-provided version assertion. Records reconstructed from those parsed
pages must match every submitted field after normalizing only the generated
receipt identifier. Page and record caps use the original policy. The
verifier does not replay external pacing, retries or cache effects.

This bounded candidate profile accepts at most 64 successful pages and 16 MiB
of aggregate retained request/response bytes. Each response must also fit the
original response-byte limit when that optional policy is configured. The CLI
accepts at most 64 MiB of input JSON.
Missing, extra, reordered, inconsistent or ambiguous pages fail verification.

Success reports `verification_scope: local_request_response_record_binding`
and `transport_authenticated: false`. A local hash by itself is insufficient:
the verifier also checks the request target, cursor sequence, parser output
and receipt bindings. An altered record or response is rejected even when
its separate local digest has been recomputed.

## Verify through MCP

The read-only `verify_source_evidence` tool accepts the same evidence JSON as
the string-valued `document` argument. It checks the 64 MiB input limit before
parsing and calls the same facade verifier as the CLI. Its closed output
schema requires the local verification scope and `transport_authenticated:
false`, together with the receipt identifier and verified page/record counts.
Invalid input produces a governed error rather than a successful structured
verification result. The tool requires no network or storage authority.

## Verify evidence retained inside a review bundle

Use the existing `scripts/review_bundle.py pack` command with an entry
whose role is `source-evidence`, for example:

```json
{
  "source": "evidence.json",
  "path": "source/europe-pmc.json",
  "role": "source-evidence",
  "media_type": "application/json"
}
```

Then verify the archive and selected evidence entry together:

```bash
python scripts/verify_source_bundle.py review.srpack \
  --evidence-path source/europe-pmc.json \
  --verifier target/debug/searchright
```

Select the trusted local verifier binary explicitly. The script never takes
an executable location or command from the bundle. It copies the bounded
archive to a private temporary snapshot, runs the existing archive verifier,
reads only the declared evidence member without general extraction, checks
the bundle/review identity binding, and invokes the native read-only verifier.
Temporary files are removed when the operation ends. The archive is limited
to 64 MiB for this candidate workflow.

## Evidence and remaining work

The focused regressions are:

```bash
cargo test --locked -p searchright --test retained_source_evidence
cargo test --locked -p searchright-cli --test source_evidence_e2e
cargo test --locked -p searchright-mcp --all-features --test live_client_conformance
```

They cover multiple pages, the original record cap, independently recomputed
mismatched inputs, parser-version/run bindings, the executable CLI and a
complete synthetic `.srpack` round trip. The bundle test also rejects a
different review identity. The official MCP client tests exercise the tool in
both supported protocol eras, including rejection of an altered record whose
local receipt digest was recomputed.

These tests are network-free fixture evidence. Their passing does not establish
live response capture, PubMed's multi-request mapping, retry/timing authenticity,
certificate verification or notary trust. Those original Track 38 obligations
remain open. This candidate format is not a newly frozen canonical contract,
and no track lifecycle or evidence level is promoted by adding the workflow.
