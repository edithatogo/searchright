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

## Shared scanner follow-up

The independent shared Privacy workflow still pins
`985503bc8eae58e7d6ef36a6e5427d0077e0193c`. Its full scan reported four
nonsecret identities and 31 complete decimal fields from an intrinsically
synthetic benchmark. Their exact source identities were independently reviewed
and a producer candidate was prepared in repository-standards. Consumer
adoption requires protected producer qualification and a separate receiving
scan. The local fingerprints do not alter that trusted shared scanner.

The outstanding dependency advisory and Cargo Vet governance gates remain in
force. This repair does not claim a complete personal-data audit or resolve
binary artifact inspection limitations.
