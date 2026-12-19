# Public research offload experiment
**Workbench used about 7 minutes 3 seconds more active assistant time** for 12 matched research decisions. It also surfaced valuable additional leads. The clock stopped after verification of the reviewed output on 18 December 2026, at 14:59:29 Brisbane time. This is one field run.

| Activity | Active estimate |
| --- | ---: |
| Direct research and compact answers | 6 min 55 s |
| Workbench setup, dispatch, recovery and status checks | 9 min 24 s |
| Workbench review, additional source checks, corrections and rendered checks | 4 min 35 s |
| Workbench total | 13 min 58 s |
| Net saved, direct minus assisted | **−7 min 03 s** |
| Local implementation across the field test | 30 min 45 s |
| Shared design and reference work | 45 s |
| Active time for both research routes and shared work | 52 min 24 s |
| Elapsed time for the paired field test | 1 h 12 min 49 s |

Times above are rounded independently. The [calculation](results.json) uses milliseconds. Net saved is 415.300 minus 563.574 minus 274.714 seconds. Reported precision is for reconciliation. Boundaries are approximate, especially restored early timestamps and rounded browser waits. The estimate measures assistant activity and does not measure human labour, server compute or a contractual service level.

## What ran in parallel
Four rounds of new questions were dispatched across Research Methods Laboratory, RareBurden Commons and Global Medicines Atlas. The first nine topics were listed in the [plan](plan.json). The extension covered ablation in heart failure, presymptomatic SMA and voxelotor. The fixed common unit was a source-linked decision, scope and quantitative anchors, serious alternative explanation and a test that could change the decision. Long responses and extra references received no conversion into saved time.

The service was observed running up to six threads across three projects. The first dispatch to the last observed completion spanned 67 min 32 s. Status sampling gives the following windows for overlap with implementation.

| Concurrent activity | Active implementation within observed running intervals | With the wider possible intervals |
| --- | ---: | ---: |
| Any project generating | 20 min 27 s | 30 min 08 s |
| At least two projects | 17 min 08 s | 28 min 42 s |
| All three projects | 10 min 33 s | 24 min 53 s |

The left column assumes continuity between running observations. The right allows dispatch through first observed stop, excluding the first round’s visible extension prompts. The first round had a long observation gap during internal-browser recovery. Unobserved pauses could shorten execution. These are polling estimates, not confidence intervals. No time is counted twice when jobs overlap. The implementation total includes about 36 seconds after generation to integrate further source links.

## Scope and uncertainty
- The [phase log](phases-ms.csv) partitions the run in UTC. Durations are milliseconds. Within each phase, net equals wall less the separately identified gap and remaining synchronous waits. Categories X and E have zero credit in the result. They cover a 5 min 16 s interruption and experiment-only work. The [record](record.json) also identifies three excluded gaps totalling 9 min 20 s, including context recovery. Timing analysis, release checks and packaging after the end marker are outside both routes.
- The direct reference files were [frozen](direct.sha256) before reading substantive Workbench results. The same assistant then checked central claims in the saved threads using 65 of 73 reference entries plus 11 additional checks. Knowledge from the first pass could make the second faster. The extra verification, exception handling and rendered checks could make it slower. Research effort across routes was matched by the decision task, with different lengths and levels of elaboration. No full-text equivalence, independent blinded adjudication or statistical generalisation is claimed.
- The 12 questions are new work. Three of 73 direct source entries matched earlier catalogue URLs, covering SUSTAIN, HOPE and the Oxbryta referral. The [catalogue](../demo.json) exposes those matches. URL novelty alone cannot establish new participants or independent evidence. M3 comprises seven reports from three trial families. Multiple reports, especially follow-ups, must not be counted as replications.
- The four retained, five qualified and three corrected cases are decisions about checked claims. A correction may concern a date or denominator while leaving the headline intact. See [the comparisons](../comparisons/index.html) and [additional checks](../comparisons/additional.csv). Unverified details remain in Workbench. Public sources only. No original project repositories were edited.
- At this review speed break-even required operations under 140.586 seconds, about 75% below observed cost. Even zero verification would have left a 148-second deficit. Crediting the entire uncertain direct-research gap as active work still gives a deficit of 352 seconds. Charging the final software integration entirely to Workbench gives a deficit of 459 seconds. None of these scenarios includes a bonus for implementation that also could have been scheduled separately.
- The comparable active workload including shared work is about 38 min 25 s for the direct route and 45 min 28 s for the Workbench route. Elapsed time includes both runs. A wall-clock saving against a separate implementation-only control cannot be inferred.

## Reproduce
From the extracted toolkit directory run the following commands.

```sh
shasum -a 256 -c timing/direct.sha256
node timing/calculate.mjs | cmp - timing/results.json
node timing/calculate.mjs phases | cmp - timing/phases-ms.csv
node --test test/timing.test.mjs
```

For future work reserve Workbench for hard-to-find source trails and competing explanations. Start a batch once, return at a natural implementation checkpoint, and ask for a short table of claim, source locator, uncertainty and disconfirming test. Treat the break-even figure as a benchmark to test.
