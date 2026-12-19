---
type: ADR
id: ADR-SYS-REQLINT-001
name: "Requirement quality lint: measured 29148 and EARS checks of Requirement statements, quietened by a project glossary of Term elements"
status: proposed
tags:
  - requirements
  - research
  - validation
---

## Context

GH #586 (item 7 of the research survey, GH #552; `REQ-TRS-REQLINT-001`, `PI-REQLINT-001`). No
check today reads a requirement statement for the qualities ISO/IEC/IEEE 29148 asks for: vague
wording, more than one obligation in a statement, a bound with no unit, a statement that cannot be
verified. The survey cites a 2026 study (arXiv 2601.01952, context-adaptive requirements defect
prediction) that found such checks noisy when they see one requirement without project context;
figures in GH #552 come from abstracts and are not verified here. This ADR measures that noise on
the three models in this repository and decides which checks are worth shipping, and how a project
glossary removes the rest.

### What exists

- **`W001`** (core, always on, `validator.rs`): the normative text of a native `Requirement` has no
  `shall`. The normative text is the body before the first `#`/`##` heading (`normative_text`,
  shared with `E012`). The LSP has a `W001` quick fix (`lsp/fixes.rs`) that rewrites a single
  sentence with `shall`. It is the only existing statement check; it stays as it is.
- **`lint-docs`** (`crates/syscribe/src/lint_docs.rs`) scans *external* documents for references:
  `W099`–`W102` (unresolvable ids, qualified names, SVG refs, paths), `W092` (dangling item or
  question reference), and the advisory `W094` (an answered question cited with "to confirm"
  wording, phrases from `[references] open_markers`), `W095` (copied value), `W098` (unresolved
  value reference in `.tex`/`.typ`/…) and `W103` (a package `_index.md` listing its members). None
  of these reads requirement wording.
- **Value references** (`value_refs.rs`, spec §5.8): `{{Elem.attr}}` renders a design value with
  its unit. `W095` (opt-in `[references] copied_values`) flags a literal copy of a linked value;
  its noise filter (whole tokens, values below 10 and years ignored, code skipped) is reused below.
