# Requirement Lint & Glossary

A requirement is only as checkable as its words. "The display shall show a clear status" cannot
be verified until someone says what *clear* means. `syscribe req-lint` reads the statements of
native `Requirement`s and reports the wording ISO/IEC/IEEE 29148 asks a reviewer to question;
a project **glossary** of `Term`s says what the project's own words mean, and keeps them quiet
(GH #586, `ADR-SYS-REQLINT-001`).

The lint is deterministic — word lists and a sentence splitter, no model and no network — so
the same text gives the same findings on every machine and in CI.

## What it reads

The **normative text** of a requirement: its body up to the first heading (the text `W001`
reads). It is split into sentences — one per numbered item and per bullet, at a blank line, and
at `.`/`!`/`?` followed by a capital letter. The rules read the **obligation sentences**, those
containing `shall`, `must` or `should`, and the items of a list introduced by one that ends in
`:` ("The server shall:"); only `W112` reads every sentence.

Not read: code (inline and fenced), value references `{{Elem.attr}}`, quoted strings, link
targets, URLs, HTML comments, item anchors `{#slug}` and stable ids. A word in quotes is a
mention, not a use.

## The rules

| Code | Default | Reports |
|---|---|---|
| `W110` | on | a vague term: `clear`, `sufficient`, `adequate`, `appropriate`, `suitable`, `fast`, `quickly`, `efficient`, `robust`, `user-friendly`, `optimal`, `minimise`, … |
| `W111` | on | an escape or open-ended clause: `if possible`, `as appropriate`, `as required`, `etc.`, `and/or`, `including but not limited to`, … |
| `W112` | on | a placeholder: `TBD`, `TBC`, `TBS`, `TBR`, `to be confirmed` |
| `W113` | on | `must` or `should` as the modal: use `shall` |
| `W114` | opt-in | two `shall` in one sentence — likely two requirements (a `shall` after `otherwise` or `else` is part of the same one) |
| `W115` | on | a bound with no unit: `at most 100.`, `within 500 of the request` |
| `W116` | opt-in | an acronym that is not a Term and is not expanded in the requirement |
| `W117` | on | a word a Term lists under `avoid:`, or a deprecated Term with a successor |
| `W118` | on | a sentence whose EARS class differs from the requirement's `earsPattern:` |
| `W119` | — | a malformed `[reqLint]` table or `lintWaivers:` entry, or a stale waiver |

`syscribe explain W110` gives the full rule. The word lists were measured against three
models of different domains before they were fixed; words that are vague only sometimes
(`normal`, `simple`, `several`) are left out rather than flagged everywhere.

```bash
syscribe -m model/ req-lint                      # every requirement, every status
syscribe -m model/ req-lint REQ-GTI-STK-008      # one requirement
syscribe -m model/ req-lint --status review,approved --deny W110,W112   # a review gate
syscribe -m model/ req-lint --enable W114,W116 --json
```

```text
Requirements/Stakeholder/REQ-GTI-STK-008.md:10:145: W110 REQ-GTI-STK-008 vague term 'clear': state the observable property, or define it as a Term
    An installer **shall** be able to commission the inverter, select the region and verify the installation without special equipment, and receive clear status.
```

`req-lint` checks drafts too: a draft is when an author wants the feedback. `validate` raises
these codes only when the project asks for it, and only past `draft`:

```toml
[reqLint]
validate = true                   # W110–W118 in validate, as warnings, for review/approved/implemented/verified
enable = ["W114", "W116"]         # the opt-in rules
disable = { W115 = "our bounds are value references" }   # a rule off, with a reason
extra_vague_words = ["high quality"]
extra_escape_phrases = ["as agreed"]
imported = false                  # also lint requirements of importedFrom: packages
human_waivers = false             # true: an agent may not write a lintWaivers: entry
```

## The glossary

A `Term` defines one word or phrase of the project. Its body is the definition.

```yaml
---
type: Term
id: TERM-NORMAL-BAND
name: normal band
synonyms: [normal operating band]
acronym: NB
avoid: [nominal range]
status: approved
---

The grid voltage and frequency range inside which the inverter stays connected, as set by the
active grid profile.
```

Requirements reference a term by its **plain words**, without markup: wherever its name, a
synonym or its acronym appears — case-insensitive, whole words, a trailing `s`/`es` accepted —
the lint does not report it as vague (`W110`), an escape clause (`W111`), a unitless bound
(`W115`) or an undefined acronym (`W116`). "The inverter shall stay connected in the normal
band" raises nothing; "normal" elsewhere is not a defined word. A word under `avoid:` is
`W117`, naming the term to use instead. In the editor, hovering a defined word shows its
definition.

Many terms are easier to write on one sheet. A `Glossary` carries a flat `terms:` list; the
walker turns each entry into an ordinary `Term` (qualified name `<sheet>::<id>`), exactly as a
`FeatureModel`'s `featureTree:` becomes `FeatureDef`s. An omitted `id` is derived from the name
(`maximum power point tracking` → `TERM-MAXIMUM-POWER-POINT-TRACKING`); `definition:` becomes
the body. Both forms mix in one model.

```yaml
---
type: Glossary
name: PowerConversionTerms
terms:
  - name: maximum power point tracking
    acronym: MPPT
    definition: Adjusting the operating voltage of a PV string to the point of maximum power.
  - name: anti-islanding
    definition: Detecting the loss of the grid and disconnecting within the time the grid code sets.
---

The terms of the power stage.
```

Terms are model-wide, plus the Terms of `[repos]` peers mounted with `repoImports:`. There is
no built-in acronym list: a project defines its own.

| Code | Reports |
|---|---|
| `E130` | a malformed Term: no name, an empty definition, `synonyms:`/`avoid:` not a list of strings, an acronym of more than one word, a bad status, a `replacedBy:` that names no Term; a malformed Glossary entry |
| `E131` | a word defined twice: two Terms share a name, synonym or acronym, or one Term's word is another's `avoid:` |

To start a glossary, ask what the lint already flags:

```bash
syscribe -m model/ glossary candidates   # undefined acronyms and vague words, with counts
syscribe -m model/ glossary show MPPT     # by name, synonym, acronym, id or avoided word
syscribe -m model/ glossary uses "normal band"
```

## Waivers

Some flagged words are right where they are — a standard defines them, or the sentence quotes
a regulation. Record the judgment on the requirement, with a reason:

```yaml
---
type: Requirement
id: REQ-CHG-001
name: Connector
status: draft
lintWaivers:
  - code: W110
    match: suitable
    reason: "IEC 62196-2 defines a suitable connector"
    by: alice
---

The charger shall accept a suitable connector to IEC 62196-2 Type 2.
```

`match:` limits a waiver to one word or phrase and `item:` to one item of the body (its anchor
or number); without them it waives every finding of the code. Write one with
`syscribe -m model/ set REQ-CHG-001 lintWaiver.add code=W110 match=suitable reason="…" --by alice`.
A waiver that waives nothing is `W119`, so waivers do not outlive the wording they excused;
`req-lint --show-waived` lists the waived findings with their reasons. `lintWaivers:` is
editorial: adding one never makes a trace link suspect (`W090`).

With `[reqLint] human_waivers = true`, a waiver is a person's decision: an agent's write of one
(`set --by <agent>` without `--as-human`, or an MCP write) is refused; removing one is allowed.

## EARS

The Easy Approach to Requirements Syntax gives each requirement one of six shapes. `req-lint
--ears` classifies every obligation sentence:

| Class | Shape |
|---|---|
| `ubiquitous` | The X shall … |
| `event` | When <trigger>, the X shall … |
| `state` | While <state>, the X shall … |
| `unwanted` | If <condition>, then the X shall … |
| `optional` | Where <feature>, the X shall … |
| `complex` | two or more of the above |

A requirement that declares `earsPattern: event` gets `W118` for each obligation sentence of
another class (`E132` when the value is not one of the six). Nothing requires EARS: without
`earsPattern:` no sentence is judged.

## In the editor and for agents

The language server (`syscribe lsp`) puts the findings on the word itself when the model has a
`[reqLint]` table — as information on a draft, as warnings past draft. It offers *Replace
'must' with 'shall'* for `W113`, *Define '<word>' as a Term* (a new Term file with a skeleton
definition) for `W110`/`W111`/`W116`, and a disabled *Waive …* that says what a waiver needs.

The MCP server has the read-only tools `req_lint` (the same rows as `req-lint --json`) and
`glossary` (the terms, a lookup of one word, or the candidates). A worked example is in
`examples/requirement-lint/`.
