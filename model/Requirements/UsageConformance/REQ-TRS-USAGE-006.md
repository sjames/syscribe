---
type: Requirement
id: REQ-TRS-USAGE-006
name: "A range or pattern on a features entry narrows that feature's type"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - data-types
---

A `range:` or `pattern:` on a `features:` entry shall constrain that feature like an anonymous
specialising `AttributeDef` (`ADR-SYS-USAGE-001` rule 5).

1. {#value} **Value.** The entry's value, and the value of every entry that redefines it, is
   checked against them (`E682`).
2. {#narrow} **Narrowing.** They must lie within the effective type's own range and pattern, and
   within those of the feature the entry redefines (`E683`).
3. {#syntax} **Syntax.** A malformed range or pattern is `E680`.
4. {#exempt} **Exempt owners.** Entries of a `MetadataDef`, `FeatureDef` or `FeatureModel` keep
   their present meaning.
