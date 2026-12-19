---
type: Requirement
id: REQ-TRS-REQLINT-007
name: "validate raises the lint findings only when the project enables it, past draft, as warnings"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-REQLINT-001]
breakdownAdr: ADR-SYS-REQLINT-001
tags:
  - requirements
  - requirement-lint
---

`validate` shall raise `W110`–`W118` only with `[reqLint] validate = true`, only for native requirements whose status is `review`, `approved`, `implemented` or `verified`, and only as warnings; `req-lint` shall check every status (`ADR-SYS-REQLINT-001` D2 and D6, owner decisions 8 and 9).

## Behavior

1. {#off} **Off by default.** Without `[reqLint] validate = true`, `validate` raises no `W110`–`W118` finding.
2. {#draft} **Drafts.** A `draft` requirement is never reported by `validate`; `req-lint` reports it.
3. {#imported} **Imported.** A requirement of an `importedFrom:` package is reported by `validate` only with `[reqLint] imported = true`.
4. {#message} **Message.** A finding names the requirement, the line and the sentence.
5. {#gate} **Gate.** The codes are warnings, so `validate --deny <code>` makes one a gate.
