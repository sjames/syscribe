---
type: Requirement
id: REQ-TRS-KNOCKOUT-010
name: "refs, trace and requirement-coverage show knockout grades without changing a verdict, and MCP exposes a read-only knockout tool"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-KNOCKOUT-001]
breakdownAdr: ADR-SYS-KNOCKOUT-001
tags:
  - verification
  - value-references
---

The readers shall show knockout grades, and no coverage verdict shall change because of them (`ADR-SYS-KNOCKOUT-001` rule 6, owner decision 6).

## Behavior

- {#refs} **`refs <Elem>.<attr>`.** A *Knockout* line with the recorded grade, lens, detectors and time when a fresh record exists (`knockout` in `--json`); none otherwise.
- {#trace} **`trace <REQ>`.** A *Knockout grades* section for each value the requirement or a TestCase verifying it cites as `{{X.y}}` (design values and feature parameters): its grade on the lens, from the cheap checks merged with a fresh record as for `W333`, and the source (`checks` or `record`).
- {#requirement-coverage} **`requirement-coverage`.** The same grades per requirement (`knockout` in `--json`, a `knockout` line in the text), next to and never changing the verdict.
- {#mcp} **MCP `knockout`.** A read-only tool with the CLI's arguments except `--record` (`subjects`, `under`, `config`, `all_configs`, `detectors`, `findings`, `rings`, `slack`), returning the `--json` document. It is bounded by a subject cap (`max_subjects`, default 200) and a time budget (`timeout_s`, default 60): subjects beyond either are `not-screened` with the reason and the result says it was truncated.

## Documentation

`help refs`, `help trace`, `help requirement-coverage`, `help mcp`, the knockout guide.
