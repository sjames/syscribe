---
type: Requirement
id: REQ-TRS-RECUR-004
name: "Expiry dates from a user-type date field with expires = true, TestEnvironment.calibrationDue and ResidualRisk.expires shall feed the same agenda"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
  - user-types
---

A `[types.<Name>.fields.<f>]` table of value type `date` **shall** accept `expires` (boolean) and
`lead` (a period); `expires` on a field of any other value type **shall** raise `W770`. The agenda
**shall** list as expiry dates the values of such fields, `TestEnvironment.calibrationDue` and
`ResidualRisk.expires`, with state `expired` after the date and `expiring` within the field's
`lead` (default `[due] within`) before it. An element in a terminal status of its type
(`ADR-SYS-RECUR-001` D5) **shall** be left off the agenda. `calibrationStatus` **shall** stay an
authored field: the result view **shall not** treat a rig as expired because of `calibrationDue`.

**Acceptance criteria:** a `Paperwork` with `expiresOn: 2027-03-14` under `expires = true,
lead = "P6M"` is `expiring` as of 2026-12-23 and `expired` as of 2027-03-15; an `archived` one is
not listed; a TestEnvironment with `calibrationStatus: valid` and `calibrationDue: 2026-01-01`
still has its results counted.
