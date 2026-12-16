# unicode-general-category 1.1.0 source review

Review date: 16 December 2026. Reviewer: **OpenAI ChatGPT coding agent**.
This is an AI-assisted full source review of one exact published package, not
an independent human attestation or certification of the dependency graph.
Primary track: **Track 16**; delivery surface: existing PR #846 / issue #241.

## Decision and admission boundary

The completed review supports a proposed `safe-to-deploy` full audit for
`unicode-general-category 1.1.0`. The reviewer read every handwritten Rust
source file, including the build script and tests, and reviewed the complete
generated table using a restricted parser, official Unicode data and exhaustive
finite-domain bounds checks. No unsafe operation, network access, process
execution or runtime allocation/I/O was found in the package. The build script
has one intended write: the generated `category.rs` beneath Cargo's `OUT_DIR`.

Receiving Cargo Vet qualification remains a separate gate. The source-review
batch did not execute Rust, install tools, change dependency versions, or
establish a passing repository admission result. The proposed audit does not
renew expired exemptions, confer publisher trust, or retire the unresolved
`rustls 0.23.43`, `rustls-webpki 0.103.13` or `tokio 1.53.1` roots.

There is no exemption/proposal for this exact crate in the receiving store.
Accordingly, this review can cover its exact current audit gap but cannot
reduce the **218 expired approvals** reported by the preceding December
triage. Any numerical change in native Cargo Vet failures must be measured by
the receiving resolver; it is not asserted from this source inspection.

## Source identity and bounded scope

The receiving base is
`3709e7b03f5485bc0d49b5fccd908b6a85c46f3d`. Its unchanged `Cargo.lock` has
SHA256 `8bbb29a9386fc2bbd13a96197271e85552bb814b3e8f9da89ead7a6448387e85`.
The lock identifies `rmcp 3.12.0` as the direct consumer of this crate.

