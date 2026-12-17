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

A derived Sequence diagram shall show the time limits the behaviour declares on an `AcceptAction` or an operation call (GH #365, item 4; PI-SEQ-365#Q2).

## Behavior

- An `AcceptAction` with a participant (`via:`) and an `after:` duration is the usual message, its label followed by the timing constraint `{timeout <after>}`.
- An `AcceptAction` with no `via:` that waits for time only (`after:`, or a `trigger:` of kind `timeOut` or `at`) is a self-message on the subject's lifeline labelled `<name>(after <duration>)` or `<name>(at <instant>)`.
- A `SendAction`/`PerformAction` that names an `operation:` may carry `timeout: <duration>`, written as an `AcceptAction`'s `after:` is. The call's message label is followed by `{timeout <duration>}`; its return is unchanged.
- A `timeout:` that is not a non-negative duration (it does not evaluate, or is not a time) is `E887`, as a malformed `after:` is; an expression over names is accepted and not evaluated. It is checked on every `ActionDef`, executable or not.
- `timeout:` on a sub-action with no `operation:` is ignored and raises `W938`.
- The action executor does not honour `timeout:` yet; it is documentation of the call's time limit.
- A diagram with no `after:`, no `timeout:` and no time-only accept is unchanged.
