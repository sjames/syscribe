---
type: Requirement
id: REQ-TRS-HARNESS-004
name: "owners lists the design elements, requirements and tests a source path serves (CLI and MCP, read-only)"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - mcp
  - agents
---

`syscribe owners <path | directory | path#symbol>… [--json]` shall list, read-only:

1. {#design} the elements whose `implementedBy:` names the path itself, a path inside the queried directory, or a
   directory above it, each with how (`exact`, `inside`, `above`); for `path#symbol`, entries without a symbol or with
   the same symbol, not a different symbol of the same file;
2. {#requirements} the requirements those elements `satisfies:`, with their status, and a requirement whose own
   `implementedBy:` names the path;
3. {#tests} the TestCases that `verifies:` those requirements or design elements, and the TestCases whose
   `sourceFile:` names the path, with what they verify.

Every entry shall be resolved exactly as `W023` and `trace-code` resolve it (`classify_source`, the `trace-code`
containment rule). The queried path may be relative to the working directory or the repository root, absolute, or
`repo:`/`model:`-prefixed; a path outside the repository is a usage error (exit `1`). The MCP tool `owners` shall
return the same data and be annotated read-only. (GH #485, `ADR-SYS-HARNESS-001` decision 5.)
