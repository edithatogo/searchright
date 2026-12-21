# Track 16: stacked pull-request auto-merge compatibility

## Observed failure

The delivery job for [PR #872 at `1768a2ac`](https://github.com/edithatogo/searchright/actions/runs/50719017007/job/156506779734)
failed on 2026-12-21 when `gh pr merge --auto --rebase` received
`Auto-merge is not supported for stacked pull requests` from GitHub.
[PR #869](https://github.com/edithatogo/searchright/actions/runs/50599129513/job/156134241662)
has the same failure. The live REST responses place both PRs in stack 5500849:
#872 is the bottom member targeting `main`, and #869 is the next member. A
non-default-base check therefore cannot identify every stacked PR.

The affected runner image supplies GitHub CLI 2.107.0. Its
[auto-merge input](https://github.com/cli/cli/blob/v2.107.0/pkg/cmd/pr/merge/http.go)
omits `includeStack`; GitHub's current
[GraphQL input contract](https://docs.github.com/en/graphql/reference/pulls#input-object-enablepullrequestautomergeinput)
documents that field and `expectedHeadOid`. This is a client/API compatibility
repair, not a change to the repository's merge authority or admission policy.

## Bounded implementation plan

1. Keep scope admission, the ready/same-repository condition, the protected
   `github-issue-write` environment, permissions and job timeout unchanged.
2. Read current PR metadata and validate its repository, identity, ready/open
   state, base branch and head against the triggering event before a write.
3. Use the documented stack auto-merge mutation only when the live response
   identifies a stack. Bind it to the triggering head and select a linear merge
   method that the live repository settings permit.
   GitHub applies this request to the selected member and eligible members below
   it; its required checks and stack eligibility rules remain authoritative.
4. Preserve ordinary-PR CLI behavior with an expected-head lease. Propagate API,
   identity, stale-event and permission failures without a fallback merge.
5. Keep the privileged job checkout-free. Exercise its exact inline program
   through mocked CLI calls, including a stack bottom that targets `main`.

## Verification and limits

The pinned `requirements/validation.txt` environment ran 400 Python tests:
399 passed and one existing test was skipped. The 15 delivery regressions all
passed. Workflow hardening passed for all 21 workflows and 38 jobs. Locked
TypeScript/Pyright contract binding checks also passed. At local candidate
`c905d619e44434d12a9e8e3fdfd8581b9dae35f8`, all 57 static gates passed in
42.017 seconds, including the unchanged clean-tree packaging gate (four
artifacts and 3,802 files compared) and the 3,448-entry source manifest.

The initial development harness recorded missing local binding tools and the
dirty-tree packaging precondition. Those diagnostics are preserved. The locked
binding installation was supplied from an identical package lock before the
clean candidate run. Its complete log, source identity and input hashes are
retained in the candidate validation receipt.

Reproducible local commands:

```sh
python -B -m unittest discover -s tests
python scripts/check_workflow_hardening.py
python scripts/check_contract_bindings.py
python scripts/run_static_harness.py
python scripts/generate_source_hash_manifest.py --check
```

Full candidate verification, hosted workflow execution and exact merged-main
confirmation remain required for admission.
No real merge or auto-merge API is called by the local regression suite. This
record does not claim that stack linearity, required checks or merge conflicts
have been repaired, or that GitHub has accepted a live auto-merge request.

## Repository merge-method compatibility

The receiving review on 2026-12-21 found a second compatibility issue: the live
SearchRight repository allows squash merges, while rebase and merge-commit
methods are disabled. A request fixed to `REBASE` would therefore still fail.
These repository settings are retained.

Before either ordinary or stack auto-merge, the adapter now reads the existing
repository resource and checks its exact repository name and ID. The two linear
method settings must be explicit booleans. It retains rebase preference when
permitted, otherwise selects squash when permitted, and fails before any write
when neither method is allowed or the metadata is unavailable or malformed.
The ordinary CLI option and stack mutation use the same selected method and
retain their expected-head lease. The server's current method settings, required
checks and stack eligibility controls remain authoritative if settings change
between the read and the request.

The expanded suite has 17 focused tests. It covers the observed squash-only
configuration for ordinary and stacked PRs and rejects repository identity
changes, missing or non-boolean settings, no permitted linear method, malformed
responses, API errors and timeouts. Existing ready/same-repository admission,
environment, permissions, checkout boundary, stack membership, expected-head
and acknowledgement checks are retained. The earlier 15-test and static results
above belong to their recorded candidate; receiving-tree verification is
recorded separately.

On top of published candidate `2f6eddc9031c17f489d93c040162e9799704f03d`,
all 17 expanded focused tests passed. Complete Python discovery reported 402
tests, with 401 passed and the same existing skip. Workflow hardening also
passed for 21 workflows and 38 jobs. These method-selection checks precede
reception of the other CI repairs and do not replace full receiving-tree
verification.
