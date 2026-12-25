# Recovery reference rehearsal

`scripts/recovery_rehearsal.py --self-test` exercises a deterministic,
network-free file recovery scenario:

1. write canonical audit, snapshot and contract files through temporary files
   and atomic replacement;
2. leave a stale temporary file and prove it cannot replace canonical state;
3. create a hash-addressed backup manifest;
4. corrupt the primary snapshot;
5. restore into a clean destination;
6. repeat the restore and verify idempotency;
7. tamper with the backup and require hash verification to reject it.

The canonical receipt is `verification/recovery/rehearsal.json`.

This rehearsal proves only the reference mechanics in the current local
filesystem. It does not prove encrypted backup, cross-platform durability,
production recovery time or recovery point objectives, object-store semantics,
or an operational team's incident readiness.

## Writable fixture and replay execution recovery

The shared provider registry can retain cumulative execution progress through
`FilePageCache` when the existing execution policy enables both replay and cache
writes. The recovery key binds the authority-derived cache namespace, exact
request and run identity, provider version and mode, endpoint, and runtime
version. Read-only replay does not create or update progress files.

A bounded, checksummed checkpoint records page attempts, admitted subrequests,
and the original start and last observed wall-clock time. Each admission is
persisted before its adapter operation. Cancellation consumes that admission:
a reopened run may continue only if its original retry and request budgets have
capacity. Total deadlines include downtime, and observed clock rollback fails
closed. The existing page cache replays completed pages without spending another
adapter attempt.

Checkpoint replacement uses the review store's existing writer lock, a synced
same-directory temporary file, and directory sync where supported. Corrupt,
oversized, expired, or mismatched checkpoints fail before new adapter admission.
An abandoned writer lock still requires the existing verified recovery procedure.

The native regression cases are in
`crates/searchright-store/src/page_cache.rs`; they exercise actual Tokio task
cancellation and store reopening, exhausted retry/subrequest budgets, invalid
progress, and read-only replay. Run them with
`cargo test --locked -p searchright-store page_cache::tests`.
Exact-revision hosted qualification is recorded in
[PR #857](https://github.com/edithatogo/searchright/pull/857); source presence alone
does not establish a passing run.

This profile is limited to writable fixture/replay execution. It does not
qualify device or process power loss, live Retry-After recovery, untrusted clocks
or storage, or zkTLS provenance. Existing cache entries created before progress
checkpoints cannot establish earlier cumulative consumption. The checkpoint
does not authenticate hostile storage or grant execution authority. Original
Track 38 live, cryptographic, and acceptance obligations remain open.
