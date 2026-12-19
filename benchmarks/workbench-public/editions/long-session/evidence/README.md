# Public evidence review
This is a standalone offline command-line tool. It uses the nine frozen public tables from the previous two exercises. It needs Node.js, tested with 26.15.0 and the bundled SQLite 3.55.0. There are no dependencies to download, credentials or network calls. Run these commands from the evidence directory.

```sh
node bin/evidence.mjs summary
node bin/evidence.mjs verify ../catalog
node bin/evidence.mjs search --project rare Minnesota
node bin/evidence.mjs show cohorts:7
node bin/evidence.mjs issues atlas
node --test
```

The example in ../catalog contains 93 source records. Start with catalog.csv and use an ID to look up the corresponding object in records.json. The object includes the decoded input, typed values, source URLs, packet, original filename, SHA-256 digest and data row number starting at one. Use the SQLite database for read-only queries. The public evidence is for method development. Source coverage and manual classifications need review before scientific use.

## Methods
```sh
node bin/evidence.mjs compare DAPA-HF DELIVER 'Jhund pooled'
node bin/evidence.mjs compare TOPCAT PARAGON-HF
node bin/evidence.mjs families
node bin/evidence.mjs definitions
```

The first example has three reports but two mapped parent trials. A parent contributes once to the participant sum. A missing size or mixed denominator basis prevents summation. Review the endpoint, observation periods, eligibility, event units and participant overlap. Distinct report identifiers cannot prove independence. Text-only outcomes are intentionally flagged before automated synthesis. Definition comparisons retain both results without inferring a test for differences.

## Screening and linkage
```sh
node bin/evidence.mjs changes
node bin/evidence.mjs screen sma:1 sma:3
node bin/evidence.mjs screen cohorts:1 cohorts:2
node bin/evidence.mjs partners 72
```

Check scale, unit, outcome and scope before comparing rates. Missing values remain null. Rates use integer half-up rounding to two decimals. Wilson intervals describe sampling variation under a binomial model. They omit ascertainment and programme biases. The overlap table captures selected common cohorts or risk of shared participants.

The partner calculation takes a hypothetical percentage as input. It determines how many additional linked records would be required to reach it in a specific published sequential workflow. The upper bound assumes every eligible unmatched record could correspond to a distinct remaining partner. A feasible scenario is not an observed completion rate. Aggregate service totals alone do not provide linkage.

## Medicines
```sh
node bin/evidence.mjs medicine Kaftrio
node bin/evidence.mjs medicine Zolgensma
node bin/evidence.mjs medicine Myozyme
```

Dates are historical decisions. A negative day difference means EU authorisation came first. Check the raw record for source conflicts, conditional status, later changes and indication differences. No coverage or current market status is inferred.

## Export and compare
```sh
node bin/evidence.mjs export ../new-edition
node bin/evidence.mjs verify ../new-edition
node bin/diff.mjs ../catalog ../new-edition
```

Use a new directory. The exporter refuses an existing one. An interrupted run can leave a partial directory. Trust only verified exports from a known location. Verification checks the exact inventory, hashes, SQLite integrity, foreign keys and regenerated views. It does not authenticate who supplied the database. Compare uses primary URLs plus evidence scope for screening or endpoint name for alternative definitions. Changed source identifiers appear as removal and addition. Review any such pair manually. The comparison covers values and source identity, excluding changes confined to relationships or review notes outside those values.

## Reusable benchmark
```sh
node bin/benchmark.mjs questions 0
node bin/benchmark.mjs reference 0
node bin/benchmark.mjs score all ../measurement/reference.json
node bin/challenge.mjs
```

Replace 0 with a fold number from 0 to 4, or all. Supply only the questions to the responder. Use a separate process with no access to the references for blinded testing. Each response is a JSON array of objects with id and answers. For example, an entry for a trial can use this shape.

```json
{"id":"trials:1","answers":{"pmid":"30990260","participants":4401,"basis":"randomised","scope":"primary"}}
```

Supply PMIDs as text. Use numeric counts and ratios, YYYY-MM-DD dates and explicit null when the specified source scope lacks a value. For screening the scale is 100 for carrier screening and 100000 otherwise. Interpret positive screening separately from identified cases. Reimbursement is unknown unless established by the reference. Normalise the denominator basis to randomised or treated and the trial scope to primary or pooled. Some report names give hints about study design. The exercise tests reproduction of recorded fields, including scope decisions. It is unsuitable as a blind general knowledge test.

The fixed partition keeps known relationships and exact shared citations in the same fold. Unknown overlaps remain possible. Score reports both exact records and groups in which every record passes. Self-scoring is a wiring check only. The challenge injects synthetic errors into copies and checks their detection. Neither establishes real-world accuracy.

## New study batches
```sh
node bin/agree.mjs ../research/direct.json ../research/observed.json
```

For a fresh run, supply two JSON arrays with case IDs such as M1.1, R1.1 or A1.1. The reference needs a label and both fields. Trial fields are pmid and n. Medicine fields are us and eu. The second file can omit unanswered fields. The scorer ignores explanatory text. Confirm endpoint, analysis set, comparator, disease scope and supporting citations separately. Missing reference values are excluded from comparable fields. A complete match requires both reference fields and both equal answers.

## Reproduction and rights
The frozen inputs directory is sufficient. The optional freeze.mjs command expects the previous two source directories and an empty destination. It checks their recorded hashes. Do not replace the fixture with a different edition without reviewing the mapping rules under lib. The source code uses Apache-2.0. The included research extracts retain their original attribution and third-party rights. No publication or clinical use is implied.

## Cross-project reading lists
```sh
node bin/dossier.mjs
node bin/dossier.mjs sma
node bin/dossier.mjs pompe
```

Each reading list preserves the original rows and their links. SMA and Pompe include screening, trial and regulatory data. The other lists cover clinical trials and historical decisions. The links help locate related material. They do not establish trial independence or the basis for a specific regulatory decision.

## One-command reconstruction
Run `node bin/replay.mjs` in the full delivery. The script rebuilds into temporary storage and compares the records, reference, synthetic controls and five reading lists with the included editions. The manifest comparison also checks byte identity and may vary between SQLite builds.
