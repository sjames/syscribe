---
type: Requirement
id: REQ-TRS-REQLINT-003
name: "The two-obligation and undefined-acronym rules are opt-in, and the [reqLint] table configures the rule set"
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

The rules `W114` (two or more `shall` in one sentence) and `W116` (an undefined acronym) shall be off unless enabled, and the `[reqLint]` table of `.syscribe.toml` shall configure which rules run (`ADR-SYS-REQLINT-001` D1, D2 and D5, owner decisions 1 and 6).

## Behavior

1. {#w114} **`W114`.** A `shall` after `otherwise`, `else`, `when absent` or `if not` is not counted; the finding sits on the second counted `shall`.
2. {#w116} **`W116`.** A token of two or more capitals (an optional trailing `s`) that no glossary Term defines and the requirement does not expand (`Long Form (ACR)` or `ACR (Long Form)`); a known unit right after a number is not an acronym; one finding per acronym per requirement. There is no built-in acronym list (owner decision 6).
3. {#table} **Table.** `[reqLint]` (or `[req_lint]`) accepts `validate`, `enable`, `disable` (a table of code to reason), `extra_vague_words`, `extra_escape_phrases`, `imported` and `human_waivers`, in camelCase or snake_case. The rule set is the default rules plus `enable`, minus `disable`.
4. {#w119-config} **Malformed.** An unknown key, an unknown code, a `disable` that is a bare list or has an empty reason is `W119` against `.syscribe.toml`, and `req-lint` exits 1.
