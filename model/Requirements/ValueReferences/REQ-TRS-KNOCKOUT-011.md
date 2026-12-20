---
type: Requirement
id: REQ-TRS-KNOCKOUT-011
name: "The scenario detector kills design values that machines and scenario steps read"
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

The knockout screen's scenario detector (D4, `REQ-TRS-KNOCKOUT-004`) shall judge a design value `{{Elem.attr}}` that an executable machine or an executable scenario step reads (`REQ-TRS-ATTRREF-006`), the follow-up of `ADR-SYS-KNOCKOUT-001` owner decision 5.

## Behavior

- {#machine} **Machine readers.** A subject reads a design value when its lowered form changes under a probe of the value. A near probe that makes a passing scenario fail or error kills the value with the detector kind `scenario`.
- {#steps} **Step readers.** A subject also reads a value when a step of one of its TestCases' scenarios reads it: the subject is re-run when its lowered form or its substituted scenario steps change under a probe.
- {#lens} **Lens.** A design value needs no `--config`: the base model runs the machine with the attribute's written value. Under `--config` the projected value is probed.
- {#literal} **Hard-coded copy.** A machine that writes the number instead of the reference is not a reader; its scenarios are not re-run for the value and the literal stays an unwired copy (I3).

## Documentation

`syscribe help knockout`, the knockout guide.
