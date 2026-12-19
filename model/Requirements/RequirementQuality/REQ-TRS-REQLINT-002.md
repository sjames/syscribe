---
type: Requirement
id: REQ-TRS-REQLINT-002
name: "The requirement lint reports vague, open-ended, placeholder and weak-modal wording, and unitless bounds, in the obligation sentences of a native Requirement"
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

The requirement lint shall read the normative text of each native `Requirement`, split it into sentences, and report in each obligation sentence (one containing `shall`, `must` or `should`) the wording ISO/IEC/IEEE 29148 §5.2 asks a reviewer to question (`ADR-SYS-REQLINT-001` D1, owner decision 3).

## Behavior

1. {#sentences} **Sentences.** The normative text is split at each top-level item, bullet, blank line, table cell and fence, then at `.`/`!`/`?` followed by whitespace and a capital letter, a backtick, `**` or `[`. Code, value references, HTML comments, link targets, URLs, item anchors, double-quoted strings and stable ids are blanked before any rule reads the text, byte positions kept.
2. {#w110} **`W110`.** A vague term from the fixed list (`clear`, `sufficient`, `suitable`, `fast`, `quickly`, `optimal`, …) or `[reqLint] extra_vague_words`; not inside an escape phrase, and not `clear` used as a verb.
3. {#w111} **`W111`.** An escape or open-ended clause (`if possible`, `as appropriate`, `etc.`, `and/or`, …) or `[reqLint] extra_escape_phrases`.
4. {#w112} **`W112`.** A placeholder (`TBD`, `TBC`, `TBS`, `TBR`, `to be confirmed`, …) in any sentence of the normative text.
5. {#w113} **`W113`.** `must` or `should` as the modal; a sentence-initial `Should` is a condition and is not reported.
6. {#w115} **`W115`.** A bound (`at most`, `within`, `≤`, …) whose number, or range, is followed by the end of the sentence, punctuation or a function word instead of a unit.
7. {#location} **Location.** Each finding names the file, the 1-based line and column of the matched text, the matched text, the sentence and, when the sentence is in a numbered item, its anchor or number.
8. {#deterministic} **Deterministic.** The same text gives the same findings on every run: word lists and a splitter, no statistical model and no network.
