---
type: Requirement
id: REQ-TRS-REQLINT-005
name: "A requirement records a judged lint finding as a waiver with a reason, and a project may reserve waivers to people"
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

A native `Requirement` shall accept `lintWaivers:` entries `{code, reason, match?, item?, by?}` that suppress the findings they cover, report a malformed or stale waiver as `W119`, and with `[reqLint] human_waivers = true` refuse an agent's write of a waiver (`ADR-SYS-REQLINT-001` D5, owner decision 5).

## Behavior

1. {#cover} **Cover.** A waiver covers a finding of its `code`; `match` limits it to findings whose matched text contains the phrase (case-insensitive) and `item` to one item by anchor or number.
2. {#stale} **Stale.** A waiver that covers no finding while its rule is enabled is `W119`; so is an entry that is not a mapping, has an unknown key, no code, a code outside `W110`–`W118`, or no reason.
3. {#editorial} **Editorial.** `lintWaivers` is excluded from the suspect projection: adding a waiver never raises `W090`.
4. {#set} **Set.** `set <REQ> lintWaiver.add code=… reason=… [match=…] [item=…]` appends an entry, filling `by` from `--by`, and refuses a non-Requirement, an unknown code or an empty reason.
5. {#human} **Human waivers.** With `human_waivers = true` the CLI content guard (an agent is `--by` without `--as-human`) and the MCP write guard refuse a write that adds or changes a waiver entry; removing one is allowed.
