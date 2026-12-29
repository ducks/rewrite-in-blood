# Roadmap

Blood Typing covers offline assessment, agent routing and plans. Blood Transfusion adds the three reference batches, saved comparisons and regression repair.

[Donor Compatibility](docs/donors.md) adds three extracted Rust components, exact file and stream comparisons, independent checks, property lookups, bounded tie reduction and frozen-source compiler rechecks. The next useful observation is a controlled run with a second distinct local Blood version. Keep both sets of captures.

BW-006 has a file proposal and four simulated conditions. A downstream importer and isolated live study remain unverified. The earlier [context comparison](integrations/bloodwork/README.md) is separate.

[Crossmatching](docs/crossmatching.md) adds offline syntax analysis, bounded graphs and first-slice drafts. Recheck caller requirements after a change. Keep dynamic dispatch and configuration variants open until a reviewer supplies evidence.

[Universal Donor](docs/bridge.md) exercises local caller selection, verification and rollback with the lease queue. Native and Wasm adapters are isolated probes.

For Autotransfusion, investigate `donor::run::verdict`. Check reachability at each caller, independent evidence classifications, failure handling and cost before considering any live integration. Keep verification and evidence I/O in Rust.

## Autotransfusion

The [shared-context experiment](experiments/autotransfusion/README.md) reached G2. Keep the original Rust tool in service. The next useful experiment is a second author working from the same G1 handoff under independent isolation. Extend evidence freshness and multi-case contracts before considering wider use. Stop the chain at G2.
