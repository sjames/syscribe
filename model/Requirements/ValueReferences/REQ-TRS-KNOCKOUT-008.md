---
type: Requirement
id: REQ-TRS-KNOCKOUT-008
name: "knockout --record keeps each grade with a hash that makes it stale when what it rests on changes"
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

`knockout --record` shall keep each graded subject in `<model>/.syscribe/knockout.json` (`ADR-SYS-KNOCKOUT-001` rule 8).

## Behavior

- {#entry} **Entry.** Per subject: the lens (`base` or the Configuration id), the grade, the detectors that noticed it, whether a near-ring probe was noticed, the members the hash rests on, the hash, and the time.
- {#hash} **Hash.** BLAKE3 over the sorted `suspect::projection_hash` of the holder (for a feature parameter, its `FeatureDef` and the Configuration), of every element whose check noticed it, and of the machines and TestCases of D4 that read it. An entry whose members no longer hash to it, or one of whose members is gone, is stale and is never used.
- {#retention} **Retention.** A record replaces the earlier one of the same subject, lens and hash; the newest 100 per subject are kept.
- {#unreadable} **Unreadable.** A `knockout.json` that cannot be read or parsed is never overwritten: `--record` exits 1 saying to fix or remove it, and readers report it rather than treating it as empty.
- {#sidecar} **Sidecar.** The file is an evidence sidecar like `mutation.json`; it is never a model file.

## Documentation

`syscribe help knockout`, the knockout guide.
