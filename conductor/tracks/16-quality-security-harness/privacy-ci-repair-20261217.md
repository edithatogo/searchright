# Exact historical fixture review for Privacy and Security CI

Primary track: 16. Affected tracks: 16, 28.

## Observed failure and bounded repair

The [scheduled full-history Security job](https://github.com/edithatogo/searchright/actions/runs/49372583197/job/151949101795)
on main `444c5199c0887c0259fe47c3d2545b5c6b877d6d` ran Gitleaks 8.24.3
and reported three historical deterministic fixtures. Source review and a replay
with that same version confirmed each exact commit, path, rule and line.

`.gitleaksignore` records only those three historical fingerprints. They bind
immutable occurrences in the redaction checker, institutional redaction test
and disposable review-bundle rejection test. Their source roles were checked
against the actual historical contents; public visibility was not the basis
for review. No rule, directory, file type, current content or future occurrence
is exempted. Existing Gitleaks configuration and workflow remain unchanged.

## Native verification

The upstream Gitleaks 8.24.3 Linux archive was verified against its published
SHA-256 `9991e0b2903da4c8f6122b5c3186448b927a5da4deef1fe45271c3793f4ee29c`.
The complete main ancestry was scanned with explicit full-history merge diff
handling and external diff/text conversion disabled.

- Before the exact review: exit 1; the three historical fixture identities.
- After the exact review: exit 0; no findings.
- Boundary control: the same historical redaction fixture was committed anew
  in a disposable repository with the candidate ignore file. It still produced
  exit 1 and the expected new, unreviewed fingerprint.

Reports were temporary and access restricted; only safe finding identities and
exit results were retained. This is source/scanner evidence, not a claim that
the consumer's required hosted checks or dependency audit policy have passed.

## Shared scanner follow-up — 17 December checkpoint

The independent shared Privacy workflow then pinned
`985503bc8eae58e7d6ef36a6e5427d0077e0193c`. Its full scan reported four
nonsecret identities and 31 complete decimal fields from an intrinsically
synthetic benchmark. Their exact source identities were independently reviewed
and a producer candidate was prepared in repository-standards. Consumer
adoption requires protected producer qualification and a separate receiving
scan. The local fingerprints do not alter that trusted shared scanner.

The outstanding dependency advisory and Cargo Vet governance gates remain in
force. This repair does not claim a complete personal-data audit or resolve
binary artifact inspection limitations.

## Protected producer receiving — 20 December 2026

The exact producer review is now received through
[repository-standards PR 557](https://github.com/edithatogo/repository-standards/pull/557)
at `17e441519f221e5458395edf72473092dd42c6c0`. The final producer head
`047bf0a4da50747604ca283a1f922c388c077e34` and receiving revision have
the same source tree. The receiving
[policy gate](https://github.com/edithatogo/repository-standards/actions/runs/50273683346/job/155062125119)
passed 264 modules and 3,345 tests with zero failures or errors and 75 explicit
skips. The actual [native behavioral job](https://github.com/edithatogo/repository-standards/actions/runs/50273683134/job/155062124744)
passed all 82 privacy and 47 secret
regressions; its seven SearchRight cases ran without skips. The composite
action canary and both CodeQL analyses also passed.

This consumer now pins that immutable receiving revision. Its existing action
inputs remain compatible; the producer installs its own isolated Python 3.15.2
runtime. Exactly four historical nonsecret identities and 31 synthetic numeric
spans are reviewed. Earlier registry entries, scanner rules, severity, current
content and staged-mode enforcement remain intact.

The consumer branch receives current main
`b3a0435d45fcb8d0268bf3a2c4b71e0c5fd7e593` through an ordinary merge.
That includes the separately qualified dependency repair in PR 846. The source
SBOM and source hash inventory are regenerated for the changed action pin.
Current receiving qualification remains required: the historical local full scan
is not a scan of this new source. The workflow-dispatch path performs a complete
history and tracked-text scan; its actual result, exact source and any advisory
or binary-coverage limits must be retained before claiming receiving success.

## Shared Rust documentation receiving — 20 December 2026

This candidate receives the shared documentation repair in
[PR 872](https://github.com/edithatogo/searchright/pull/872), published at
`6fd5371d308094ba70dc08118702a5748e9d79af`, through an ordinary merge.
The imported helper, regression tests, CI command and complete verifier command
retain the shared parent's bytes and preserve both workspace and CLI rustdoc
outputs. This integration keeps the qualified privacy producer pin and all three
exact historical Gitleaks fingerprints unchanged.

The source manifest is regenerated for the combined tree. Existing evidence
remains tied to its original revision; native documentation, the complete
verifier and required receiving checks remain pending for the new candidate.
