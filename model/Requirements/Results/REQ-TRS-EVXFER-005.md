---
type: Requirement
id: REQ-TRS-EVXFER-005
name: "results transfer explains, read-only, which records transfer to a Configuration and why the others do not"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-001
tags:
  - results
  - variability
---

`syscribe results transfer --config <C> [--test <TC>] [--json]` shall list every record of another Configuration as a candidate for `C`, each `transferred` (credited, or not credited with the reason) or `refused: <reason>`, and MCP shall offer the same data as a read-only tool.

## Behavior

- The reason of a refusal names the first differing slice member by qualified name (or that the build variables differ), a staged Configuration, the integrity level and the threshold, `transferable: false`, a direct record present, or the verdict that does not transfer.
- The text output states the mode and the integrity limit; with `off` it says that nothing counts.
- `--json` gives `{configuration, mode, thresholds, candidates: [{testCase, scenario, environment, condition, unit, verdict, transferredFrom, direct: false, state, credited, reason, build}]}`.
- An unknown Configuration or TestCase, or no sidecar, exits 1. The command never writes.
- MCP `results_transfer {config, test?}` returns the same JSON, read-only.

## Documentation

The `results` help page, `help --search transfer`, the tasks recipes, the agent guide, the MCP help.
