# Green CST layout review — 20 December 2026

## Reviewed source delta

The fork policy requires a new review for each source change at the same upstream
version. This review covers only `third_party/noyalib/src/cst/green.rs` relative to
SearchRight head `1507b28dab3bb05743e6bb4eb7090c5bb8c88114`:

- Before SHA-256: `59768cc4305f612f1a5435a402c9b2a0d3738d2e15e7c67495e9d71a57b3cbe0`.
- Candidate SHA-256: `b2d33d130b49e6dbb14625fdcd583a9f6381cb8efc8248d12a65e06f28bf5af4`.

The change adds a reasoned `variant_size_differences` allowance to `GreenChild`
alone and compile-time ceilings of 24 bytes for each whole `GreenChild` and
`GreenNode`. The bounds apply on every compiled target and do not assume scaling
with pointer width or promise a Rust ABI. A compiler or target that exceeds the
budget must fail compilation and receive a fresh layout review.

Rust documents this lint as a relative size heuristic. The
[failed nightly compiler's implementation](https://github.com/rust-lang/rust/blob/1e69bab43/compiler/rustc_lint/src/types.rs)
compares variant sizes without trailing padding; its
[official lint guidance](https://doc.rust-lang.org/nightly/rustc/lints/listing/allowed-by-default.html#variant-size-differences)
does not establish a correctness defect from that ratio. Here, nodes remain
inline and token lengths remain `u32`. The corrected documentation distinguishes
the token field payload from the full enum stride in child arrays. No cache
performance improvement is claimed by this repair.

Public variants, fields, runtime methods, allocation paths, checked length
summation and iterative destruction are unchanged. The crate-wide lint remains
`deny`; other enums and correctness/security lints retain their existing policy.
The manifests, optional `sval` configuration, locks, audit and dependency approval
files are unchanged. In particular, the vendored manifest remains SHA-256
`14b118e8e26ebcce0f80c6ea5410a59a423714e9fb10ae232eba4bd2bfa91f26`.
This source review does not extend an existing dependency approval or establish
deployment admission.

A separate assistant source reviewer (`privacy_producer_review`) checked the
exact candidate hash and measurement evidence on 20 December 2026 and found no
blocking issue. The review confirmed unchanged runtime declarations and paths,
the scope of the allowance, the whole-type ceilings, input identities and the
explicit limits on compiler and native-test evidence.

## Local evidence and remaining qualification

An exact-source module probe includes the real `green.rs` and `syntax.rs`, with
the normal standard-library `Arc`, `String` and `Vec`. On the pre-existing
`rustc 1.100.1 (20ddd0171 2026-11-25)`, host `x86_64-unknown-linux-gnu`, both
versions measure `GreenNode = 24`, `GreenChild = 24`, pointer width 8 bytes, and
`(SyntaxKind, u32)` field tuple 8 bytes. This is supplemental layout evidence:
that older compiler accepts the original source too, so it does not reproduce
or qualify the failed Rust 1.103 nightly build. No 32-bit target was executed.

The candidate module compiles with `-D variant_size_differences`. Two temporary
negative probes fail as expected: a 23-byte budget triggers constant-evaluation
failure, and an unrelated oversized enum still triggers the denied lint. The
source passes the available Rust 1.100.1 formatter; it reports the existing
nightly-only formatting options as unsupported.

The existing `verification/noyalib-fork` tests were attempted with `--locked
--offline --tests`, but dependency resolution stopped before compilation because
the exact locked `hashbrown` package was absent locally. No dependencies were
installed and no lockfile was changed. Existing vendor CST coverage includes
`final_cst_document_clone_then_independent_edits`,
`final_cst_clone_preserves_anchors`, fixture round trips and
`green_child_token_text_covers_both_arms`; these were inspected, not executed in
this local preparation. They belong to vendor test binaries outside the root
workspace; the fork fixture is also a separate workspace.

The exact candidate still requires the pinned Rust 1.97.1 checks, the full
Nightly forward-compatibility command, native fork/CST qualification and all
required receiving checks. Existing mutation evidence belongs to its recorded
head and cannot qualify this changed source.

## Strict qualification follow-up

The published candidate `258a5eb34d068b1ad81ad30c7ea70522f3e29ea1` then failed
[Windows job 156078798088](https://github.com/edithatogo/searchright/actions/runs/50582585312/job/156078798088).
Rust 1.97.1 on `x86_64-pc-windows-msvc`, running the unchanged strict Clippy
command, rejected the two `core::mem::size_of` calls with
`unused_qualifications` and suggested the already-in-scope `size_of` spelling.

This follow-up changes only those two call spellings. Both 24-byte ceilings,
the enum-local layout allowance, all other source declarations and every
existing lint remain unchanged. The resulting `green.rs` SHA-256 is
`50aed26677fd3eabf59e1c927fcd58898a050862a7f46bb7b46a0b669cf66689`;
the earlier candidate hash and review above remain historical evidence.

The exact-source module probe on the available Rust 1.100.1 now denies both
`unused_qualifications` and `variant_size_differences`. It reproduces exactly
the two qualification errors before this change and passes afterward, with
both whole types still 24 bytes. This probe remains supplemental: the new
source still requires pinned compiler, full crate, Nightly, native and receiving
qualification. No dependencies, locks, optional features or approvals change.
