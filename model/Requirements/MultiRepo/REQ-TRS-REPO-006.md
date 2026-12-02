---
id: REQ-TRS-REPO-006
type: Requirement
name: "A cross-repo reference whose trailing segments end the qualified name of more than one peer element shall raise W514 listing the candidates"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

When `[repos]` is configured, a reference that resolves neither locally nor through a mount
path, a global stable id or an exact peer-native qualified name, but whose trailing `::`
segments end the qualified name of **more than one** peer element, **shall** raise warning
`W514` on the local file (GH #541). The message names the reference and the candidates as
`<alias>:<peer qname>`, and says to write a mount path, a peer-native qualified name or a
stable id instead.

The reference still counts as resolved (no `E512`) and is not checked against any candidate
(`REQ-TRS-REPO-001`). `W514` covers the reference fields that resolve across repos:
`supertype:`, `typedBy:` (including an inline feature's), `subsets:`, `redefines:`,
`allocatedTo:`, `allocatedFrom:`, `verifies:`, `satisfies:`, `derivedFrom:`, `refines:`,
`breakdownAdr:`, `verifiesElement:` and an evidence `ref:`. A reference that resolves locally,
or that ends exactly one peer element, never raises `W514`.

**Acceptance criteria:** with two peer elements `Products::Probe` and `SensingModule::Probe`,
a local `supertype: Probe` raises one `W514` naming both. `supertype: Sensing::Probe` (mount
path) and `supertype: SensingModule::Probe` (peer qname) raise none. The clean composition
raises none.
