# Go boundary

Map go.mod, workspaces, replacements, build tags, generated files and cgo without running generators. Identify zero values, nil slices versus empty collections in encoding, typed nil inside interfaces and pointer receiver mutation. Trace shared slice backing arrays across append, multiple returns, wrapped error identity and deferred cleanup order.

In a disposable copy of examples/go-dispatch use `go test main.go main_test.go`, `go build -o original main.go` and `./original < INPUT` with GOPROXY=off and GOTOOLCHAIN=local. Record sequence on acceptance. Sort by timestamp then sequence, never map traversal or goroutine completion. Map membership can reject duplicates without determining public order. Check 1 z then 1 a, an earlier timestamp arriving last and duplicate IDs.

For live time record zone, monotonic versus wall values and serialization. For channels identify who closes, which sends block and how context cancellation reaches every goroutine. Test a canceled receiver with a full buffer and a producer racing shutdown. Retain the dispatcher if leaks or scheduling promises remain unresolved. Only batch order is exercised here. Consult [pinned signatures](../upstream/anomaly/skills/blood/SKILL.md) and [language](../upstream/anomaly/skills/blood/references/language.md). Concurrency mappings are conceptual.
