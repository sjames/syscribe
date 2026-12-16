---
type: ADR
id: ADR-ISC-001
name: Fixed all-red interval with receiver-based preemption
status: accepted
---

## Context

Conflicting greens must be excluded by design, including during preemption.

## Decision

Insert a fixed 2 s all-red interval at every phase change and detect emergency vehicles with a 500 m receiver.

## Consequences

The derived requirements are allocated to the parts named in the decision.
