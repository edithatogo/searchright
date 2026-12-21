# Independent public evidence trial
Open [the offline review](review/index.html) and filter by project, assessment or trial. Expand any study pair for the source links, effect estimates and a proposed test of the alternative explanation. [The flat table](review/cases.csv) contains the same case fields. The project thread links require your account. Keep this local bundle private.

## Reproduce the edition
Node.js 26.15.0 was used. These commands run offline from this directory.

```sh
node --test
node trial/calculate.mjs | cmp - trial/results.json
node review.mjs verify review
shasum -a 256 -c SHA256SUMS
```

Use `node review.mjs build new-directory` for a fresh export. The directory must be new.

## Trial design and interpretation
The [plan](trial/plan.json) and [allocation](trial/assignment.json) were frozen before dispatch. For every project a random permutation assigned two first and two second topics to Workbench. Its counterpart in each pair became a separate direct task. IDs share a project letter and pair number and end in W or D. The first named trial anchors the US decision for each medicines question. Different topics limit comparability.

The public collection used author-independent title and year searches of Europe PMC plus FDA records. Selection relied on trial identity and primary report status before substantive Workbench readback. Direct answers were frozen separately. The same assistant evaluated both routes. This is independent source collection with a single unblinded reviewer. No claim of independent replication or scientific acceptance follows.

The [time log](trial/record.json) and [replay](trial/results.json) separate both research routes, experimental design, standalone code and excluded waits. Active seconds are wall intervals less measured blocking time, with the opening exclusion rounded. The reported decimal places support arithmetic replay. They exceed the precision of the estimate. The field clock stops after recording and checking the research decisions. The output interface, timing analysis and archive validation are subsequent delivery work. The shared collection ran once. Its full cost appears on both standalone routes and cancels from the difference. The two project-wide checks exclude reading the final answers, which is charged to verification. Running windows assume continued generation between observations. Actual server activity may differ.

Core decisions, trial anchors and indication dates were checked. Unverified secondary findings in the original threads earn no credit. Retained means the scoped decision survived. Qualified identifies a scope or interpretation limit. Corrected covers material reasoning errors and factual corrections, including a minor follow-up discrepancy in A2W. Direct controls were checked against sources without a second adjudicator. Eight primary identifiers had appeared in earlier materials. The sensitivity analysis removes their entire project. Earlier timings come from the preceding local edition.

## Reusable commands
All examples use fictional counts or labels. Use `node audit.mjs help` for the command list.

```sh
node audit.mjs risks examples/risks.json
node audit.mjs counts 2500 12.4
node audit.mjs rates examples/rates.json
node audit.mjs pair examples/pair.json
node audit.mjs scope examples/scope.json
```

Risk bounds require parallel crude binary outcomes and assigned denominators. Missing outcomes may all be events or none. The tipping calculation starts from no events among the missing participants in either arm. The counts command uses half-up rounding. Avoid applying it to survival estimates, adjusted effects or recurrent event rates. The rates example varies the baseline while holding a supplied rate ratio fixed. The pair and scope commands check supplied metadata only. A missing match cannot establish ineligibility.

## Source retention
[The corrected index](input/verified.json) records identifiers, retrieval times, titles, queries and hashes of normalised abstracts. The initial index preserved in input/sources.json used an overly broad tag pattern. The corrected procedure retains inequalities such as P<0.001 on the same 48 records. The dated FDA links and scope are in [decisions.json](input/decisions.json). The consultation date was 18 December 2026. The evidence horizon was 31 December 2025.

The archive omits full publication text and working caches. To refresh the public records for comparison, use a fresh directory with curl installed. The collector uses anonymous public searches. Current search results can change. Compare identifiers and hashes before using refreshed data.

```sh
mkdir fresh-cache
node collect.mjs fresh-cache
node collect.mjs fresh-cache input/refine.json
node lock.mjs fresh-cache new-index.json
```

Project-owned code uses the [Apache-2.0 licence](LICENSE). External records and publications retain their respective rights. The software is for research checks only.
