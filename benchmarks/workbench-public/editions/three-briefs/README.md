# Three autonomous Workbench briefs
17 December 2026, Brisbane. Public research only. This packet includes account-specific Workbench thread links. Keep the packet local. Nothing was published or merged into a source repository.

## Decision
Three larger briefs reduced the estimated active time penalty by 3 minutes 2 seconds compared with the previous fifteen assignments. Direct retrieval still took 1 minute 34 seconds less active effort. Use the toolkit for routine identifiers, event chronology and tabulation. The most useful Workbench contributions were reconciling population discrepancies and tracing previously used controls. Limit future offloading to those questions when the result would affect interpretation.

| Measured component | Active seconds |
|---|---:|
| Workbench access, setup and launch | 72.906 |
| Status checks before answer review | 33.822 |
| Reading, transcription, evidence checks, corrections and final thread readback | 236.764 |
| Workbench total | 343.492 |
| Direct research and extraction | 249.161 |
| Net saved by offloading | −94.331 |
| Shared planning | 58.004 |
| Implementation | 487.506 |

The previous experiment spent 366.686 active seconds on setup and coordination and 534.750 overall on the assisted route. The new setup and coordination took 106.728 seconds, a reduction of about 71%. Verification increased from about 168 seconds to 237 seconds. The two tests had different public cases, so the difference cannot be attributed solely to batching. For this trial, the remaining budget for setup and coordination at break-even was only 12.397 seconds at the observed verification effort. Even removing the initial setup would leave 21.425 seconds of extra active effort.

## Elapsed time and overlap
The experiment ran from 07:07:01.976 to 07:28:52.980 UTC. Total elapsed time was 21 minutes 51 seconds for both routes, implementation and an experiment-only accounting interval. The three submissions began within 86 milliseconds of each other. From first dispatch to final completion was between 18 minutes 22 seconds and 19 minutes 3 seconds. The last generating status and the first completed status bracket each finish. No sum of concurrent service durations enters the saving.

Of 8 minutes 8 seconds of active implementation, 7 minutes 58 seconds fell within phases wholly covered by observed Workbench generation. About 4 minutes 33 seconds to 6 minutes 11 seconds overlapped all three projects. Bounds use whole implementation phases and assume continuous generation between observed states. The remaining build phase included final validation after the last confirmed generating checkpoint. It is excluded from the conservative overlap. Six minutes 11 seconds of implementation preceded the direct comparator. Later implementation included integrating this run's evidence. Treating the cross-project link integration and final validation as assisted-only work instead of common product work would increase the penalty.

Estimated active totals including common design and implementation are 13 minutes 15 seconds direct and 14 minutes 49 seconds assisted. A sequential replay of just the direct, shared and implementation phases sums to 15 minutes 2 seconds of wall time. The service window and the combined experiment are observations with status-check uncertainty. There was no separate end-to-end assisted-only wall clock run.

## Workbench threads
All times are UTC on 17 December 2026. An observed completion is the first check showing a finished answer.

