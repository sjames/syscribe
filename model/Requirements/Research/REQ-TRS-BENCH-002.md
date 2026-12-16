---
type: Requirement
id: REQ-TRS-BENCH-002
name: "Benchmark tasks shall be task folders with a description and a valid reference model, the project's own and EPL-2.0 ports kept apart"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BENCH-001]
breakdownAdr: ADR-SYS-BENCH-001
tags:
  - research
  - benchmark
---

The repository **shall** hold two task sets: `bench/tasks/` (written for the project) and
`bench/tasks-epl/` (ported from `Systems-Modeling/SysML-v2-Release`, with its own `LICENSE`
naming EPL-2.0 and a `NOTICE`).

Each task **shall** be a directory holding:

- a `task.md` whose frontmatter has `id` (`BENCH-<NNN>` for the project's own tasks, `BENCH-EPL-<NNN>` for the ports), `domain`, `difficulty` (an integer from 1 to 5) and `constructs` (a non-empty list of Syscribe type names), and, for a port, `source` (the upstream file path). Its body **shall** be a non-empty natural-language description that names every stable id the reference model uses.
- a `natural.md`, a second description of the same reference in the style of a requirements
  brief: no backticks and no modelling vocabulary (part definition, port, attribute, typed by,
  specialization, subsets, redefines, satisfies, verifies, allocation, package, state machine,
  action definition, Syscribe, SysML, YAML, frontmatter), names written as ordinary words, and
  every stable id of the reference verbatim;
- a `reference/` model directory on which `syscribe validate` reports no error.

**Acceptance criteria:** the set of the project's own tasks has at least 12 tasks covering at
least 6 domains, and the set of ports has at least 5. A check over every task folder finds every
field present and well formed, and every stable id of the reference named in the description.
Every `natural.md` has no backtick and none of the listed terms, and names every stable id of
its reference. `syscribe -m <task>/reference validate` exits 0 with no error for every task.
