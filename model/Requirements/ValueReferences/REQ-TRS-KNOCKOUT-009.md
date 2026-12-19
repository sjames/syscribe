---
type: Requirement
id: REQ-TRS-KNOCKOUT-009
name: "W333 flags a cited or bound value that no in-process check notices, opt-in and --deny-gateable"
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

With `[references] knockout = true` in `.syscribe.toml`, `validate` shall raise warning `W333` for a claimed design value that is `unnoticed` or `mentioned-only` (`ADR-SYS-KNOCKOUT-001` rule 7, owner decisions 2, 3, 4 and 7).

## Behavior

- {#claimed} **Claimed values.** A design value cited as `{{X.y}}` by a non-draft Requirement or TestCase, or a feature parameter bound by a non-draft Configuration's `parameterBindings`. The holder must not be draft. No new field.
- {#cheap} **What validate computes.** The cheap in-process checks only (D1–D3 and the indicators): design values on the lens being validated, feature parameters on the Configuration that binds them. Scenario kills come from a fresh `knockout --record` entry for the same subject and lens (`REQ-TRS-KNOCKOUT-008`): a fresh `killed` (or, unless `knockout_ring = "near"`, `loose`) record clears the warning. CI runs `knockout --record`, then `validate --deny W333`.
- {#exported} **Exported.** A value that reaches the build as a build variable counts as checked (owner decision 3): `exported` never raises `W333`, nor does `loose` unless `knockout_ring = "near"`.
- {#message} **Message.** The finding is on the holder's file (for a feature parameter, the Configuration's), and names the subject, the lens, the grade, the mentions and any unwired literal copy (I3), so the fix is visible: wire the copy to the value, or add a check.
- {#projected} **Projected validation.** `validate --config C` (and each Configuration of `--all-configs`) reports the design values of that lens and the parameters C binds.
- {#dormant} **Dormant.** Without the key nothing is computed and no finding changes.

## Documentation

Both validation catalogues (`prompts/spec/validation.md`, `docs/validation/rules.md` with an anchor), `syscribe explain W333`, `help knockout`, the knockout guide, the agent guide when the key is on.
