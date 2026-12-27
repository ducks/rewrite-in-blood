# The Order Desk

The desk pipes one UTF-8 batch up to 4096 bytes. Split LF, strip only ASCII space, tab and CR at each edge (including CRLF). Ignore empty results. Preserve internal bytes, case and Unicode sequences. COUNT each distinct name and emit descending counts, FIRST occurrence breaks ties. Format decimal count, TAB, product, LF including final line. Empty batch emits nothing. Example vanilla then chocolate once each keeps that order.

INVALID malformed input including invalid UTF-8 or over 4096 bytes gives status 2, empty stdout and exactly invalid plus LF on stderr. Success gives status 0 and empty stderr. Fresh batch per process, no files, network, wall clock or external dependencies beyond runtime and std. No intentional deviations. Limit to working pipes and bounded input, exclude resource exhaustion. Roll back by continuing to invoke the original. Acceptance is the example run and saved verification in README.md.
