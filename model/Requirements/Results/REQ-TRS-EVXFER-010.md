---
type: Requirement
id: REQ-TRS-EVXFER-010
name: "A global ingest into a product-line model prints a notice that suggests --config, and MCP ingest_results accepts a configuration"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-002
tags:
  - results
  - variability
  - mcp
---

`ingest-results` without `--config`, in a model with two or more complete Configurations, shall print one notice line on stderr. The notice gives the number of matched TestCases whose verification slice varies between those Configurations and suggests `--config`. Exit status, stdout and the written sidecar shall be unchanged.

## Behavior

- **No finding.** The notice is not a validation finding and is printed whatever the transfer mode.
- **MCP.** `ingest_results` gains an optional `config` argument with the meaning of `--config` (resolved to a `Configuration`, else a tool error and nothing written). Its result carries the same text as `notice` when the notice applies.
- **Web UI.** Nothing new: the UI shows no verdicts, and the warning of `REQ-TRS-EVXFER-009` reaches `/api/validation` like every finding.
