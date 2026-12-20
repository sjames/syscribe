---
type: Requirement
id: REQ-TRS-VARVAL-005
name: "Readers show which value of an entry applies in which product"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

`show`, `export`, the generator request, MCP `get_element` and `diff` shall show, for a gated or
bound entry, the value each product sees (`ADR-SYS-VARVAL-001` rule 5).

1. {#show} **`show`.** The features table has `Value` and `When` columns; a bound value is shown with
   its placeholder. `show --config <C>` shows the projected entries and states that `contentHash` is
   the base file's.
2. {#export} **`export`.** Without `--config` the entries are written as authored. With `--config`,
   and in the generator request, they are projected and substituted.
3. {#mcp} **MCP.** `get_element` accepts an optional `config`; with it, the frontmatter and
   `docRendered` are the projected ones. Without it, `docRendered` leaves a variant-dependent
   reference as written.
4. {#diff} **`diff`.** `diff --config A --config B` lists an entry present in both products whose
   `value:`, `unit:`, `type:` or `typedBy:` differs under "Inline usages and connections that
   differ", as `~ features:maxV: 253 V -> 132 V` (`changed` in `--json`, additive).
