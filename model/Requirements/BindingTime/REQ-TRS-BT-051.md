---
type: Requirement
id: REQ-TRS-BT-051
name: "A guard carries its rule as a normalised expression tree over the open items only"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-GEN-003
tags:
  - variability
  - binding-time
  - generators
---

Each guard of the contract shall carry its rule in `expr` as a JSON tree built only from the node kinds of `ADR-SYS-GEN-003` decision 3 (`feature`, `param`, `lit`, `not`, `and`, `or`, `implies`, `count`, `cmp`, `arith`, `neg`), published in the `generator-request` schema.

1. {#closed} **Closed items.** Every feature and parameter that is closed at the contract's stage is replaced by its decided value and the tree is simplified, so the tree names open items only.
2. {#applies} **Applicability.** A rule's `appliesWhen:` is part of the tree as the antecedent of an `implies` node.
3. {#derived} **Derived parameters.** A derived parameter is replaced by its expression.
4. {#units} **Units.** A numeric literal is expressed in the declared unit of the parameter it is compared with.
5. {#null} **Not expressible.** A rule containing a calculation call or a construct outside the node kinds has `expr: null` and a `reason` naming the construct.

**Acceptance criteria:**
- The guard `PC-UAV-GEOFENCE-RATE` at `CONF-UAV-DEPLOY-001` is `implies(feature FEAT-UAV-GEOFENCE, cmp >= (param FEAT-UAV-TELEM.rateHz, lit 5))`.
- A constraint `a.x + b.y <= 100` with `a.x` bound to 40 at the contract's stage yields a tree that names `b.y` and the literal 60, and no `a.x`.
- A constraint written with a literal in `km` compared with a parameter declared in `m` yields the literal in `m`.
- The request validates against `syscribe schema generator-request`.
