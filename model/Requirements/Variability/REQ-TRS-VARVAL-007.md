---
type: Requirement
id: REQ-TRS-VARVAL-007
name: "Knockout screens each alternative and probes a bound value through its parameter"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

The knockout screen shall probe the entry it reports, and shall screen each alternative of a group
(`ADR-SYS-VARVAL-001` rule 7).

1. {#slot} **Slot.** A design value is addressed by the index path of its entry, so the in-memory
   probe, the projected view and D5's file overlay change the same entry.
2. {#alternatives} **Alternatives.** On the base lens each entry of an alternative group is a
   subject, keyed `Elem.attr[when <condition>]`; under `--config` the projected entry is the subject.
3. {#bound} **Bound.** A bound value is reported as `bound to <Feature>.<param>`, not screened; the
   parameter's subject is probed and D1–D4 read the substituted value.
