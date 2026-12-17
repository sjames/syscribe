---
type: Requirement
id: REQ-TRS-SYSMLV2-111
name: "Reference and cross subsetting are the references: and crosses: fields of a usage"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
  - export
---

A usage element shall carry SysML v2 reference subsetting and cross subsetting as two list fields,
`references: [<qname>]` and `crosses: [<qname>]`, beside `subsets:` (GitHub #580).

1. **Native format.** `references:` and `crosses:` are recognised on every usage type (`Part`,
   `Item`, `Port`, `Attribute`, `Connection`, `Interface`, `Occurrence`, `Action`, `State`,
   `Requirement`, `Constraint`, `Calculation`, `Flow`, `View`, `Rendering`, `Allocation`,
   `Enumeration`, `Reference` and the other usage kinds). Each target resolves like a `subsets:`
   target; an unresolved one is `E112`. A target written as a feature chain (`p.p1`) is a path
   through features and is checked by its first segment. On any other element type each field is
   `W047`.
2. **Ingestion.** In a `sysmlSubmodel`, `references X` / `::> X` on a usage that becomes an element is
   that element's `references: [X]`, and `crosses X` / `=> X` its `crosses: [X]`; neither is counted in
   `W543`. On a declaration that becomes an entry rather than an element (a `subActions:` step, a
   loop node, a `perform`, a guarded succession, a subject, an `end` or enumeration-literal
   declaration) the clause stays counted as `reference subsetting` / `cross subsetting`.
3. **Export.** `export-sysml` writes each target with its own keyword, `references X` and
   `crosses X`, never as `:>`, so ingestion reads the element back with the same fields.
4. **Graph.** Each target is a structural edge of the element, as a `subsets:` target is.
