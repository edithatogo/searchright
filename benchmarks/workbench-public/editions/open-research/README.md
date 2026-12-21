# Public research toolkit
Open [the comparison browser](comparisons/index.html) for the research decisions, Workbench observations and limits. Open [the exercise](exercise.html) separately to try the first 18 claims without revealing the answer key. Both pages work offline. Following links takes you to the original providers. The Workbench links require access to the existing projects.

This edition is a local methods exercise dated 18 December 2026. The historical questions stop on 31 December 2025. This package does not establish current regulatory status or guide treatment. Project-owned code uses the [Apache 2.0 licence](LICENSE). External source materials and pre-existing data retain their own terms. This package confers no rights to redistribute them.

## Run locally
Use Node.js 26.15.0, the runtime used here. No package download, account, server or Python environment is needed. Run inside the extracted folder.

```sh
node --version
node bin/evidence.mjs help
node bin/evidence.mjs demo
node bin/evidence.mjs validate
node --test
```

Validation compares the packaged study materials, release manifests, local HTML, comparison files and database to regenerated content. A wrong reference edition can pass a file-integrity check alone. Validation requires the saved source data and uses the same implementation. It cannot certify a scientific finding. Use a fresh output path for any new edition. Existing output destinations are preserved.

## Inspect the investigations
The files in [research](research/) named by a letter and number are direct answers saved before reading the generated answers. [Observations](research/observations.json) are manual checks of selected claims in the Workbench threads. The [decision table](comparisons/questions.csv) joins by question ID. The [reference table](comparisons/sources.csv) links each finding to a public locator. The checked flag concerns its use during comparison. [Further checks](comparisons/additional.csv) include full text and other records consulted to examine those answers. Some point back to papers already indexed. These are additional checks and cannot be counted as independent studies. Source identity, study independence and a correct causal interpretation are separate questions.

```sh
node bin/evidence.mjs cases
node bin/evidence.mjs show M1
node bin/evidence.mjs review research/observations.json
node bin/evidence.mjs review research/observations.json fresh-comparisons
node bin/evidence.mjs check fresh-comparisons
```

A retained decision means the central claim stood up within its stated scope. A qualification narrows interpretation, a correction changes a material assertion, and an unresolved issue stays open. These are manual review dispositions. The direct answers and the Workbench text can each have errors. The thread pages can change. This package retains the review and links, with no full thread transcripts or research library exports.

## Try the benchmark
The three first-round cases are the teaching set. The remaining investigations give further research questions and evidence. They have no answer labels in this edition. To avoid leaking answers, supply only the exercise page or the [student folder](student/) to the person or system under test. Keep the source tree, research, database, comparisons, reviewer files and test suite separate.

1. Open the exercise, classify each claim and select its supporting facts. Give a short reason. Select abstain if you choose to give no judgement. Undetermined means you judge the supplied evidence insufficient. These responses have different scoring consequences.
2. Save the response as JSON. Keep it in a separate location. To resume, load the saved file into the same exercise. The fingerprint identifies a specific packet. A browser refresh alone can lose unsaved responses.
3. Score a downloaded file, or compare two saved files against the same key. Replace the example names with actual paths.

```sh
node bin/evidence.mjs score bundled answers.json
node bin/evidence.mjs paired bundled left.json right.json
node bin/evidence.mjs score reviewer/input.json student/answers.json
```

The last command is a control with every answer set to abstain. For custom tests use [the reviewer input](reviewer/input.json) as a schema example. Provide cases with source-linked findings, reference claims, evidence alternatives, a seed and any dependency edges. Each alternative requires all the named facts. The packet and response template can be regenerated from the same input.

```sh
node bin/evidence.mjs questions reviewer/input.json
node bin/evidence.mjs template reviewer/input.json
node bin/evidence.mjs validateTraining
```

Classification accuracy uses all claims in the denominator. Conditional accuracy uses answered claims. A grounded answer requires the right label, one complete required fact set and no invalid citation. Reasons need substantive review. Paired output reports right minus left on claims and equally weighted connected groups, including the range after dropping each group in turn. This range is a sensitivity check. There are only three teaching cases. The exercise does not rate Workbench performance, establish cross-domain generalisation or estimate clinical effectiveness.

## Reproduce the quantitative checks
Use the same scripts to vary a scenario, retaining the input and named assumptions. Examples named events and transport are fictional. Other inputs point to research source IDs or to the earlier local catalogue.

