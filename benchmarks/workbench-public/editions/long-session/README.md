# Workbench parallel research trial
17 December 2026, Brisbane. Public sources only. The implementation in evidence/ is standalone. No changes to the three source repositories are implied. Links in measurement/jobs.csv point to the four account-specific Workbench threads. Keep this packet local.

## Outcome
The estimated active cost increased by 276.031 seconds. Direct research used 258.719 active seconds. Workbench required 534.750 active seconds, including 119.553 for setup and initial dispatch, 247.133 for coordination and 168.063 for reading, checking and resolving results. Rounding individual times can change the sum slightly. Even if initial setup were free, the measured difference would be a cost of about 156 seconds.

| Activity | Elapsed seconds | Timed waits | Estimated active seconds |
|---|---:|---:|---:|
| Shared design and briefs | 26.883 | 0 | 26.883 |
| Independent implementation | 760.216 | 21.364 | 738.852 |
| Workbench setup through review | 599.225 | 64.475 | 534.750 |
| Direct comparison | 332.172 | 73.453 | 258.719 |
| Session recovery | 111.258 | Excluded | 0 |

The clock ran from 03:43:38.685 to 04:14:08.439 UTC, 30 minutes 29.754 seconds. This includes both approaches, one build, a session recovery gap and all research checks. Subsequent timing calculations, packaging and handoff are outside the experiment. Workbench service time is concurrent. Elapsed time in a Workbench row above measures the foreground intervals spent operating and checking it. First dispatch to the last completion fell between 21 minutes 30 seconds and 25 minutes 1 second, bounded by status checks. No sum of thread durations enters the calculation.

Both routes share the same design and build. Estimated active totals are 17 minutes 4 seconds direct and 21 minutes 40 seconds assisted. For a sequential direct run, the measured phases sum to 18 minutes 39 seconds of elapsed time. For this assisted schedule they sum to at least 23 minutes 6 seconds before any remaining background wait. These are reconstructed scenarios. Only the combined experiment was timed end to end.

## How to audit the timing
Run `node measurement/calculate.mjs` in this folder. Inspect measurement/activity.json for the original plan, phase changes, timed synchronous operations, browser durations and generation observations. See measurement/phases.csv for the resulting 38 intervals and measurement/jobs.csv for the assignments. All times use UTC.

Active time is a proxy for assistant time occupied. It is calculated from exclusive phase durations after subtracting recorded synchronous tool waits. It includes reasoning, writing, navigation overhead, updates and any unmeasured latency. The tool timers measure wall time around each call or batch. Browser wall times are charged once against the corresponding Workbench phase. The recovery interval has no active allocation. The replay splits the build at status boundaries and subtracts command waits at their actual positions. The estimate assumes continuous activity between observed generating states. All 738.852 active build seconds overlapped at least one such interval. Simultaneous activity across all three distinct projects overlaps between 119.584 and 611.879 seconds of the build, depending on completion between checks. Concurrent threads inside RareBurden count as one project. Status indicators cannot measure server utilisation or exact completion.

This is one fixed-order comparison. The direct route used batched PubMed, openFDA and public web retrieval. Workbench used public web research. I checked generation status only before freezing research/direct.json. Direct extraction preceded answer review, so checking Workbench was easier than starting verification from scratch. Additional checks triggered by disagreements were charged to the assisted route even when they corrected the direct answer. Reviewing the same evidence can benefit both routes. No estimate of human labour saved or statistical confidence follows from this single run.

## Research files
Open research/checked.csv for all sixty targets and research/review-notes.csv for the fourteen annotated rows. The twenty methods and twenty rare disease cases use PMID and population size. The twenty medicines use the original US and EU dates. Empty cells mean unavailable or outside the selected evidence scope. Quantitative comparisons in the results column are intervention versus comparator. Intervals are 95% unless specified. Values are research extracts with original source links, unsuitable for clinical decisions.

The frozen reference matched 113 of 115 comparable fields. It lacked five of the 120 fields. Two discrepancies traced to denominator scope. Workbench separated 1122 randomised from 1108 treated in TRAFFIC and TRANSPORT. It declined to assign a randomised total to the 17160 evaluated in DECLARE. The reviewed version changes these two reference classifications and adds a separately sourced XTEND-1 enrolment total. See research/reviewed.json. Preserve the original result when reporting performance. Post-review agreement is influenced by the comparison itself. It cannot validate complete answers, source exclusivity, effect estimates or citation quality. Some replies included links beyond the specified sources. The corrections use the linked primary and supporting sources. Unverified EU restrictions, additional subgroups and unrelated references in chat replies are outside the scored fields.

## Implementation files
See evidence/README.md for commands and limitations. Run `node evidence/bin/replay.mjs` to rebuild and compare the included snapshot. For tests use `cd evidence && node --test`. There is no dependency installation. The catalogue uses 93 earlier records, separate from the sixty new research cases. Known parent studies, duplicate populations and shared exact sources inform the benchmark split. The five reading lists are topical navigation aids only. The implementation and its offline tests cover source integrity, database export, comparison, missing data, dates, denominator sensitivity and benchmark scoring.

## What would improve throughput
The largest avoidable cost was coordinating successive rounds. The measured setup and coordination together already exceeded the direct research budget. For the next use, combine related targets into one request per project and ask for a fixed table with explicit population labels, source locators and exceptions. Use direct structured retrieval for identifiers and dates. Reserve Workbench for resolving conflicts and finding missing denominators. With the same verification cost, the entire setup and coordination budget would need to drop below about 91 active seconds to break even. This threshold is a calculation, not a measured result for the proposed workflow.
