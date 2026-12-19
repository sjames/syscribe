---
type: Requirement
id: REQ-TRS-REQLINT-006
name: "A requirement declares its EARS pattern and the lint reports obligation sentences of another class"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-REQLINT-001]
breakdownAdr: ADR-SYS-REQLINT-001
tags:
  - requirements
  - requirement-lint
---

A native `Requirement` shall accept `earsPattern:` (`ubiquitous`, `event`, `state`, `unwanted`, `optional`, `complex`), report a malformed value as `E132`, and report as `W118` each obligation sentence whose EARS class differs; `req-lint --ears` shall print the class of every obligation sentence (`ADR-SYS-REQLINT-001` D4).

## Behavior

1. {#classes} **Classes.** `While …, … shall` is state, `When …, … shall` event, `If …, then … shall` unwanted, `Where …, … shall` optional, two or more of these complex, `The X shall` with no leading clause ubiquitous; anything else is unclassified.
2. {#optional} **Optional.** Without `earsPattern:` no sentence is judged against a pattern.
3. {#e132} **Always checked.** `E132` is raised by `validate` with or without `[reqLint]`.
