---
type: Requirement
id: REQ-TRS-DATA-005
name: "A range may give one bound alone"
status: draft
reqDomain: software
reqClass: system
tags:
  - data-types
---

The `range:` of an `AttributeDef`, and that of a `features:` entry that narrows its type, shall accept `*` as an open end, so that a limit with one side only is stated without an invented second bound (GH #628).

## Behavior

1. {#forms} `*` stands for an open end on either side: `[0, *)`, `(0, *)`, `(*, 85]`, `(*, 85)`, and the short forms `0..*` (the same as `[0, *)`) and `*..85` (the same as `(*, 85]`). The given end keeps its bracket.
2. {#brackets} The bracket on a `*` end shall be round. `[0, *]`, `[*, 85]` and a range with `*` on both ends are `E680`, and the message names the cause.
3. {#inf} `inf`, `+inf`, `-inf`, `infinity` and `∞` stay refused (`E680`); the message names `*` as the open end.
4. {#values} A default (`E681`), a bound value (`E682`, also one substituted for a `{{Feature.param}}` placeholder in a Configuration) and a literal payload value (`E935`) are checked against the given end only.
5. {#narrowing} A subtype, an entry that narrows its type, and an entry that redefines another may close an open end. One that opens an end its supertype, type or redefined entry closes is `E683`.
6. {#output} Every output that shows a range writes only the given end: the `E683` message shows the open end as `*`; `show`, `--json`, the design report and the Class diagram show the range as written.
7. {#capability} The capability registry lists `oneSidedRange` since 0.67.0, used by a model in which a `range:` with `*` parses.
