---
type: Requirement
id: REQ-TRS-EVXFER-011
name: "results attach moves global evidence of named TestCases into one Configuration's section, stamping its slice and refusing stale records"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-002
tags:
  - results
  - variability
  - cli
---

`results attach --config <CONF> [--test <TC>]... [--dry-run]` shall move the global evidence of the named TestCases (all with global evidence when `--test` is omitted) into `by_config[<CONF>]` as if it had been ingested with `--config <CONF>`, and shall remove it from the global sections.

## Behavior

- **Slice.** Each moved record is stamped with its slice in `<CONF>`, as `REQ-TRS-EVXFER-002` stamps an ingest.
- **Refusals.** A record that `W091` reports stale, or whose TestCase is not in `<CONF>`'s projection, is refused and listed. If anything is refused, nothing is written unless `--skip-refused` is given.
- **Function-level and session-log evidence.** These move with their TestCase's functions and scenarios. A function that another TestCase not being moved also names is refused, so no other TestCase loses evidence.
- **Guarded write.** The write goes through `fsio`. `--dry-run` lists what would move and what is refused, and `--json` gives the same.
- **Re-ingest.** The help also names the alternative: re-ingest the report (`records_meta.source`) with `--config`.
