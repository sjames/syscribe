---
type: Requirement
id: REQ-TRS-REQLINT-004
name: "A project glossary of Term elements, authored per file or on a Glossary sheet, quietens the lint on its defined words"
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

Syscribe shall provide a `Term` element type (`TERM-*`) and a `Glossary` sheet type whose `terms:` list the walker explodes into `Term` elements, and a word of a Term shall not be reported by `W110`, `W111`, `W115` or `W116` (`ADR-SYS-REQLINT-001` D3, owner decisions 2 and 7).

## Behavior

1. {#term} **Term.** `id` (`^TERM(-[A-Z0-9]{2,12})+$`), `name`, optional `synonyms`, `acronym`, `avoid`, `status` (`draft`, `approved` default, `deprecated`) and `replacedBy`; the body is the definition.
2. {#sheet} **Glossary sheet.** Each `terms:` entry `{name, definition, id?, …}` becomes a `Term` with qualified name `<sheet>::<id>` and the sheet's tags; an omitted id is derived from the name (`normal band` gives `TERM-NORMAL-BAND`); `terms:` on another type is `W048`.
3. {#matching} **Matching.** A term's name, synonyms and acronym match case-insensitively on word boundaries with an optional plural, longest first, without overlap.
4. {#w117} **`W117`.** A word under a Term's `avoid:`, or a deprecated Term with a `replacedBy:`, is reported naming the preferred term.
5. {#scope} **Scope.** The glossary is every Term of the model plus the Terms of `[repos]` peers mounted with `repoImports:`.
6. {#errors} **Errors.** `E130` a malformed Term or Glossary entry; `E131` a phrase of two Terms, or of one Term and another's `avoid:`, or a Glossary entry whose id is taken.