```sh
node bin/evidence.mjs profiles
node bin/evidence.mjs compare 'M1.1#1' 'M1.2#1'
node bin/evidence.mjs matrix examples/mitral.json
node bin/evidence.mjs events examples/events.json
node bin/evidence.mjs bounds examples/sma-treated.json
node bin/evidence.mjs bounds examples/sma-separate.json
node bin/evidence.mjs sensitivity examples/sma-control.json
node bin/evidence.mjs timeline examples/ohpc.json 2023-04-06 2025-12-31
node bin/evidence.mjs dates
```

- **Methods.** Choose distinct profile IDs. A missing field can block alignment even for superficially similar comparisons. The matrix compares endpoint, population and treatment-strategy dimensions. The simulation distinguishes first admission, repeated admissions, death and observation time. See the [competing-risk method](https://pmc.ncbi.nlm.nih.gov/articles/PMC2760993/). The simulation uses grouped fictional trajectories and cannot reconstruct a trial from published margins.
- **Rare diseases.** Enter up to eight reports per overlap problem. Population basis and evidence for a subset, equality, disjointness or bounded intersection or union must be explicit. Unknown overlap remains free. A feasible witness demonstrates one possible allocation across membership patterns. The solver status indicates whether optima are proved. Compare the two treated scenarios before assuming distinct reports have distinct children. The control model addresses a separate population. Sensitivity removes one stated condition at a time.
- **Regulatory atlas.** The first date is the decision date of interest. The second is the date by which evidence could be known, defaulting to the first. Jurisdiction, medicine and indication matter. A recommendation alone cannot supply a country-level legal date. A positive date gap in the historical examples means the US date came first. A date difference does not measure access.

## Audit counts and denominator changes
The [arm table](audit/arms.csv) and [contrast table](audit/contrasts.csv) preserve printed percentages separately from the ratios calculated from reported evaluable counts in [Meis Table 2](https://www.nejm.org/doi/pdf/10.1056/NEJMoa035140#page=5) and [FDA Table 7](https://www.fda.gov/media/162305/download#page=20). The FDA table also contains stratified estimates. Keep the trial publication's neonatal definition separate from the FDA analysis. These scripts use only delivery thresholds.

```sh
node bin/evidence.mjs rounding examples/rounding.json
node bin/evidence.mjs denominators examples/denominators.json fresh-audit
node bin/evidence.mjs tipping examples/tipping.json
node bin/evidence.mjs transport examples/transport.json
```

- Supply a decimal percentage as a string to retain its precision. Inversion assumes an unadjusted binary participant proportion with decimal half-up rounding. A feasible reconstruction still requires a source. Never apply it to adjusted, recurrent-event or survival estimates.
- Raw differences are treatment minus control. The contrast table is expressed in percentage points. The binary, tipping and transport functions use proportions. Missing outcomes can range from no event to event. The threshold audit also enforces nondecreasing counts by gestational week. It uses no person-level links and assumes an outcome could be assigned to every missing participant. These ranges omit sampling uncertainty.
- Tipping points give the first count of additional treated events that could reach or exceed a tie under each specified control completion. Null means unreachable. The transport example assigns a zero-to-one risk range to an unobserved arm. Restricting to supported strata changes the target population. Weighting alone cannot remove selection bias.

## Query or rebuild the index
The [SQLite index](evidence.sqlite) contains historical catalogue rows, sources, dependencies, earlier date pairs, current direct investigations and facts, the exercise key and scored examples. Workbench observations are kept in the comparison export. No API keys are required.

```sh
node bin/evidence.mjs verify evidence.sqlite
node bin/evidence.mjs find evidence.sqlite COAPT admission
node bin/evidence.mjs chain evidence.sqlite M1.1
node bin/evidence.mjs chain evidence.sqlite current/R2.2
node bin/evidence.mjs build fresh.sqlite
node bin/evidence.mjs verify fresh.sqlite
```

Use the [schema](lib/schema.sql) for other read-only queries. The logical digest covers the expected tables and rows. Byte-level database hashes may depend on the SQLite version. The checked-in index is a derived output and can be rebuilt from the packaged inputs.

## Check reuse before splitting
The catalogue includes 213 previous records in a frozen local export. They are retained for method development. They receive no credit as fresh research. Source links and legacy record fingerprints are in [the previous export](data/previous.json). A normalised URL can identify a repeated document. Trial extensions, pooled reports and common controls can still overlap across different URLs.

```sh
node bin/evidence.mjs policies
node bin/evidence.mjs trace current/R2.2 legacy/pairs:11
node bin/evidence.mjs partition 5
```

The partition keeps linked records together, excludes connections to the held records and reports how many candidates remain. Inspect paths before changing an edge or assuming a held-out group is independent. Use [the timing plan](timing/plan.json) and the measured phase log for the offload experiment. Do not add modelled budget penalties to already observed correction time.