- **Requirement items** (`req_items.rs`, GH #453): every top-level ordered-list item of a body is an
  item, optionally anchored `{#slug}`. Items are the natural unit for locating and waiving a
  finding.
- **`[references]`** (`ReferencesConfig` in `req_items.rs`): `open_markers`, `copied_values`,
  `knockout`, `knockout_ring`. Malformed entries are reported, not fatal.
- **`units.rs`**: an in-tree SI/ISQ registry with `unit_known` (project units included). It
  decides whether a word after a number is a unit.
- No glossary or term type exists (`syscribe help --search glossary` finds nothing). The `aliases:`
  key of spec §5.4 is a package-level element alias (`name`/`for`), not a vocabulary.

### The corpus

Normative text of every native `Requirement`: 883 bodies — `model/` 797 (728 `draft`, 69 later),
`model_gti/` 72 (all `approved`), `model_auto/` 14 (all `approved`). Fenced and inline code, value
references, link targets, HTML comments and `{#slug}` anchors were removed first. `model/` is this
tool's own requirements, written about commands and fields; `model_gti` (a grid-tie inverter) and
`model_auto` (an engine ECU) are product requirements. A hit was judged a true positive when a
29148 reviewer would ask for a rewrite; one reviewer judged them, so the rates are estimates.

### Measurements

| Candidate | Hits (`model`/`gti`/`auto`) | True / false | False-positive rate |
|---|---|---|---|
| Vague words, naive list (incl. "several", "normal", "simple", "clear") over the whole normative text | 41 (37/2/2) | 13 / 28 | **68 %** |
| Vague words, curated list (below), obligation sentences only, quoted text skipped | 14 (11/1/2) | 9 / 5 | **36 %** |
| — the same, with one glossary term ("significant", a statistical term in `model/`) | 13 | 9 / 4 | **31 %** |
| Escape and open-ended clauses ("if needed", "where meaningful", "etc.", "and/or") | 5 (5/0/0) | 3 / 2 | 40 % (small sample) |
| Placeholders (TBD, TBC, "to be confirmed") | 3 raw; 1 with quoted text skipped | 1 / 0 | 0 % (n = 1); 67 % raw — the misses quote the markers |
| `must`/`should`/`will` as the modal | 17 (15/2/0) | 11 / 6 | 35 % |
| — `must`/`should` only (29148 uses "will" for statements of fact) | 14 | 10 / 4 | **29 %** |
| Two or more `shall` in one sentence (non-singular) | 231 sentences in 192 requirements (175/13/4) | sample of 30: 23 / 4, 3 unclear | 13–23 %, but 22 % of all requirements are hit |
| Bound without unit, broad (any bare number ≥ 10 in an obligation sentence) | 32 (30/1/1) | 0 / 32 | 100 % — rule numbers, exit codes, versions, a dimensionless λ |
| Bound without unit, narrow (a number after "at least", "within", "below", "≤", … with nothing unit-like after it) | 2 (2/0/0) | 0 / 2 | both are "an integer of at least 1"; with `W095`'s below-10 filter: 0 hits |
| Acronyms not expanded in the same body | 122 distinct in 297 reqs / 30 in 37 / 21 in 11 | — | every one is "undefined" because no glossary exists |
| Passive voice with no agent ("shall be synthesized") | 195 (177/7/11) | sample of 20: 2 / 18 | ~90 % |
| Sentence starting with "It"/"This"/"They" | 70 (68/0/2) | sample of 20: 2 / 18 | ~90 % |
| `shall not` (negative statement) | 67 (59/6/2) | sample of 8: 0 / 8 | ~100 % — safety prohibitions are legitimate |
| Universal quantifiers ("all", "every", "never", "any") | 910 (878/15/17) | sample of 15: 0 / 15 | ~100 % |
| `can`/`may` | 122 (120/1/1) | purpose clauses ("so a client can") and permissions | ~95 % |
| Superlatives ("best", "optimal", "maximize", …) | 0 | — | — |

Volume where it matters, the non-draft requirements `validate` would check with the default rule
set below: `model/` 0 findings in 69 requirements, `model_gti` 3 in 72, `model_auto` 2 in 14. The
non-singular rule alone would add 9, 13 and 4 requirements.

EARS classification of obligation sentences by their leading clause: `model/` 1,338 sentences —
614 ubiquitous, 67 event-driven, 2 state-driven, 1 optional, 4 complex, **650 unclassified (49 %)**;
`model_gti` 75 — 43 / 2 / 0 / 0 / 1 / **29 (39 %)**; `model_auto` 41 — 23 / 1 / 0 / 0 / 1 /
**16 (39 %)**. Most unclassified sentences open with a prepositional condition ("On a gross
grid-voltage loss …", "After a trip …", "Above 45 °C …"), which is an EARS trigger in other words.

What the numbers say: the naive list reproduces the study's noise (68 %). Three changes halve it —
a curated list, looking only at obligation sentences, and skipping quoted text — and a glossary
term removes a further miss each time a project's own vocabulary collides with a vague word
("normal band", "simple name", "statistically significant"). Rules on voice, pronouns, negation,
quantifiers and permissive modals are wrong about nine times in ten and are not shipped. A
mandatory EARS template would flag four requirements in ten that a reviewer would accept.

## Decision

### D1 — The rule set

Every rule reads the **obligation sentences** of a native `Requirement`'s normative text (the text
`W001` reads): sentences containing `shall`, `must` or `should`. Sentences are split per top-level
item (`req_items`), per list bullet, and at a terminator followed by a capital, a backtick or `**`;
a semicolon does not end a sentence. Skipped before matching: fenced and inline code, value
references, quoted strings (`"…"`), link targets, HTML comments, `{#slug}` anchors and stable ids.
Matching is case-insensitive on word boundaries; `**shall**` counts as `shall`.

| Code | Rule | Flags | Basis | Default |
|---|---|---|---|---|
| `W110` | Vague term | A word from the vague list (below) in an obligation sentence, unless the occurrence lies inside a glossary term | 29148 §5.2.5 unambiguous, §5.2.7 (subjective language, ambiguous adjectives and adverbs, superlatives, comparatives); GtWR R7 vague terms, R33 range of values | on |
| `W111` | Escape or open-ended clause | "if possible", "where possible", "as appropriate", "as applicable", "where applicable", "if necessary", "as required", "as needed", "if needed", "where meaningful", "to the extent possible", "etc.", "and so on", "including but not limited to", "and/or" | 29148 §5.2.7 (loopholes, open-ended non-verifiable terms); GtWR R8 escape clauses, R9 open-ended clauses, R17 oblique symbol | on |
| `W112` | Placeholder | `TBD`, `TBC`, `TBS`, `TBR`, "to be determined / defined / decided / confirmed" anywhere in the normative text (not only obligation sentences) | 29148 §5.2.5 complete, §5.2.7 incomplete references | on |
| `W113` | Non-binding modal | `must` or `should` stating an obligation (a sentence where either is a modal verb) | 29148 §5.2.4: "shall" for binding provisions, "should" for goals, "will" for statements of fact, "may" for permission | on |
| `W114` | Not singular | Two or more `shall` in one sentence. A second `shall` introduced by "otherwise", "else", "when absent" or "if not" (a default or consequence clause) does not count | 29148 §5.2.5 singular; GtWR R18 single thought, R19 combinators | **opt-in** |
| `W115` | Bound without a unit | A numeric literal right after a bound phrase ("at least", "at most", "no more/less than", "within", "below", "above", "up to", "exceed", "between … and", `≤`, `≥`, `<`, `>`) followed by punctuation, the end of the sentence or a function word — not by a unit `units::unit_known` accepts, `%`, a count noun or a value reference. `W095`'s filter applies: values below 10 and years are ignored | 29148 §5.2.5 verifiable; GtWR R6 units, R34 measurable performance | on |
| `W116` | Undefined acronym | A token of two or more capitals (digits allowed) that is not a glossary term, synonym or acronym, not expanded in the same body as `Long Form (ACR)` or `ACR (Long Form)`, not a unit symbol and not a stable id | GtWR R4 defined terms, R37 acronyms; 29148 §5.2.7 | **opt-in** |
| `W117` | Non-preferred term | A word listed under a `Term`'s `avoid:`, with the preferred term in the message | GtWR R36 consistent terms and units | on (silent until a `Term` declares `avoid:`) |
| `W118` | EARS pattern mismatch | A declared `earsPattern:` that the obligation sentences do not have (D4) | EARS (Mavin et al., 2009) | on (silent until `earsPattern:` is declared) |
| `W119` | Lint configuration or waiver problem | A malformed `[reqLint]` entry (reported against `.syscribe.toml`); a `lintWaivers:` entry that is malformed, has no `reason`, names a code outside `W110`–`W118`, or waives nothing (stale) | — | always, once `[reqLint]` or `lintWaivers:` is used |
| `E130` | Malformed `Term` | No `name`, an empty definition, a non-string `synonyms:`/`avoid:` entry, a malformed `acronym:`; on a `Glossary` sheet, an entry with no `name` | — | always |
| `E131` | Term defined twice | Two `Term`s share a name, synonym or acronym (case-insensitive), or a word is both a term's synonym and another's `avoid:` | — | always |
| `E132` | Malformed `earsPattern:` | Not one of `ubiquitous`, `event`, `state`, `unwanted`, `optional`, `complex` | — | always |

GtWR rule numbers follow INCOSE GtWR v3.1; check them against the edition a project cites.

**The vague list** (`W110`; `[reqLint] extra_vague_words` adds to it): adequate(ly),
appropriate(ly), acceptable, clear(ly) (not as a verb after "to", "and", "or", "shall"),
easy/easily, efficient(ly), fast, flexible, intuitive(ly), meaningful, minimal, quickly,
reasonable/reasonably, relevant, robust(ly), seamless(ly), significant(ly), sufficient(ly),
suitable, timely, typical(ly), user-friendly, various; and the superlatives and comparatives best,
better, optimal(ly), optimise/optimize, maximise/maximize, minimise/minimize, state of the art.
Measured and left out: "several", "simple", "normal(ly)", "some" (in this corpus they mean "more
than one", "unqualified" and "as usual"; 20 of the 28 false positives of the naive list).

Not shipped (measured above): passive voice, pronoun at sentence start, `shall not`, universal
quantifiers, `can`/`may`/`will`, and "every requirement matches an EARS template".

`W001` stays a core, always-on check and is not renumbered; `W113` complements it (it points at the
sentence; `W001` says the whole text has no `shall`). `W094` (open question cited as "to confirm")
and `W112` (placeholder in a statement) are different findings on different text.

### D2 — Where it runs

1. **`validate`, opt-in.** `[reqLint] validate = true` in `.syscribe.toml` adds the enabled rules
   to `validate` as warnings, for native Requirements with status `review`, `approved`,
   `implemented` or `verified`; `draft` is suppressed, like `W300`. Every code is
   `--deny`-gateable. Without the table, `validate` raises none of `W110`–`W119` (`E130`–`E132`
   are always on: they are schema errors of the new type and field).
2. **`syscribe req-lint`, a report command.** Runs whether or not `validate = true`, on every
   status by default (a draft is when an author wants the feedback), honours `disable` and
   waivers. Exits 0; exits 2 when a code given with `--deny` is found (the "tripped gate" code
   `validate --deny` uses); 1 on a usage or configuration error.
3. **Not in `lint-docs`.** `lint-docs` checks references in external documents. It cannot tell a
   requirement statement from prose in a `.tex` chapter, and a specification rendered from the
   model is linted at its source, the Requirement element.

`[reqLint]` keys (camelCase or snake_case, as elsewhere):

```toml
[reqLint]
validate = true                     # W110–W119 in validate (non-draft); default false
enable = ["W114", "W116"]           # add the opt-in rules; default: none
disable = { W115 = "our bounds are always value references" }   # code → reason; a reason is required
extra_vague_words = ["state of the art", "high quality"]
extra_escape_phrases = ["as agreed"]
imported = false                    # lint requirements imported through an overlay (Q8)
```

A bare list under `disable` (no reasons) is `W119` and is ignored.

### D3 — The glossary: a `Term` element type, and a `Glossary` sheet that explodes into Terms

SysML v2 has no glossary construct; the nearest is a named KerML comment. A term is model content
— it has a definition, is reviewed, baselined and traced — so it is an element, not configuration.

**`type: Term`** — id-identified, id prefix `TERM`, pattern `^TERM(-[A-Z0-9]{2,12})+$` (like
`FEAT`/`CONF`/`BL`, no numeric suffix needed), file `<id>.md`.

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `type` | `Term` | yes | — | |
| `id` | string | yes (per-file) | — | `TERM-*`; extra prefixes through `[ids.prefixes]` |
| `name` | string | yes | — | the term as written, free prose ("normal band") |
| `synonyms` | list of strings | no | `[]` | other spellings and inflections that mean the same and are equally acceptable |
| `acronym` | string | no | — | the short form ("OTP"); matched like a synonym and counts as defined for `W116` |
| `avoid` | list of strings | no | `[]` | words that should not be used for this concept (`W117`, naming this term) |
| `status` | `draft \| approved \| deprecated` | no | `approved` | a `deprecated` term still suppresses, and `W117` names its successor when `replacedBy:` is set |
| `replacedBy` | ref to a `Term` | no | — | the preferred term when this one is deprecated |
| body | Markdown | yes | — | the definition (`E130` if empty); value references work as in any body |

**`type: Glossary`** — a sheet carrying many terms as a flat `terms:` list, exploded by the walker
into ordinary `Term` elements before validation, exactly as a `FeatureModel` sheet's
`featureTree:` is (spec §9.6a). Every consumer sees `Term` elements either way; the two
forms mix. An entry has `name`, `definition` (a string, becomes the body), and optionally `id`,
`synonyms`, `acronym`, `avoid`, `status`, `replacedBy`. An omitted `id` is derived from `name`:
words uppercased, non-`[A-Z0-9]` dropped, a one-letter word joined to the next, each segment cut to
12 characters, joined with `-`, prefixed `TERM-` ("normal band" → `TERM-NORMAL-BAND`). A derived id
that collides or is grammar-invalid is caught by the existing `E006`/`E101`; an explicit `id:`
wins.

**How terms suppress.** Before the rules run, every occurrence of a term's `name`, `synonyms` and
`acronym` in the statement is marked (case-insensitive, word boundaries, longest match first, a
trailing `s`/`es` accepted). A `W110`, `W111`, `W115` or `W116` match inside a marked span is not
reported. So `TERM-NORMAL-BAND` quietens "normal" in "normal band" and nowhere else, and a project
that defines "fast" as "within one control period" may write "fast". `W112`, `W113` and `W114` are
not suppressed by terms.

**How terms are referenced: plain words.** No markup. Authors and agents would not write a link
syntax consistently, and plain matching works on text that already exists. `glossary uses <term>`
lists the requirements that use a term; hover in the LSP shows the definition.

**Undefined terms.** Undefined acronyms only (`W116`, opt-in): a token of capitals is mechanically
recognisable. Undefined capitalised phrases are not reported; product names, standards and
sentence starts make them noise.

**Scope.** Terms are model-wide, including `Term`s of `[repos]` peers reached through
`repoImports:` (Q7).

### D4 — EARS: recognised, never required; an optional `earsPattern:` is checked

A deterministic classifier reads the leading clause of each obligation sentence (bold and anchors
stripped): `While …, … shall` → `state`; `When …, … shall` → `event`; `If …, then … shall` →
`unwanted`; `Where …, … shall` → `optional`; two or more of these keywords before `shall` →
`complex`; a subject followed by `shall` with no leading condition → `ubiquitous`; anything else →
unclassified. `req-lint --ears` and its JSON report the class of every sentence.

A Requirement may declare **`earsPattern:`** (optional enum of those six values; `E132` if
malformed, `W047` on another type). When declared, every obligation sentence must have that class,
or `W118`. Nothing requires the field. The classification is a hook for later work, not decided
here: `scaffold-gherkin` mapping `event` to a `When` step and `state` to a `Given`, and an
`optional` requirement ("Where the product includes …") checked against `appliesWhen:`.

### D5 — Suppression, always with a reason

- **Per requirement, per rule:** `lintWaivers:` on the Requirement, a list of
  `{code, reason, match?, item?, by?}`. `match` limits the waiver to one word or phrase; `item` to
  one requirement item (anchor slug or number); without either it waives every finding of that
  code in the requirement. `reason` is required. A waiver that waives nothing is `W119` (stale),
  so waivers do not outlive the text they excused. `lintWaivers` is editorial: excluded from the
  suspect projection, so adding one never raises `W090`. Written with
  `set <REQ> lintWaiver.add code=W110 match=suitable reason="…" --by <you>` (fills `by`).
- **Per word, project-wide:** define a `Term`. Its definition is the reason. There is no word
  allow-list.
- **Per rule, project-wide:** `[reqLint] disable = { W1xx = "reason" }`.
- No inline comment suppression in the body (Alternatives).

### D6 — Scope

Native `Requirement` elements (any configured id prefix) only. `validate`: non-draft only.
`req-lint`: every status unless `--status` narrows it. Out of scope: `TestCase` (Gherkin steps are
not shall statements), `ADR`, `PlanningItem`, `RequirementDef` and SysML v2 `Requirement`
usages. Requirements imported through an overlay (`ADR-SYS-OVERLAY-001`) are linted by `req-lint`
and by `validate` only with `[reqLint] imported = true` (Q8). Word lists are English; a locale
variant body (`W049`) is not linted.

### D7 — Surfaces

**CLI**

```
syscribe -m <root> req-lint [<id|qname|package>...] [--status <s,...>] [--enable <codes>]
                            [--only <codes>] [--show-waived] [--ears] [--json] [--deny <codes>]
syscribe -m <root> glossary [list | show <term> | uses <term> | candidates] [--json]
syscribe -m <root> set <REQ> lintWaiver.add code=… reason=… [match=…] [item=…] --by <you>
syscribe -m <root> set <REQ> earsPattern=event
syscribe template Term | template Glossary
```

`glossary candidates` is the bootstrap: the undefined acronyms and the vague words flagged most
often, with counts and the requirements using them, so a first glossary can be written in one
sitting (measured: 122, 30 and 21 distinct acronyms in the three models).

**JSON** (`req-lint --json`, also the MCP result): an array of

```json
{"id": "REQ-GTI-STK-008", "file": "Requirements/REQ-GTI-STK-008.md", "line": 14, "col": 61,
 "item": null, "code": "W110", "matched": "clear", "sentence": "… receive clear status.",
 "message": "vague term 'clear': state the observable property, or define it as a Term",
 "waived": false, "ears": "ubiquitous"}
```

`line`/`col` are 1-based positions in the file. `validate` findings carry `line N` in their message,
as `E886` does.

**MCP:** read-only `req_lint` (the CLI's arguments) and `glossary` (list, or look up a word: the
`Term` that defines it, by name, synonym, acronym or `avoid:`). `explain_finding` covers the new
codes. Terms and waivers are written through the existing `create_element`/`update_element`.

**LSP:** the lint module returns spans, so diagnostics sit on the matched word. With `[reqLint]`
present, an open Requirement gets the enabled rules on its buffer — `Information` while `draft`,
the `validate` severity otherwise (Q4). Quick fixes: `W113` "`must`/`should` → `shall`" (the
`W001` machinery); "Define '<word>' as a Term" (a `Term` skeleton through the guarded write);
"Waive …" is listed disabled with the reason it needs typing. Hover on a defined term shows its
definition. Because the glossary is model-wide, these codes are not in the document-local
`LOCAL_CODES`.

**Discoverability:** `help Term`, `help Glossary`, `help req-lint`, `help glossary`,
`help --search glossary|vague|EARS`, a `help tasks` entry, `explain` for every code, the
agent-guide section, the catalogue rows in `prompts/spec/validation.md` and
`docs/validation/rules.md`, and a spec section (§8.11.7 Requirement quality lint, §8.11.8 `Term`
and `Glossary`).

**Placement in code:** `crates/syscribe-model/src/req_lint.rs` (segmentation, rules, EARS
classifier), `glossary.rs` (term index, span marking), the `Glossary` explosion beside
`explode_feature_model_trees` in `walker.rs`, `crates/syscribe/src/reqlint.rs` (CLI).

### Example: a per-file Term and a Glossary sheet (`model_gti`)

```markdown
---
type: Term
id: TERM-GTI-NORMAL-BAND
name: normal band
synonyms: [normal operating band]
avoid: [nominal range]
---

The voltage and frequency range of the active grid profile inside which the inverter must stay
connected; outside it the clearing times of the profile apply.
```

```markdown
---
type: Glossary
name: "Inverter glossary"
terms:
  - name: maximum power point tracking
    acronym: MPPT
    definition: Adjusting the operating voltage of a PV string to the point of maximum power.
  - name: per-unit
    acronym: pu
    definition: A voltage expressed as a fraction of the nominal grid voltage of the active profile.
  - name: nationally recognized testing laboratory
    acronym: NRTL
    definition: A laboratory OSHA recognises to certify products to US safety standards.
---

Terms used by the inverter requirements. Each entry becomes a `Term`; `glossary list` shows them.
```

### Example: a waiver and an EARS declaration on a Requirement

```markdown
---
type: Requirement
id: REQ-GTI-SYS-032
name: "Series arc fault interruption"
status: approved
earsPattern: event
lintWaivers:
  - code: W114
    reason: "Detection and lock-out are one safety function; UL 1699B tests them together."
    by: alice
---

When a series DC arc is detected, the inverter **shall** interrupt the affected input within the
time UL 1699B defines, and **shall** not restart until a person clears the fault.
```

## Consequences

- With `[reqLint] validate = true` and the default rules, the non-draft requirements of the three
  models give 0, 3 and 2 findings. The checks are quiet on text that already reads well and still
  catch "clear status", "efficient engine operation" and "safety mechanisms sufficient to …".
- A project's first run is the glossary bootstrap, not a wall of warnings: `glossary candidates`
  lists what to define.
- Two new element types (`Term`, `Glossary`), one new optional field on `Requirement`
  (`earsPattern`), one editorial list (`lintWaivers`), one config table (`[reqLint]`) and codes
  `W110`–`W119`, `E130`–`E132` from the free `W105`–`W199` and `E130`–`E199` ranges.
- The checks are word lists and a sentence splitter: English-only, no parser, no model weights.
  Their misses are of the kinds measured above, and a project removes them with Terms and waivers
  that carry a reason, not by switching the lint off.
- The rates are one reviewer's judgement on 883 bodies, mostly one project's tool requirements;
  the implementation's tests should pin the measured hits of `model_gti` and `model_auto` so a word
  list change shows its effect.

## Alternatives considered

- **An LLM judging requirement quality inside the tool.** Rejected: syscribe stays LLM-free and
  deterministic, and a finding must be reproducible in CI. `req-lint --json` is a suitable input
  for an external reviewer; ingesting verdicts back is not planned.
- **Context-free, always-on checks (like `W001`).** Rejected: the naive list was wrong 68 % of the
  time on these models.
- **Placing the lint in `lint-docs`.** Rejected (D2): wrong input, and its exit contract is about
  references.
- **Mandatory EARS templates.** Rejected: 39–49 % of accepted obligation sentences are
  unclassified, mostly correct conditions written as "On …"/"After …".
- **Rules on passive voice, pronouns, `shall not`, universal quantifiers, `can`/`may`/`will`.**
  Rejected on the measurements (~90–100 % false positives). Safety requirements need `shall not`
  and universal quantifiers.
- **A `[[Term]]` link markup.** Rejected: authors would not use it consistently, it would be a
  third reference syntax beside `{{…}}` and item references, and plain matching needs no edit to
  existing text.
- **A glossary table in `.syscribe.toml`.** Rejected: terms are model content with definitions,
  review, baselines and suspect links; configuration is for tool behaviour.
- **Reusing an existing type** (`Document`, `AttributeDef`, `ConcernDef`, `Metadata`). Rejected:
  none means "a defined word", and each would need fields its type does not have (`W047`).
- **Inline suppression comments in the body.** Rejected: invisible to `set`, MCP and the suspect
  projection, and the reason would be unstructured.
- **A per-word allow-list in config.** Rejected: an allowed word with no definition is exactly the
  ambiguity the lint reports; defining it as a `Term` is the allow-list, with the reason built in.
- **An NLP library (part-of-speech tagging) for voice and singularity.** Rejected: a heavy
  dependency or model weights per language, for rules the measurements say not to ship.
- **A quality score per requirement.** Rejected: a number gives no action; a finding names a word.

## Open questions

1. **Non-singular (`W114`) by default?** Options: on; opt-in; on as `Information`. It is the most
   precise rule (77–87 % true) but hits 22 % of requirements (26 of 155 non-draft). Recommended:
   opt-in through `enable`, so turning the lint on does not start with a rewrite of a fifth of the
   specification.
2. **Glossary forms.** Options: `Term` per file only; `Glossary` sheet only; both. Recommended:
   both, the sheet exploded like `featureTree:` — a glossary is a table, but a term with a long
   definition deserves its own file.
3. **`W115` with no measured true positive.** Options: ship the narrow form; leave it out until a
   model shows a need. It found 0 hits with the `W095` filter (0 true positives either way) because
   these models write units. Recommended: ship it; it costs nothing on clean text and catches
   "within 200." Seed its tests with synthetic statements.
4. **LSP on drafts.** Options: nothing on drafts (match `validate`); `Information` on drafts;
   full severity. Recommended: `Information` — drafting is when the feedback helps.
5. **Who may waive.** Options: anyone, attributed by `by:`; people only, enforced like link reviews
   (`ADR-SYS-LINKPROV-001`); people only when `[reqLint] human_waivers = true`. Recommended:
   anyone, attributed, with the opt-in `human_waivers` gate for projects whose agent policy needs
   it.
6. **Built-in known acronyms for `W116`.** Options: none (Terms only); a short built-in list of
   standards bodies (ISO, IEC, IEEE, SAE, UL, EN); `[reqLint] known_acronyms`. Recommended: none
   beyond unit symbols — one mechanism, and `glossary candidates` makes the first glossary quick.
7. **Term scope.** Options: model-wide; package-scoped (a term applies under its package); plus
   `[repos]` peers. Recommended: model-wide plus peers through `repoImports:`; package scoping
   waits for a model with conflicting definitions.
8. **Imported (overlay) requirements.** Options: lint them like native ones; `req-lint` only; never.
   Their text is owned by the external tool, so a finding cannot be fixed here. Recommended:
   `req-lint` reports them; `validate` only with `[reqLint] imported = true`.
9. **Severity in `validate`.** Options: warning; information. Recommended: warning — it is opt-in
   already, and `--deny` makes it a gate where a project wants one.
10. **EARS follow-ups.** Whether `scaffold-gherkin` should use the classification, and whether an
    `optional` requirement should be checked against `appliesWhen:`. Recommended: separate
    requirements after this ADR is accepted; not part of the first delivery.
