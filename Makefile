.PHONY: bootstrap check test coverage security contracts docs verify package

bootstrap:
	bash scripts/bootstrap.sh

check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --all-features -- -D warnings

contracts:
	python3 scripts/validate_repository.py

test:
	cargo nextest run --workspace --all-features
	cargo test --workspace --doc --all-features

coverage:
	cargo llvm-cov nextest --workspace --all-features --fail-under-lines 90

security:
	cargo deny check
	cargo audit
	zizmor --min-severity medium .github/workflows

.PHONY: maintenance-check
maintenance-check:
	@git symbolic-ref --short HEAD | grep -vx main
	@test "$$(git -C "$${REPOSITORY_STANDARDS:?Set REPOSITORY_STANDARDS to the pinned checkout}" rev-parse HEAD)" = 06cbb4d763719f0ef00ea22b519c9f496482b8de
	git -C "$$REPOSITORY_STANDARDS" diff --quiet HEAD -- scripts/local_agent_maintenance.py
	git diff --check HEAD
	python3 -I -B "$$REPOSITORY_STANDARDS/scripts/local_agent_maintenance.py" check-diff --repo-dir .
	python3 scripts/sync_context_lock.py --check
	python3 scripts/generate_source_hash_manifest.py --check

verify:
	bash scripts/verify.sh

package:
	cargo package -p searchright-cli --locked
	cargo package -p searchright-mcp --locked
