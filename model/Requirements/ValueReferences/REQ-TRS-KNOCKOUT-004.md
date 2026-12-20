---
type: Requirement
id: REQ-TRS-KNOCKOUT-004
name: "Executable scenarios whose subject reads a probed value judge it, one fresh run per probe"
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

The knockout screen shall judge a probe by the executable scenarios (detector D4) of every TestCase active in the lens whose subject (a state machine, action or composite) reads the probed value (`ADR-SYS-KNOCKOUT-001` rule 4, D4).

## Behavior

- {#reads} **Reads.** A subject reads a value when its lowered form (machine, action program or composite) changes when the value is probed: a feature-parameter placeholder or a design value `{{Elem.attr}}` in a guard, assignment, initial value or duration, or a design value in one of its scenario steps (`REQ-TRS-KNOCKOUT-011`). Only the scenarios of TestCases whose subject reads the value are run again.
- {#noticed} **Noticed.** A probe is noticed when a scenario that passed on the unperturbed lens fails or errors.
- {#baseline} **Red baseline.** Scenarios that fail or error on the unperturbed lens are excluded and listed (`baselineFailing`); the screen goes on.
- {#plants} **Plants.** Each probe is one fresh run. In the CLI, a TestCase whose `plants:` drive a machine subject gets fresh plants for every run (a build with FMI support); where plants cannot be instantiated the scenario is listed as not run and never counts.
- {#lens} **Lens.** On the base model a machine that reads a feature parameter sees placeholder text and cannot run, so D4 for a feature parameter needs `--config`; a design value needs none.
- {#selection} **Selection.** `--detectors constraints,budgets,params,scenarios` selects the detectors; all four by default.

## Documentation

`syscribe help knockout`, the knockout guide.
