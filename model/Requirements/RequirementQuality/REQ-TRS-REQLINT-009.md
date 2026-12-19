---
type: Requirement
id: REQ-TRS-REQLINT-009
name: "The language server places the lint findings on the word and offers the shall fix, Define as Term and term hover"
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

With a `[reqLint]` table, the language server shall publish the lint findings of an open native Requirement on the matched word, as information while the requirement is `draft` and as warnings otherwise, and offer the `must`/`should` to `shall` quick fix, a Define as Term action, a disabled waive action and a hover on a defined term (`ADR-SYS-REQLINT-001` D7, owner decision 4).

## Behavior

1. {#diagnostics} **Diagnostics.** The range is the matched text in the buffer, unsaved edits included; the whole-model finding of the same code for that file is replaced, not duplicated.
2. {#shall} **Shall.** On a `W113` finding, a quick fix replaces the word with `shall`.
3. {#define} **Define.** On a `W110`, `W111` or `W116` finding, when the client can create files, an action creates a `Term` file with a derived id and a skeleton definition; it is not offered when the id or the file exists.
4. {#waive} **Waive.** A disabled action says what a waiver needs; the server writes nothing.
5. {#hover} **Hover.** Over a defined term in a requirement's normative text, the hover shows the term, its id, its definition, synonyms and avoided words.
