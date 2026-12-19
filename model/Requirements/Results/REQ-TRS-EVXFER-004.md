---
type: Requirement
id: REQ-TRS-EVXFER-004
name: "Every reader marks a verdict that rests on transferred evidence with its source Configuration"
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

A transferred verdict shall never be shown as a direct one.

## Behavior

- **`trace`** (and `testplan`, `requirement-coverage --config`): `TC-X [pass, transferred from CONF-A]`; a pass shown without credit reads `TC-X [unknown, transferred pass from CONF-A not credited: <reason>]`. `testplan` adds the note per Configuration, and `requirement-coverage` lists the recorded verdicts that rest on transfer under each requirement (`recorded  TC-X [pass, transferred from CONF-A]`).
- **`matrix`**: a cell passing only on transferred evidence is the distinct state `passing*` (`✓*`), counted as covered, with a footnote naming the sources. `--json` adds, with transfer on, `verdicts.<CONF>: {direct, transferredFrom}` on every evidenced cell.
- **`results failures`**: a transferred failure is listed as `<test> @ CONF-B (transferred from CONF-A)`, under the `--config` lens and, with transfer on, for every Configuration without one.
- **`show <TestCase>`**: with transfer on, the verdict per Configuration, a transferred one marked; and `transferable` when set.
- **`W615`** names a transferred failing or missing member with the same suffix.
- **JSON**: `transferredFrom` and `direct: false` on every transferred row (`results transfer --json`, `matrix --json`, `testplan --json`, `requirement-coverage --json`).

## Documentation

The `trace`, `matrix`, `results` and `testplan` help pages, the evidence-transfer guide.