| Project and saved answer | Sent | Last seen generating | Observed completion |
|---|---|---|---|
| [Research Methods Laboratory](https://workbench.invalid/science/workbench/projects/00000000-0000-4000-8000-000000000003/threads/00000000-0000-4000-8000-000000000056) | 07:09:15.244 | 07:27:37.214 | 07:28:17.914 |
| [RareBurden Commons](https://workbench.invalid/science/workbench/projects/00000000-0000-4000-8000-000000000005/threads/00000000-0000-4000-8000-000000000057) | 07:09:15.189 | 07:22:32.656 | 07:23:58.494 |
| [Global Medicines Atlas](https://workbench.invalid/science/workbench/projects/00000000-0000-4000-8000-000000000001/threads/00000000-0000-4000-8000-000000000058) | 07:09:15.158 | 07:14:16.821 | 07:16:07.688 |

## What was checked
Each project received one request, without prompts for additional research rounds. All three retained threads are listed in timing/log.json. The main study comparator was frozen in research/direct.json before inspecting answers. Its SHA-256 was 20411d933340c80fa794ddf119ef9016e3fcd3249a20038cea8a174bb6bb39e3. The public reference used batched PubMed, openFDA and web retrieval, with additional inspection of original papers and regulatory decisions. No journal subscription, private library upload or paid option was used.

Open [the sixty checked cases](research/checked.csv) or the [sixteen review notes](research/exceptions.csv). Workbench answered 20 methods reports, 20 rare-disease targets and 20 medicines. It split one two-trial report into two study records. The comparator uses APPLY-PNH as the main count for that paper and records APPOINT-PNH separately. For Adcirca the paired field is the EU date for pulmonary hypertension. The earlier authorisation under a different name for a different indication is retained in the locator.

| Initial field comparison | Numerator | Comparable |
|---|---:|---:|
| PubMed identifiers | 40 | 40 |
| Participant counts | 38 | 40 |
| US and EU decision dates | 37 | 37 |
| Total | 115 | 117 |

Three historical decision fields lacked supported original approvals in the selected scope. Null agreement on those fields received no credit. For ATTRACT the [full paper](https://jmg.bmj.com/content/54/4/288) reports 60 randomised in the Results section. The [abstract](https://pubmed.ncbi.nlm.nih.gov/27834756/) reports 57. For TWiTCH the Workbench first count is 159 enrolled, with 121 randomised in its second field. The direct count is 121. This is a field mapping discrepancy. The raw counts remain unchanged in observed.json. After correcting the ATTRACT reference, 116 of 117 fields agreed. The revised score uses the observed answers during adjudication and cannot serve as an independent benchmark.

Six trial targets lacked a numerical primary comparison in their main Workbench result field. They are HYVET, ELDERCARE-AF, SOLOIST-WHF, HELIOS-A, ATTRACT and HOPE. The direct extracts supply quantitative comparisons. A positive numerical flag indicates a number was supplied, which can be partial or from a different analysis set. It does not certify completeness, effects, citations or source restrictions. The observed file is a manual transcription of selected fields. Read the native threads for the full answers.

## Implementation and provenance
[The toolkit](toolkit/README.md) and [combined SQLite database](combined.sqlite) bring together 213 records. Of the 60 new targets, 59 are candidates without a mapped older source group. [HELIOS-A](https://pubmed.ncbi.nlm.nih.gov/35875890/) reused 77 placebo participants from [APOLLO](https://pubmed.ncbi.nlm.nih.gov/29972753/). The evidence graph groups those studies together. The 42-person internal patisiran reference arm remains outside that primary comparison. Some other source overlap can be unrecorded. A new publication or distinct group is insufficient to establish participant independence. The remaining records comprise earlier public extractions preserved with their SHA-256 fingerprints and underlying rights. Historical results are for research methods work only.

## Measurement limitations
Active time is an assistant effort proxy. Exclusive wall intervals include reasoning, writing, interface handling, progress updates and any unmeasured latency. The replay subtracts timed synchronous tool waits, including measured browser call durations, once per phase. It excludes the experiment-only timing interval, later packaging and handoff. Shared design and implementation cancel in the active comparison. Foreground overlap is productive time, never credited again as a saving. The direct pass was performed before review, making verification easier. Additional checks prompted by Workbench are charged to the assisted route, including any improvements they made to the direct baseline. The design is an operational comparison with different retrieval tools and a fixed order. No inference about human labour or expected savings on other work follows.

## Replay
Run from this directory with Node 26.15.0. The working files in research, timing and tables have separate purposes. The checked CSV is the reader's view. The raw direct, observed and reviewed JSON files preserve the original comparisons. The additional rare-and-atlas file is an intermediate review checkpoint.

```sh
shasum -a 256 -c SHA256SUMS
node timing/replay.mjs
node research/compare.mjs --verify
node toolkit/bin/review.mjs verify combined.sqlite
node toolkit/bin/review.mjs show current/R2.2
node toolkit/bin/review.mjs lineage research/arms.json
cd toolkit
node --test
```
