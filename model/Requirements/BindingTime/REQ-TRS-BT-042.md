---
type: Requirement
id: REQ-TRS-BT-042
name: "A features entry takes its binding time from the parameter it is bound to and the features that gate it"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-002
tags:
  - variability
  - binding-time
---

For a `features:` entry, an inline connection entry, an `Attribute` and an `AttributeDef`, Syscribe shall derive in each Configuration whether the entry is present and whether its value is decided, from the parameter its `value:`/`default:` is bound to and the features its effective gate names (`ADR-SYS-BT-002` decisions 1 and 2), and shall accept no binding-time field on the entry.

1. {#presence} **Presence.** `present`, `absent` or `undecided`: the effective gate evaluated three-valued with the Configuration's undecided features unknown, as the clash check does.
2. {#value} **Value.** The substituted value with the source and stage the resolved contract records for the parameter; through `bindTo:`, the source parameter's.
3. {#open} **Open.** True when the presence is `undecided` or an item it depends on is `open` in the contract.
4. {#nofield} **No field.** `bindingTime:`/`latestBindingTime:` on an entry stay `W047`; the hint names the derivation and `show --config`.

**Acceptance criteria:**
- In `examples/staged-configuration` extended with an entry bound to `Propulsion.maxCurrentA`, the entry is open at the `compile` Configuration (value from `default`) and closed at the `load` Configuration (value inherited).
- An entry gated by an undecided feature is `undecided` at the earlier stage and `present` once a later stage selects the feature.
- An entry gated `A or B` is `present` in a Configuration that selects `A` while `B` is undecided.
