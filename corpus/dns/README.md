# Already decoded selector values

Extract lines 82–87 of crates/mailops/src/doctor/dns.rs at the clean MailOps revision in contract.json. The std-only Rust adapter passes decoded lines to the unchanged normalized helper used by Observed::selector and writes its return values. Both expect a writable directory. Literal checks include two x values yielding one x and LF. Removing the duplicate filter yields two lines with the same status and empty stdout. Restore the adjacent comparison after sorting. Retain the resolver and all DNS policy in Rust.
