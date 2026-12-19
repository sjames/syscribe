---
type: Requirement
id: REQ-TRS-KNOCKOUT-005
name: "On request, a change in the validation findings judges a probe, excluding the codes that react to any edit"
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

With `knockout --findings`, the validation findings of the perturbed lens shall be compared with those of the unperturbed lens (detector D5), through the incremental `Revalidator` with the holder's file text overlaid (`ADR-SYS-KNOCKOUT-001` rule 4, D5).

## Behavior

- {#compare} **Compare.** A finding (code, file, message) present in one finding set and not the other notices the probe.
- {#excluded} **Excluded codes.** Codes that react to any edit of content never count: `W090`, `W091`, `W096`, `W520`, `E520`, `W324`, `W095`, `E331` and `W333` itself. The list is one constant and is printed with `--findings`.
- {#opt-in} **Opt-in.** D5 runs only with `--findings`; it is never part of `validate`'s cheap checks or of the MCP tool's defaults.
- {#overlay} **Overlay.** The overlaid text is the holder's file with the one scalar replaced; the file on disk is never written.

## Documentation

`syscribe help knockout`, the knockout guide.
