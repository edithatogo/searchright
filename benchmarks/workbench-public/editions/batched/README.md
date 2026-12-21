# Three public research batches
Open [the offline case review](comparisons/index.html) to filter all twelve questions by project, outcome or term. Each case links to the original Workbench thread, the direct evidence and a proposed test of the strongest alternative. The browser makes no automatic network requests. Workbench access is required to open the threads. Keep the bundle local because the links identify the user's projects.

## Replay
Run these commands inside this directory with Node.js 26.15.0. No packages, account login or network access are needed.

```sh
node --test
node evidence.mjs verify analysis | cmp - analysis.receipt.json
node evidence.mjs verify-review comparisons | cmp - comparisons.receipt.json
node timing/calculate.mjs | cmp - timing/results.json
shasum -a 256 -c timing/direct.sha256
shasum -a 256 -c SHA256SUMS
```

Use `node evidence.mjs export NEW_DIRECTORY` and `node evidence.mjs review ANOTHER_NEW_DIRECTORY` to rebuild both outputs. Each destination must be new. Run `node evidence.mjs help` for all commands. The script in the standalone page is hashed. Use the same runtime to reproduce it byte for byte.

## Time accounting
The trial ran on 18 December 2026. The [plan](timing/plan.json) defines twelve new questions across the same projects. The evidence cutoff was 31 December 2025. Each project received one four-question batch. The [raw log](timing/record.json) contains UTC boundaries and exclusions. The [calculation](timing/results.json) includes sensitivity checks and the earlier twelve-thread reference.

| Active assistant time | Seconds |
| --- | ---: |
| Direct work D | 289.821 |
| Workbench access and preparation | 21.435 |
| Composing and dispatching the batches | 68.174 |
| Checking progress and handling permissions | 92.587 |
| Checking and correcting the answers, including link checks V | 100.703 |
| Total Workbench W + V | 282.899 |
| D − W − V | +6.922 |

Treat this as break-even. Ten extra seconds of review would erase the difference. Assigning all 37.537 seconds of shared planning to Workbench gives a loss of 30.615 seconds. Assigning the two comparison interface development intervals to Workbench instead gives a loss of 88.828 seconds. These scenarios are separate. The last experiment used different questions, so its comparison cannot isolate a causal effect.

The 1,354.930 elapsed seconds include both research routes, shared planning, separate implementation, tool waits and an estimated 106.962-second interruption. Time is estimated from assistant activity intervals less synchronous waits and recorded gaps. Timing analysis and archive checks follow the last field marker. The digits support replay and do not establish stopwatch accuracy. Review used the same assistant and the frozen direct evidence. Additional independent sourcing would raise costs. The trial measures selected claim checks, with no credit for extra unverified claims.

Implementation took 516.678 active seconds. Its estimated overlap with at least one investigation was 470.453–516.678 seconds. The narrower observation windows connect running signals, the wider ones extend to the next observed prompt or stop. Neither resolves undocumented server pauses. Concurrent intervals count once. Separate controls and implementation do not count as savings. The final responses arrived after brief extension prompts were skipped and a public PubMed request was allowed for one conversation.

## Reusable checks
```sh
node evidence.mjs case R7
node evidence.mjs family MINT
node evidence.mjs split examples/split.json
node evidence.mjs membership examples/membership.json
node evidence.mjs three examples/cln2.json
node evidence.mjs three examples/envision.json
node evidence.mjs paired examples/paired.json
node evidence.mjs margin examples/margin.json
node evidence.mjs asof 2025-12-31
node evidence.mjs days A6-US-3 request withdrawal
```

- The split example detects cross-partition linkage through a pooled publication. Inspect [families](analysis/families.csv) before using linked reports as benchmarks. Unobserved overlap can remain.
- Membership calculations assume one known parent. The two CLN2 groups of 17 have different definitions. The three-set examples enumerate compatible aggregate tables using supplied counts only. Additional eligibility rules may narrow the bounds. The paired binary example is fictional.
- [Interval comparisons](analysis/pair-checks.csv) flag changed endpoints, horizons and populations. The REALITY margin is illustrative when applied elsewhere.
- [Regulatory events](analysis/actions.csv) separate indications, combinations and jurisdictions. The as-of command returns the events entered through the requested date. Unknown starts and decisions with different date fields remain visible.

## Provenance and limits
The research directory contains the twelve frozen direct records, and observations.json contains the subsequent comparisons. The [claim index](analysis/evidence.csv) links findings to public records and locators. The [previous identifier list](data/seen.json) enables a bounded duplication check. It covers known links and cannot certify that all remaining material is new. A source marked Compared was used in assessing the case. The label does not certify every detail or every additional citation in the generated answer.

Core retained means the selected decision survived checking. Qualification required means scope, dates, outcomes or the strength of inference needed clarification. Correction required indicates an unsupported or materially inaccurate statement. These are reviewer judgements. This is a research benchmark with historical cutoff dates. No clinical advice, current licensing determination, scientific sign-off or permission to publish is implied.

The [Apache-2.0 licence](LICENSE) applies to the project code. External publications, services and linked records retain their respective rights.