| Evidence | Exact identity |
| --- | --- |
| [Published registry archive](https://static.crates.io/crates/unicode-general-category/unicode-general-category-1.1.0.crate) | 36,486 bytes; SHA256 `0b993bddc193ae5bd0d623b49ec06ac3e9312875fdae725a975c51db1cc1677f`, equal to the workspace lock |
| [Upstream commit](https://github.com/yeslogic/unicode-general-category/tree/cb2d8a62f035c33d6971b99322aae65f3cea7c88) | `.cargo_vcs_info.json` names `cb2d8a62f035c33d6971b99322aae65f3cea7c88`; all four Rust files and `Cargo.toml.orig` match the corresponding commit files byte for byte |
| [Unicode 16.0 general-category reference](https://www.unicode.org/Public/16.0.0/ucd/extracted/DerivedGeneralCategory.txt) | 274,423 bytes; SHA256 `7676ab755a41ef82108460238569e60ad65c191ddafe61b36c6765ec1353f293` |
| [Unicode 16.0 property aliases](https://www.unicode.org/Public/16.0.0/ucd/PropertyValueAliases.txt) | 80,773 bytes; SHA256 `440fd3e5460b9bfe31da67b6f923992e1989d31fe2ed91e091c4b8f8e2620bf9` |

All 13 archive members are regular files; the inspection rejected duplicate
names, parent traversal and unexpected archive prefixes. Sources were read
from the archive without executing or arbitrarily extracting its contents.

| Reviewed surface | Actual size and role |
| --- | --- |
| `build.rs` | 201 lines; compiles and serializes the fixed Unicode table |
| `src/category.rs` | 23 lines; includes that output and performs the public character lookup |
| `src/lib.rs` | 79 lines; `no_std` library, public exports, Unicode version, all 30 abbreviation arms and tests |
| `src/tables.rs` | 4,145 lines; generated enum and 4,099 literal category ranges |
| Packaging and provenance | Both manifests, packaged lock, VCS metadata, README, Makefile, workflow, ignore file and complete licence |

These are file line counts, including comments and tests, rather than a
general estimate of outstanding review work. The normalized manifest names
the build script and the single library target. It declares no feature table,
dependencies, build dependencies, dev dependencies, proc macro or additional
targets. There are no target-specific source branches; the review covers the
complete published package without relying on a reduced feature selection.
The runtime index argument assumes a target with at least 32-bit `usize`,
as used by Searchright's desktop/server targets; 16-bit portability is outside
this review's deployment scope.

Fresh read-only snapshots of the four already-approved peer registries
(Bytecode Alliance, Embark Studios, Mozilla and Zcash) contained no audit entry
for this crate. Their exact source URLs, retrieval time and hashes are in the
evidence receipt. This was candidate selection, not an import refresh or an
acceptance of wildcard/publisher evidence; `imports.lock` remains unchanged.

## Source findings

### Build script and generated-code boundary

`main` reads Cargo's `OUT_DIR`, appends the fixed basename `category.rs`, and
creates that file. There is no other environment access, filesystem read,
network client, external command, dynamic library or unsafe operation. Missing
`OUT_DIR` and write failures stop compilation through ordinary panics. The
review assumes the usual trusted Cargo build environment; it does not grant
the dependency permission to select an arbitrary output path.

`compile_table` reads the packaged constant table, whose minimum is zero and
maximum is `0x10FFFF`. The block size is the fixed power of two 256. The
inclusive loop extends to `0x110000` to flush the preceding final block; the
extra point only fills a temporary block that is not serialized. The bounded
addition fits `u32`, and each temporary block index is masked to 0–255.
Deduplication uses equality of fixed 256-element enum vectors. The generated
block offsets and runtime indices were independently checked as described
below.

`lookup` uses binary search over the ordered, non-overlapping range array.
Its `PrivateUse` fallback is used for the final build sentinel; every code
point through `0x10FFFF` is covered by an explicit source range. `write_table`
emits fixed Rust syntax, numeric constants and `Debug` output from the closed
enum. No untrusted string or input file is interpolated into generated code.
The `u16` offset type is sufficient for the reviewed exact dataset.

The Makefile's manual `yeslogic-ucd-generate` invocation is not part of Cargo's
build script, and was not run for this review. The packaged CI workflow is
upstream development configuration; it is not executed when the registry
dependency builds. Its external actions are not accepted as audit evidence.

### Runtime lookup and abbreviations

The public lookup accepts a Rust `char`, casts it to `u32`, chooses a block
offset and then indexes within that block. All valid scalar values are in
the reviewed domain and fit `usize` on the scoped targets. With the exact
generated table, both indices stay in bounds. The branch above
`LAST_CODEPOINT` is unreachable for a valid `char` because `LAST_CODEPOINT`
is `0x10FFFF`.

The runtime has no allocation, mutable global state, callbacks, file/network
access, unsafe code or input-dependent iteration. Its work is two checked
array accesses and a bounded branch. `GeneralCategory::abbreviation` is a
complete match over the 30 enum variants returning static strings; every
mapping agrees with the official Unicode 16.0 property aliases.

### Complete generated-data and index checks

The accompanying standard-library-only Python checker verifies the exact
archive and reference hashes before inspection. It accepts the entire
generated Rust file only if it consists of the reviewed enum and literal
range-array grammar; no additional source content is left unparsed. It then
checks range ordering, continuity, category membership, the entire code-point
domain, official category aliases, and the fixed build algorithm's output
indices. The independent Unicode reference is grouped by category, whereas
the crate's ranges are ordered by code point.

| Executed check | Result |
| --- | --- |
| Generated enum / source ranges | 30 variants / 4,099 ranges; complete grammar accepted |
| Reference coverage | 4,099 reference ranges; no overlaps or gaps |
| Official-data agreement | All 1,114,112 code points, including all 1,112,064 valid Rust scalar values, agree |
| Modelled block layout | 4,352 block offsets; 163 unique blocks of 256 categories |
| Generated offset bound | Maximum 41,472, below the `u16` maximum 65,535 |
| Runtime category index bound | Maximum 41,727 into 41,728 entries; every offset index also in bounds |
| Modelled output agreement | Every modelled lookup agrees with the official data |

The checker models the source algorithm in Python; it **does not execute the
Rust build script**. These checks support the reviewed finite-data and bounds
arguments. They do not establish compiler correctness, native cross-platform
execution, or behavioural correctness of `rmcp` or another consumer.

The package declares Apache-2.0 and includes that licence. The external Unicode
reference files identify Unicode's data terms; the fetched reference licence
is Unicode License V3. The receipt records those identities. This patch does
not redistribute the crate archive or Unicode reference data, and this source
review is not a separate legal clearance for downstream redistribution.

## Reproduction and evidence

Download the three hashed inputs above into one directory with these names:

- `unicode-general-category-1.1.0.crate`
- `Unicode-16.0.0-DerivedGeneralCategory.txt`
- `Unicode-16.0.0-PropertyValueAliases.txt`

Then run:

```sh
python docs/security/unicode-general-category-1.1.0-review-check.py /path/to/downloaded-artifacts
```

The recorded execution exited zero. The checker performs no network access,
has no third-party Python dependency, and prints its measured counts as JSON.
The [evidence receipt](unicode-general-category-1.1.0-review-evidence.json)
contains all package-member hashes, download identities, upstream comparisons,
checker hash and the observed result. The
[checker source](unicode-general-category-1.1.0-review-check.py) is retained so
the finite-domain validation can be repeated without installing the crate.

The criterion recommendation follows the actual source review and these
bounded supporting checks. A subsequent receiving
`cargo vet --locked --frozen --no-minimize-exemptions` and governance check
remain required. A successful build alone would not satisfy the review, and
this single audit cannot clear the repository's remaining admission debt.

## Receiving resolver diagnostic — 16 December 2026

After source review and an independent checker rerun, the exact full audit was
recorded with explicit AI attribution. A SHA256-verified official Cargo Vet
**0.10.5** binary compared isolated copies of the unchanged all-features locked
workspace store before and after this one addition. Both checks used
`--locked --frozen --no-minimize-exemptions --no-registry-suggestions`; no peer
imports or exemptions changed.

The diagnostic failure set decreased from **20 to 19 exact versions**. The only
resolved entry was `unicode-general-category 1.1.0` for `safe-to-deploy`; no new
failures appeared. The resolver's `explain-audit` command also selected this
exact full audit. Both complete checks still failed. This comparison retains
the existing exemptions for diagnosis and does not validate the **218 expired
approvals**. It is not the exemption-free review backlog count.

The repository CI pins Cargo Vet **0.10.2**, whose receiving execution for this
batch remains pending. The diagnostic tool version is recorded and is not
substituted for that CI gate. The complete before/after results, input/tool
hashes, flags and limitations are in
[the resolver receipt](../../verification/receipts/track-16-unicode-source-audit-2026-12-16.json).
No exemption retirement, expiry renewal, full-graph qualification or track
closure follows from this one resolved source-audit gap.
