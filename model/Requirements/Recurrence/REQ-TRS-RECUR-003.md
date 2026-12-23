---
type: Requirement
id: REQ-TRS-RECUR-003
name: "The done date shall come from the latest passing result for a TestCase, a completions: entry for a PlanningItem or user type, and a closed record of the repeats: chain for a ReviewRecord"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
---

The done date of a recurring element **shall** be determined as `ADR-SYS-RECUR-001` D4 states:

- **TestCase**: the calendar date, in the timestamp's own UTC offset, of `finishedAt`, else
  `startedAt`, else the tool-stamped `ingestedOn` date, of its latest result with verdict `pass`;
  the oldest of the per-scenario and per-rig latest passes when it has several scenarios or
  `runsOn:` rigs. The results sidecar **shall** keep the date of the last pass per record key
  when a later non-passing record supersedes it.
- **PlanningItem**: the latest `date` of a `completions:` entry with `outcome: done`
  (entries `{date, outcome?, by?, evidence?, note?}`; `outcome` one of `done`, `skipped`,
  `failed`, default `done`). A malformed entry **shall** raise `E781`. `set <PI> completion.add`
  **shall** append an entry, with `date` defaulting to the local date and `by` filled from `--by`.
- **ReviewRecord**: the latest `reviewDate` of a `closed` record among the record holding
  `recurs:` and the records whose `repeats:` names it. A `repeats:` that resolves to no
  `ReviewRecord` with `recurs:` **shall** raise `E782`.
- **User type**: the `completions:` log, or the declared `date` field named by `doneField`.

**Acceptance criteria:** a TestCase whose records are a pass finished 2026-03-01T23:30:00-05:00
then a fail on 2026-06-01 has done date 2026-03-01 and state `failing`; a `completions:` entry
with `outcome: skipped` does not change the done date; `outcome: maybe` raises one `E781`.
