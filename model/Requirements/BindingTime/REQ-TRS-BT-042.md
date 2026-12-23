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
2. {#value} **Value.** The substituted value with the source and stage the resolved contract records for the parameter; through `drives:` or `bindTo:`, the driver's.
3. {#open} **Open.** True when the presence is `undecided`, when a gate feature that is `open` in the contract can still change the presence (the gate evaluated with every open feature unknown is unknown), or when the entry is not absent and the parameter its value is bound to is `open`.
4. {#nofield} **No field.** `bindingTime:`/`latestBindingTime:` on an entry stay `W047`; the hint names the derivation, `show --config` and `refs`. The same fields written at the top level of an `Attribute` or `AttributeDef` element are `W047` with the same hint: only a `FeatureDef` and its parameters declare a binding time (`ADR-SYS-BT-001` rule 3).
5. {#dependson} **Dependencies.** Each binding lists what it depends on: the bound parameter and every feature its effective gate names, each with its declared window, its state and whether it is open.

**Acceptance criteria:**
- In `examples/staged-configuration` extended with an entry bound to `Propulsion.maxCurrentA`, the entry is open at the `compile` Configuration (value from `default`), closed at the `load` Configuration that binds it (source `own`, stage `load`) and at the `runtime` Configuration (inherited); an entry bound to a parameter a `runtime` Configuration sets is open there (an initial value).
- An entry gated by an undecided feature is `undecided` at the earlier stage and `present` once a later stage selects the feature.
- An entry gated `A or B` is `present`, and not open, in a Configuration that selects and closes `A` while `B` is undecided.
- An entry that is neither gated nor bound has no binding.
- `bindingTime:` on an `Attribute` and `latestBindingTime:` on an `AttributeDef` are each `W047` naming the derivation, `show --config` and `refs`; a `FeatureDef`'s `bindingTime:` is not.
