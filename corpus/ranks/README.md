# Wait and latency ranks

Extract lines 233–241 (including indentation) of src/ice.rs at the clean Bloodwork revision in contract.json. The std-only Rust adapter invokes schedule's unchanged nested ranks helper on decoded samples. No scheduler runs. Nine zeros and a one put P95 and P99 at position ten. Changing 95 to 90 chooses zero for the second line. Restore 95. The seeded row uses eight iterations of x = (5x + 1) mod 32 from 17, emitting after each step. Sorted by hand, positions 4 and 8 hold 15 and 29. The original scheduler and all tracing remain in Rust.
