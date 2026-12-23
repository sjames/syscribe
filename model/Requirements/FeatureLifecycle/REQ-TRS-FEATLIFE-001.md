---
type: Requirement
id: REQ-TRS-FEATLIFE-001
name: "A FeatureDef and a featureTree entry take an optional status of proposed, active, deprecated or retired"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

Syscribe shall accept an optional `status:` on a `FeatureDef` and on a `featureTree:` entry with one of the values `proposed`, `active`, `deprecated` or `retired`, and shall read an absent `status:` as `active` (`ADR-SYS-FEATLIFE-001` decision 1).

1. {#vocab} **Vocabulary.** Any other value is `E007`, naming the four values.
2. {#tree} **Single-file form.** A `featureTree:` entry's `status:` is carried to the `FeatureDef` the walker synthesizes from it, with the same meaning as on a `FeatureDef` file.
3. {#own} **Own state.** The status of a feature is not inherited by its children.

**Acceptance criteria:**
- A `FeatureDef` with `status: deprecated` validates with no finding about the field; `status: obsolete` is `E007`.
- A `featureTree:` entry with `status: retired` and a `FeatureDef` file with the same status are treated alike by `validate` and `feature-check --deep`.
- Every model in the repository validates with the same findings before and after the change.
