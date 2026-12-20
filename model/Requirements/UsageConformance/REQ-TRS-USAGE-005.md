---
type: Requirement
id: REQ-TRS-USAGE-005
name: "The number of values a feature is given lies within its effective multiplicity"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - format
---

The number of values in a feature's `value:` shall lie within the feature's effective
multiplicity (`ADR-SYS-USAGE-001` rule 4).

1. {#effective} **Effective multiplicity.** The effective multiplicity is the feature's own
   `multiplicity:`. Without one, it is that of the feature it redefines or subsets. Without either,
   it is the SysML v2 §7.6.3 default: `1..1` for an attribute, item, part or port usage owned by a
   definition or usage, otherwise `0..*`.
2. {#count} **Count.** A scalar is one value and a list is as many values as it has entries. A
   count outside the multiplicity is error `E686`, naming the count and the multiplicity.
3. {#named} **Named bounds.** A multiplicity with a named bound is not compared.
