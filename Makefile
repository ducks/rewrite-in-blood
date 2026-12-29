.DEFAULT_GOAL := help
CLI = target/debug/rewrite-in-blood
.PHONY: help setup doctor build release test test-unit test-integration check fmt fmt-check lint validate demo examples verify-examples ci dist docker-build docker-test clean
help:
	@echo "setup doctor build release test test-unit test-integration check fmt fmt-check lint validate demo examples verify-examples ci dist docker-build docker-test clean"
	@echo "corpus-list corpus-test compatibility-check donor-demo donor-integration regression-demo bw006-dry-run"
	@echo "crossmatch-demo crossmatch-test crossmatch-integration"
	@echo "bridge-test bridge-demo bridge-integration bridge-report bridge-bench-smoke bridge-probe"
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

.PHONY: bridge-test bridge-demo bridge-integration bridge-report bridge-bench-smoke bridge-probe
BRIDGE = target/release/rewrite-in-blood
bridge-test:
	cargo test --locked bridge
bridge-demo: release
	@work=$$(mktemp -d); echo "$$work/run"; $(BRIDGE) bridge demo "$$work/run" > "$$work/output.json" && python3 tests/bridge/transcript.py "$$work/run"
bridge-integration: release
	BIN=$(BRIDGE) python3 tests/bridge/live.py
bridge-probe:
	python3 tests/bridge/probe.py
bridge-report:
	@test -n "$(RUN)" || { echo 'Set RUN to a demo directory'; exit 2; }
	$(BRIDGE) bridge report "$(RUN)/repaired-verification"
bridge-bench-smoke: release
	@set -eu; work=$$(mktemp -d); echo "$$work/bench.json"; \
	$(BRIDGE) bridge demo "$$work/run" > "$$work/demo.json"; \
	receipt=$$(python3 -c 'import sys,json;print(json.load(open(sys.argv[1]))["repaired"]["verification"]["receipt"])' "$$work/demo.json"); \
	$(BRIDGE) bridge bench "$$work/run/repaired" "$$work/run/repaired-verification" "$$receipt" > "$$work/bench.json"

# Autotransfusion
AUTO = python3 experiments/autotransfusion/run.py
.PHONY: auto-plan auto-test auto-demo auto-freeze auto-baseline auto-build-g1 auto-gate auto-prepare-g2 auto-build-g2 auto-compare auto-report auto-integration
auto-plan:
	@cat experiments/autotransfusion/scope.json
auto-test:
	python3 -m unittest discover -s experiments/autotransfusion
auto-demo:
	@$(AUTO) demo
auto-freeze auto-baseline auto-build-g1 auto-gate auto-prepare-g2 auto-build-g2 auto-compare auto-report auto-integration:
	@$(AUTO) $(@:auto-%=%) $(if $(RUN),--run "$(RUN)") $(if $(G2_SOURCE),--g2 "$(G2_SOURCE)")
