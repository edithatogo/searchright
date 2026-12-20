# Rust documentation output isolation

Primary Conductor track: **16**. This maintenance delivery supports SR-033 and
T16-A001 by repairing the documentation build shared by local admission and CI.

## Executed failure

Searchright PR #869, source `76a682ea1712330deab4b56c17d5001178c9977f`, failed
[macOS CI job 156068728373](https://github.com/edithatogo/searchright/actions/runs/50579325000/job/156068728373)
in `cargo doc --workspace --all-features --no-deps --locked`. Cargo reported that
the `searchright` library and the `searchright-cli` binary named `searchright`
both wrote to `target/doc/searchright`. Documentation generation then failed
with 24 missing HTML output files and exit status 101. The earlier formatting,
lint, unit/integration, schema, CLI distribution and doctest steps passed on
that observed source revision.

## Repair

`scripts/build_rust_docs.py` reads the configured Cargo target directory from
locked, dependency-free metadata. Relative directories are resolved against the
workspace; argument lists preserve paths containing spaces. It builds workspace
documentation with only `searchright-cli` excluded, then explicitly builds that
package into the separate `cli-rustdoc` target directory. Both commands retain
`--all-features --no-deps --locked`. Either command's failure fails the helper;
metadata errors stop before documentation begins.

`.github/workflows/ci.yml` and `scripts/verify.sh` now delegate their documentation
build step to that helper. Release verification already calls `scripts/verify.sh`.
This changes the local verifier's implementation, so an older verifier hash or
earlier full-suite result does not qualify this candidate. The facade and CLI
names, manifests, lockfiles, documentation tests and other verification commands
are preserved. Both documentation sets remain enabled and have distinct outputs.

## Verification boundary

The seven focused tests exercise output preservation while modelling rustdoc's
replacement of a crate directory, absolute and relative paths containing spaces,
invalid metadata, unavailable Cargo, failure propagation at each Cargo boundary,
and the shared local/CI entry point. These tests passed locally. Their Cargo
subprocesses are simulated and do not establish native documentation generation.

The local capability check found no Cargo, rustc or rustup on PATH and no Cargo or
rustc at the supplied `/opt/rust/bin` location. No toolchain was installed and no
native documentation build is claimed. Exact Rust 1.97.1 hosted documentation and
all required candidate checks remain pending. The final clean-commit static
harness result and detailed logs belong in the candidate verification receipt;
this note does not promote an unexecuted gate or supersede the original failure.
