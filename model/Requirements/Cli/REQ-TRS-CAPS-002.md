---
type: Requirement
id: REQ-TRS-CAPS-002
name: "capabilities lists the model-format capabilities the binary reads, from one registry"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CAPS-001]
breakdownAdr: ADR-SYS-CAPS-001
tags:
  - cli
  - contract
---

`syscribe capabilities --json` shall carry a `modelFormat` object with one entry per model-format
capability the binary reads, keyed by a camelCase name, each with `since` (the first release that
reads it), `covers` (the fields, element types, `.syscribe.toml` keys or value forms it adds) and
`ref` (GH #629).

1. {#registry} The entries, `W329` and `[syscribe] requires` shall read one registry in
   `syscribe-model`; no second list shall exist.
2. {#text} The text form shall list the entries under `## Model format`.
3. {#schema} The capabilities document shall have a published schema, printed by
   `syscribe schema capabilities`, and the LSP `initialize` result shall carry the same document.
4. {#backfill} The registry shall contain every model-format addition after the v0.66.0 tag and
   every entry of the former `W329` table.
