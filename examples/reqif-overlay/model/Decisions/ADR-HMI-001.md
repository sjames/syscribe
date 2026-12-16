---
type: ADR
id: ADR-HMI-001
name: "Start-up time is met by the display controller software"
status: accepted
---

## Context

The OEM specifies the start-up time of the cluster; the stakeholder need is that
the driver sees the speed at once.

## Decision

The OEM start-up requirement is derived from the stakeholder need and allocated to
the display controller software.

## Consequences

The display controller boot path is measured on the bench.
