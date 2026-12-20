---
type: Requirement
id: REQ-TRS-VARVAL-001
name: "A value that differs between products is stated without repeating its element"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - variability
---

When one value of an element differs between products, the model shall state that value once per
product, or once in total, inside the one element, and shall report the products in which the
statement is ambiguous (GH #601, `ADR-SYS-VARVAL-001`).

## Behavior

1. {#gated} **Gated alternatives.** Same-name `features:` entries gated by `appliesWhen:` give a
   value per feature selection (`REQ-TRS-VARVAL-002`), checked for clashes (`REQ-TRS-VARVAL-003`).
2. {#bound} **Bound values.** A `value:` that is a feature-parameter placeholder gives the value
   per Configuration binding (`REQ-TRS-VARVAL-004`).
3. {#readers} **Readers.** Every reader, projected or not, shows which value applies where
   (`REQ-TRS-VARVAL-005`, `-006`, `-007`, `-008`).
4. {#compat} **Compatibility.** A model valid today stays valid, except for an `appliesWhen:` on an
   entry that does not resolve (`E209`); a plain duplicate entry name is a warning only.

## Documentation

Spec §9.10, the variability and value-reference guides, `syscribe help appliesWhen`, the authoring
prompt, `syscribe explain E209`/`E252`/`W252`/`W253`/`E254`.
