---
type: Requirement
id: REQ-TRS-VARVAL-002
name: "An appliesWhen gate on a features entry is checked and discoverable"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

An `appliesWhen:` on an inline `features:` entry shall be checked and shown with the rules that
apply to an element's `appliesWhen:` (`ADR-SYS-VARVAL-001` rule 2).

1. {#semantics} **Semantics.** The entry is in a projection only where its own condition and the
   owning element's effective condition both hold; a nested entry also needs every gated ancestor
   entry. A feature a staged Configuration leaves open keeps the entry, as for elements (GH #448,
   unchanged).
2. {#check} **Check.** An operand that names no `FeatureDef`, or a malformed expression, is `E209`
   on the owner's file, naming the entry by its path (`outer.inner`; a connection-list entry as
   `connections[0]`). `E228` does not apply to entries.
3. {#discover} **Discovery.** `feature <F>` lists `Elem.entry` under Gates for every entry whose
   condition names `F` or a feature beneath it; `list --feature <F>` includes the owners.
4. {#docs} **Documentation.** Spec §9.10 describes entry gates; the §12.13 statement that `--config`
   does not project inline features is corrected.
