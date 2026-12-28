# Port one executable boundary

Trace one input through parsing, the extracted helper and the output adapter. Write down observable status, both streams, file presence and contents before coding. Choose a boundary that leaves external services and unrelated callers alone. Make an explicit decision about precision, malformed fields, ordering and empty data.

Work in a fresh package. Test the pure rule first. Compare complete executions on identical inputs in separate directories. Preserve raw observations, including failures. Explain a disagreement before editing the target. Check a manually derived case even when both programs agree. Report exclusions and unresolved checks, and retain the original as a rollback path.
