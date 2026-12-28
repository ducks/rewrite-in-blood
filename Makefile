.DEFAULT_GOAL := help
CLI = target/debug/rewrite-in-blood
.PHONY: help setup doctor build release test test-unit test-integration check fmt fmt-check lint validate demo examples verify-examples ci dist docker-build docker-test clean
help:
	@echo "setup doctor build release test test-unit test-integration check fmt fmt-check lint validate demo examples verify-examples ci dist docker-build docker-test clean"
	@echo "corpus-list corpus-test compatibility-check donor-demo donor-integration regression-demo bw006-dry-run"
	@echo "crossmatch-demo crossmatch-test crossmatch-integration"
	@echo "ci runs portable checks. verify-examples requires Blood and all native runtimes."
setup:
	cargo fetch --locked
build:
	cargo build --locked
doctor: build
	$(CLI) doctor
release:
	cargo build --release --locked
	target/release/rewrite-in-blood validate
test:
	cargo test --locked
test-unit:
	cargo test --locked --bin rewrite-in-blood
test-integration: build
	cargo test --locked --test cli
	bash tests/offline.sh
check:
	cargo check --locked --all-targets
fmt:
	cargo fmt
fmt-check:
	cargo fmt --check
lint:
	cargo clippy --locked --all-targets -- -D warnings
validate: build
	$(CLI) validate
demo: build
	bash tests/offline.sh
examples: build
	$(CLI) example list
verify-examples: build
	python3 tests/full.py
ci: fmt-check check lint test-unit test-integration validate crossmatch-test
dist: release
	bash scripts/dist.sh
docker-build:
	docker build -t rewrite-in-blood:local .
docker-test: docker-build
	docker run --rm --network none rewrite-in-blood:local validate
clean:
	cargo clean

.PHONY: corpus-list corpus-test compatibility-check donor-demo donor-integration regression-demo bw006-dry-run
corpus-list: build
	$(CLI) corpus list
corpus-test:
	cargo test --locked donor
compatibility-check: build
	$(CLI) compatibility validate
donor-demo: build
	python3 tests/donor.py demo
donor-integration: build
	python3 tests/donor.py all
regression-demo: build
	python3 tests/donor.py regression
bw006-dry-run: build
	$(CLI) eval dry-run top

.PHONY: crossmatch-demo crossmatch-test crossmatch-integration
crossmatch-demo: build
	python3 tests/crossmatch.py demo
crossmatch-test: build
	python3 tests/crossmatch.py
crossmatch-integration: build
	python3 tests/crossmatch.py native
