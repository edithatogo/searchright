# Public evidence benchmark v1
Run date 17 December 2026 in Brisbane. Use the two Methods exercises to test study linkage, unsupported numbers and the ability to distinguish contrary evidence from missing evidence. The other two cases test haemophilia estimates and Australian Medicare item rules. All four use public material. The audit deliberately contains false or unanswerable candidate claims. Keep them out of research findings.

## Run the benchmark
1. Use three fresh chats. Give each one entry from `requests.json`, ordered Methods, RareBurden, Medicines. This reproduces the original brief, including a weakness in its wording about rate units. For routine use prefer `replay-requests.json`, which asks for native units and fenced output. Treat it as a revised prompt and report its results separately.
2. Give a fourth fresh chat only `audit-question.txt`. Withhold both keys, sample answers and earlier discussions. A repeat in a project with prior answers is a regression check. For a new discovery test choose unseen study families, freeze their answers independently, then repeat.
3. Keep the returned objects in an array in the same order, with the audit object in a separate file. Keep an original copy and record any formatting cleanup, citations and assistance. Example inputs are `first-pass.json`, `reviewed.json` and `audit-observed.json`. These are transcriptions of displayed values. They omit interface labels and citation badges. The badge problem and follow-up are recorded in `review.csv` and `correction.txt`.
4. Run the scorer locally. It needs Node.js and no packages. Tested with Node 26.15.0.

```sh
node score.mjs --test
node score.mjs
node score.mjs first-pass.json audit-observed.json
node timing.mjs
```

Replace the two filenames in the third command with new responses. The scorer exits with an error on a mismatch or missing structural requirement. The timing script accepts an optional new clock JSON file following `clock-utc.json`. Omit the correction object when no repair was needed. Use UTC timestamps in the recorded format.

## Review the outputs
Methods has 26 scored values, including both missing ACCORD arm counts. The ordered primary rows each contain N, two rates, hazard ratio, two confidence bounds, heart failure inclusion and two event counts. RareBurden has 15 checks. Medicines has eight, scoring each unordered gene set once. The audit has 12 labels. A missing field or zero cannot replace a null. Source identifiers and explanation presence get additional structural checks.

Review the actual cited passages, native units, eligibility and reasons manually. A matching value can carry a spurious reference. For Methods, ACCORD reports annual percentages and BPROAD reports events per 100 person-years. Preserve those units. For Medicare, retain the full explanatory note for FMR1 transmission risk and item eligibility. Data on service counts alone cannot establish completion among eligible partners. The published sources and locations are in `sources.csv`.

## Interpret the clocks
This is one paired run for three source-directed tasks. Source identification, prompt design, sign-in, thread setup and packaging are excluded on both sides. IDs and brief were preset. The direct route used the PubMed connector and official MBS pages, then saved each answer serially. Workbench ran the same questions concurrently in three tabs. Its answers were withheld from direct extraction, and direct answers were frozen before submission. The first pass used the earlier project instructions. After testing, the project instructions gained rules on source scope and reporting. The new instructions and revised prompts have not been retimed.

Times are observed wall-clock seconds. Direct starts at the retrieval request and ends at the saved answer. Workbench starts immediately before Send and ends when the completed response was seen. The last active and first complete observations give bounds. Parallel makespan uses the earliest start and latest end. Do not sum parallel durations. The two verification intervals differ in scope. Direct included source and value checks while extracting plus a separate consistency check. Workbench included cleaning displayed badges and comparing against the existing reference. A standalone Workbench review would still require source verification.

The first check took 41.005 seconds elapsed directly and 81.504 seconds via Workbench. Extraction alone took 28.123 and 64.387 seconds. Even the last active Methods observation was 47.831 seconds after Send. The Methods repair took 49.773 seconds from Send to observed completion. The 225.591 seconds to a checked correction include the review, preparation, browser delays and gaps between observations. This is session latency, not uninterrupted labour. The separate audit was observed complete after 287.226 seconds and had no paired comparator. No clinician or researcher minutes, cost savings or population-level accuracy were measured.

## Files and rights
`FROZEN.sha256` identifies the two inputs and keys as fixed before their respective runs. `SHA256SUMS` covers all other packet files. The public source texts remain with their respective publishers. The included scorer and timing code are licensed under Apache 2.0. No account access, project links, participant records or credentials are needed to run the local checks.
