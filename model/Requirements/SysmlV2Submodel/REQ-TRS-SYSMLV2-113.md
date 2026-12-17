---
type: Requirement
id: REQ-TRS-SYSMLV2-113
name: "Kindless ref usages, case action flow and anonymous require/assume constraints are read and written back"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
---

Ingestion of a `sysmlSubmodel` package shall read each of the following into the Syscribe construct
named, such that `export-sysml` writes it back as text that ingestion reads to the same elements and
fields (GitHub #581, owner decisions Q1–Q3):

1. **Kindless `ref`.** A named `ref` usage with no kind keyword, or one that redefines a feature
   (`ref x : T;`, `in ref x : T;`, `ref redefines x;`, `ref :>> x { … }`), in any body that holds one,
   is an `Attribute` with `isReference: true`. The attribute carries `typedBy:`, `direction:`,
   `redefines:`, `subsets:`, `multiplicity:` and `value:`, where a value that is not a literal is kept
   as its expression or feature-chain text. Its body members are its children. `export-sysml` writes
   the attribute as `[dir] ref name [: T] …` with no `attribute` keyword, and as `ref :>> name …` when
   it redefines a feature of its own name. Any definition may type such an attribute: it raises no
   `E123` and, as a native field, no `W047`.
2. **Case action flow.** The action-flow members of a case, analysis, verification or use case body,
   as a definition or a usage, are the case's `subActions:`, `controlNodes:` and
   `successionConnections:` (REQ-TRS-FMT-007), read as in an action body. These members are `first`,
   `then`, `fork`/`join`/`merge`/`decide`, `for` and `assign`. A named action or use case that a `then`
   declares is the case's child element. `export-sysml` writes the flow after the subject, actors and
   objective and before the result expression.
3. **Successions.** In an action or case body, a bare `first start;` names the source of the next
   `then`. A `then x;` that only names a node does not move that source (SysML v2 §7.17.4), so
   `fork f; then a; then b;` is two successions from `f`.
4. **`require`/`assume`.** `require constraint [name] [: T] [{ expr }]` and `assume constraint …` in
   a requirement definition or usage body are `requires:`/`assume:` entries. The entry has a `name:`
   only when the member is named, and `export-sysml` writes an entry with no `name:` anonymously.

Each of the following shall be counted in the file's `W543` under its kind and not dropped silently:

- a `ref` with no name and no redefinition, or with a prefix or kind keyword (`reference usage`);
- a `ref` value that is a bare name (`reference value`);
- a `require`/`assume` member with a doc, in the reference form, or in a concern or viewpoint body
  (`require constraint`);
- a succession from a step to a `then include` (`case action member`).
