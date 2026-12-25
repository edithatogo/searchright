# Exploratory Workbench benchmark
Open [the local review](review/index.html) or [the interactive laboratory](review/lab.html). Both work offline. Source links open public documents. Links to the original project threads require the owner's Workbench access. Keep the package local because it includes account-specific thread links.

This edition is an evaluation dataset, executable examples and a viewer. It is separate from the earlier timing trials. The questions concern public clinical research through 31 December 2025. Interpretations are exploratory and provide no clinical guidance, legal advice, scientific sign-off or publication approval.

## Reproduce this edition
Run from the extracted directory using Node.js. The tested runtime was Node 26.15.0. No packages, API keys, accounts or network calls are required.

```sh
shasum -a 256 -c SHA256SUMS
node build.mjs
node --test
shasum -a 256 -c SHA256SUMS
```

The builder checks the three input fingerprints in trial, regenerates review and trial/results.json, and stops on missing or inconsistent mappings. It expects the included fixed edition. Use a separate copy when exploring new data. The fingerprints protect the local records. They do not archive or authenticate external publications.

## Inputs and scoring
The plan fixes six slots per project. H covers falsifiable hypotheses, C covers contradictions and E covers overlooked evidence. The first letter identifies Methods, RareBurden or Atlas. IDs identify a slot within one route. A slot with the same name on the other route need not match. Match lists refer to the direct set, ordered independently of the Workbench answers. The review includes paraphrases and corrected dispositions. Follow the original threads for unedited answers.

The direct files were frozen before viewing answer text. During subsequent verification, search progress exposed some candidate studies before the complete replies arrived. The reviewer checked decision-relevant claims and did not certify all incidental statements in a chat. One assistant conducted both routes and judged relative novelty. Search depth and output detail differed. No independent reviewer, exhaustive systematic search, independent replication or externally novel discovery is claimed.

The summary groups the same 18 Workbench slots by task and by project. Count a change to the analysis, interpretation or evidence search once. A related lead may add a distinct test, such as positional pain after a sham. Overlap earns no credit. Held means insufficient support for the central addition. A correction marks material overstatement, misattribution or a qualification needed for reuse. The strict filter excludes corrected additions. It does not establish that every other statement in a thread was correct.

The 51 source entries include multiple versions of the same trial and regulatory descriptions. Use the family field, not the row count, to assess dependence. Some working links are public full-text mirrors or public abstracts. See trial/searches.json for selected search strings. The historical chronology is limited to the specified public evidence window.

## Time accounting
UTC timestamps on 18 December 2026 are in trial/log.json. Each row records start time, category, activity and excluded seconds. The next start closes the row. Times classify the assistant's work and include reasoning and interaction overhead. They are proxies for active effort, with blocking tool waits and an estimated 104.971-second context recovery removed. The first access interval is also approximate. Extra digits support arithmetic replay only. The independent search used the same brief, not an identical set of outputs.

D covers direct research. W covers Workbench access, prompting, submission and standalone status checks, including declining optional extensions. V covers retrieval, checking public sources, corrections and adjudication. S covers shared design, I parallel implementation, and E measurement and packaging. The final E marker ends the field run after adjudication. Later rendering, archive generation and delivery tests are outside field time. The equal-capacity comparison uses D − W − V. When the direct search is required as well, the additional workload is W + V. Avoid treating the two routes as interchangeable or dividing elapsed server time by the number of proposals. The brackets assume continuous busy indicators between samples. They cannot distinguish computation from queuing or backend stalls.

## Local analysis tools
Supply a JSON file following the corresponding example. Run one command at a time to inspect the full output.

```sh
node explore.mjs score examples/score.json
node explore.mjs joint examples/joint.json
node explore.mjs selection examples/selection.json
node explore.mjs reuse examples/reuse-R.json
node explore.mjs history examples/history.json
node explore.mjs align examples/align.json
node explore.mjs contrast examples/contrast.json
```

- Score uses integer ratings strictly below a cut. Optional rounded means are decimal strings with half-up rounding. The compare and equal commands do not require full assigned counts. Histograms demonstrate feasibility and contain no observed individual data.
- Joint bounds binary response cells among people with both assessments. The example is synthetic. Extremes of different cells need not coincide.
- Selection uses a fictional fixed-horizon risk ratio and two risk strata. Hazard ratios cannot be entered as risk ratios.
- Reuse finds the largest disjoint selection of up to 24 rows by declared cohort identifiers. It cannot establish exchangeability or rule out undetected overlap.
- History models one exit episode per product and market. Change asOf to reconstruct an event date and knownBy to restrict records by date. A warning, recommendation or request leaves a legal exit unconfirmed.
- Align flags differing study definitions and common cohorts. It never votes on significance or tests whether two effects differ.
- Contrast varies the correlation of two estimated effects on a common additive scale. The symmetric normal approximation ignores multiplicity and cannot replace the covariance from the fitted model.

Project-owned software uses Apache-2.0. The CSV helper and base stylesheet carry forward the local Workbench-independent edition. The licence does not extend to third-party publications, data, or service outputs.
