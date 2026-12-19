---
type: Requirement
id: REQ-TRS-KNOCKOUT-003
name: "Constraints, budgets and parameter constraints judge each probe; mentions, build exports and literal copies are recorded as indicators"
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

Each probe shall be judged by the in-process detectors, each evaluated first on the unperturbed lens and then on the probe, and the indicators shall be recorded without ever counting as noticing (`ADR-SYS-KNOCKOUT-001` rule 4).

## Behavior

- {#d1} **D1 constraints.** Every result of `constraints::check_all` over the lens's attribute environment, the Configuration's parameters (on the base model, each parameter's fixed value, else its default). A check notices a probe when its status moves between `pass` and `fail`/`error`, in either direction. A check `unresolved` on the unperturbed lens cannot notice anything.
- {#d2} **D2 budgets.** Each memory and CPU roll-up row's over-limit state and each `budgetChecks:` outcome; a move to or from `no data` is not a flip.
- {#d3} **D3 parameter constraints.** Each `parameterConstraints:` entry that applies to the lens's Configuration, `satisfied` against `violated`; `undetermined` is not a flip. Without a Configuration there is no D3.
- {#propagation} **Propagation.** A detector that the probe reaches through a derived parameter, a calculation or a sibling budget notices it; the report names the detector, not the path.
- {#i1} **I1 mentions.** The elements whose body renders the subject as `{{X.y}}`, with their type.
- {#i2} **I2 export.** Under a Configuration, a probe that changes the resolved build-variable set (`build_config::resolve`).
- {#i3} **I3 unwired literal copies.** A numeric literal equal to the subject's value (same matching as `W095`: `value_refs::same`, never `is_noise` values) in the expressions of a state machine or action, in a TestCase's scenario steps, or in a constraint expression of an element the holder links to. Every state machine and action in the lens, and every non-retired TestCase's `gherkin`/`feature` steps, are searched, so a machine that states the number with no link to the holder is still found; constraint expressions only on the elements the holder links to. The machine is searched as its serialized frontmatter. An indicator never changes the grade.

## Documentation

`syscribe help knockout`, the knockout guide.
