---
type: Requirement
id: REQ-TRS-SEQ-005
name: "An accept with a timeout shows it as a timing constraint; a timer is a self-message"
status: draft
reqDomain: software
reqClass: system
tags:
  - diagram
  - sequence
---

A derived Sequence diagram shall show the time limits the behaviour declares on an `AcceptAction` (GH #365, item 4).

## Behavior

- An `AcceptAction` with a participant (`via:`) and an `after:` duration is the usual message, its label followed by the timing constraint `{timeout <after>}`.
- An `AcceptAction` with no `via:` that waits for time only (`after:`, or a `trigger:` of kind `timeOut` or `at`) is a self-message on the subject's lifeline labelled `<name>(after <duration>)` or `<name>(at <instant>)`.
- A diagram with no `after:` and no time-only accept is unchanged.
