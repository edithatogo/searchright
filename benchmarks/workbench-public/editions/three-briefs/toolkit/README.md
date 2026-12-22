# Public evidence review 2
Run from toolkit/ with Node 26.15.0 or later. No dependencies, accounts or network calls are required. The earlier editions supply 153 public source records. The command loads the current edition from the adjacent research directory if present. Keep the entire folder together. The supplied SQLite snapshot is a convenience copy. Commands other than verify and save use the JSON sources directly.

## Start
```sh
node bin/review.mjs summary
node bin/review.mjs find finerenone
node bin/review.mjs show prior/M2.3
node bin/review.mjs examples
node bin/review.mjs effects
node bin/review.mjs compare 'M1.3#1' 'M1.3#2'
node bin/review.mjs overlap 370 477 594
node bin/review.mjs prior-check
node --test
```

The search includes record contents. Use the ID to retrieve the original row, its source file digest, ordinal, links and any mapped related records. The legacy prefix covers nine earlier tables. The prior prefix identifies the fifteen-assignment experiment. The current prefix identifies the three-brief experiment. A reported count needs its accompanying basis. Leave unavailable denominators blank.

The examples command covers participants and assignments, treatment and analysis subsets, pooled participants, and conflicting dates. The overlap command assumes at most one assignment per participant in each of two trials. Omit the third parameter for bounds when the distinct count is unknown. The stages command reads a JSON object containing any of entered, assigned, treated and analysed. An analysis can include untreated people. Only use counts that describe the same trial population.

The effects command covers 22 selected comparisons from the prior methods reports. Keys include a report number and an outcome number. The comparison command checks shared evidence groups, scale, follow-up, time origin, comparator and interval details. A common broad label such as MACE can conceal different component definitions. Always inspect the source. No numeric pooling or clinical inference is implemented.

The history command takes an array of event objects, brand and jurisdiction US or EU. Each event needs brand, jurisdiction, date, indication, source, locator and type. See lib/history.mjs for the event vocabulary. A first decision must be explicitly identified and a regulator link supplied. The code checks the host and date syntax. Confirm the actual decision and historical indication manually.

## Audit a batch
```sh
node bin/review.mjs questions inputs/direct.json
node bin/review.mjs audit inputs/direct.json inputs/observed.json inputs/reviewed.json
node bin/review.mjs paired prior inputs/direct.json inputs/observed.json inputs/observed.json
```

Questions expose only ID, public label and requested field names. Keep the reference separate during evaluation. Inputs must be arrays with unique IDs such as M1.1, R2.3 or A5.4. Use strings for PMIDs, positive integer counts and ISO dates. A null indicates missing support. The exact comparison checks PMID and N or US and EU dates. An abstract-only source may conflict with an independently reviewed full paper. Keep both editions and explain changes in review. A corrected comparison is descriptive.

The queue includes conflicts, missing answers, source gaps and review notes. It selects one additional unflagged record per project by a repeatable ordering for inspection. Agreement on two fields alone cannot resolve the clinical result or population basis. The example paired command is a self-comparison and should give zero. Supply distinct answer files for a real comparison. The paired calculation retains complete source groups only. It counts an eligible group as correct only when every record passes. Unanswered eligible records remain in the denominator.

## Source relationships and recovery
The five deterministic folds group exact shared links after removing URL fragments, plus recorded report relationships. Topic edges aid navigation and do not merge source groups. A candidate new group has no mapped older member. Cohort reuse without a shared citation or explicit mapping can escape detection. The partition is specific to this edition. Do not infer genuine independence from a unique identifier or fold.

```sh
node bin/review.mjs save ../rebuilt.sqlite
node bin/review.mjs verify ../rebuilt.sqlite
```

Use a new path. The writer checks the database, then creates a link without replacing a prior edition. SQLite verification checks foreign keys, reachability of citations and agreement of linked group assignments. Check the supplied file hashes separately for the edition identity. A revised current dataset requires rebuilding the snapshot. The code is Apache-2.0. The research extracts and links retain their underlying source rights.

## Shared controls
Run `node bin/review.mjs lineage ../research/arms.json` for an arm-level example. The output compares arm appearances across all contrasts with the total counted once per arm. Participants in different trials may still overlap. Explicit source and basis fields are required. An arm outside the selected contrasts stays visible.

## Data export
Use `node bin/review.mjs export ../new-export` to write separate reference, study, historical decision, relationship, comparison and source group tables. The full JSON retains the original payload. Null CSV fields are empty. Preserve the primary study basis when using these tables. Date gaps are signed calendar days, not times under review. Links and review notes require source inspection before reuse.
