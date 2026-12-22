---
type: ADR
id: ADR-SYS-PLANITEM-001
name: "Native PlanningItem: single-parent hierarchy, dual-form leaf evidence with per-entry waivers, GitHub-referenced status/type vocabulary"
status: accepted
tags:
  - planning
  - traceability
amendments:
  - date: 2026-12-22
    by: sjames
    reason: 'Pointer to ADR-SYS-PLANITEM-002: PlanningItem priority and next ordering (GH #622)'
    kind: clarification
  - date: 2026-12-22
    by: sjames
    reason: 'Pointer to ADR-SYS-PLANITEM-003: PlanningItem acceptance criteria (GH #624)'
    kind: clarification
---

## Context

Syscribe models trace `Requirement → Architecture → Test`, but nothing in the model represents the
*work* of getting there — the day-to-day breakdown a team (or an LLM being guided through
development) actually executes, the shape a Jira epic/story/task or a GitHub issue hierarchy fills
today. That work currently lives entirely outside the model, in whatever external tracker a team
happens to use, disconnected from the traceability graph a `Requirement`'s `derivedFrom`/`satisfies`
already builds.

A concrete precedent for exactly this gap surfaced organically during the SysMLv2 submodel
feature's construction (`ADR-SYS-SYSMLV2-001`): a flat, session-scoped todo list
(`TaskCreate`/`TaskUpdate`/`TaskList`) drove a sequence of sub-agents through
implement → review → fix → verify → commit, repeated per requirement, with a human directing each
step. That list is ephemeral and un-versioned. `PlanningItem` is that same shape of thing made
durable, checked into git, and structurally part of the graph.

Two published lines of prior art were surveyed for the underlying mechanism:

- **Hierarchical Task Network (HTN) planning** — a task decomposes into subtasks until it bottoms
  out in *primitive actions*, which is the direct analogue of "each leaf node must result in some
  resultant evidence." Recent LLM-paired HTN work keeps decomposition symbolic and only invokes an
  LLM at decision points, which is the right posture for something meant to *guide* an LLM
  cheaply and auditably rather than re-plan from scratch at every step.
- **Graph of Thoughts** — exists specifically because a strict tree can't express *aggregation*
  (two subtasks feeding one piece of shared evidence, or one node with more than one parent). This
  was raised explicitly during scoping and **rejected**: see Decision 1.

## Decision

A new native, id-identified element type `PlanningItem` (`PI-*`), added to `ElementType` alongside
`Requirement`/`TestCase`/`ADR`/`Baseline` as a "dedicated handler" type — its own id pattern, its
own status/type vocabulary, its own validation rules — not a generic SysML usage.

Five sub-decisions, each with a rejected alternative:

1. **Strict single-parent tree, not a DAG.** A `PlanningItem` declares at most one `parent:`. A
   computed `children` reverse index mirrors `Requirement.derivedChildren`. *Rejected:* a DAG
   (multiple parents, shared/aggregated evidence) — the more theoretically complete structure per
   Graph-of-Thoughts, but explicitly decided against: it complicates the reverse index, the
   leaf-detection rule (a node needs *all* parents' completion states to reason about), and the
   mental model, for a capability not asked for. If convergent work becomes a real need later, it's
   an additive change (an optional second parent-like field), not a breaking one.
2. **A new `achieves:` field, not a reuse of `satisfies:`.** A `PlanningItem` with no `parent:`
   (top-level) must set `achieves: [<Requirement id-or-qname>, ...]` — "this branch of work exists to
   achieve these requirements' goals." *Rejected:* reusing the existing `satisfies:` field, which
   architecture elements already use to target a `Requirement`. `satisfies:` carries real, specific
   validation machinery (`E312`–`E315`'s domain-matching, no-parent-assignment, and leaf-satisfaction
   rules), all scoped to architecture semantics. Overloading it for planning-item purposes risks
   either silently inheriting rules that don't apply or requiring type-based carve-outs sprinkled
   through that machinery. A distinct field costs one new name and keeps both concerns clean.
3. **Evidence is a list of duck-typed entries — `ref:` (element) or `path:` (file/doc) — each with
   an optional per-entry `rationale:` that waives that entry's own check.** *Rejected:* a `type:`
   discriminator tag on each entry (`type: element` / `type: file`) — this codebase's existing
   `features:`-list convention (the `Allocation` form's `allocatedFrom`/`allocatedTo` pair) already
   establishes duck-typing by which keys are present as the idiom, not an explicit tag, and
   `ref:`/`path:` are already mutually self-describing. The waiver mechanism directly mirrors the
   established `ffiRationale` pattern (`REQ-TRS-*`'s HW/SW freedom-from-interference check): a
   rationale string co-located with the thing it excuses, not a separate global suppression list.
   `ref:` evidence is deliberately **not** restricted to a fixed allowed-kind list (architecture
   elements / `TestCase` only) — it accepts any element the resolver can find, matching this
   codebase's general permissive-then-validate posture; a closed list is easy to under-specify
   (an `ADR`, a `ReviewRecord`, an `Allocation` are all legitimate evidence) and costly to widen
   later.
4. **Status and item-type vocabularies are taken verbatim from GitHub's own current defaults, with
   one considered addition.** `status:` is `todo | in_progress | blocked | done` — GitHub Projects'
   three built-in defaults (`Todo`/`In Progress`/`Done`) plus `blocked`, added because an LLM being
   guided step-by-step needs to distinguish "not started" from "can't proceed" and GitHub's bare
   default doesn't. `itemType:` is `bug | task | feature` — exactly GitHub's own current default
   Issue Types, unmodified. *Rejected:* a richer traditional PM taxonomy (`epic`/`spike`/`chore`
   added) — closer to some agile conventions, but the point of referencing GitHub specifically was
   fidelity to a vocabulary already familiar to anyone who's used GitHub Issues, not maximal
   expressiveness; the vocabulary is a plain string field, not a closed Rust enum, so extending it
   later needs no schema migration.
5. **Pure replacement — no `extRef` integration, no sync.** A `PlanningItem` does not read from or
   write to an external Jira/GitHub issue. *Rejected:* using the already-existing generic `extRef:`
   field for provenance linkage, or a bidirectional sync engine — both left for a genuinely separate
   future effort if ever needed; this feature's job is to be the source of truth outright, not to
   mirror one.

`appliesWhen:` — product-line gating — needs **no new decision or mechanism at all**. It is already
a universal, type-agnostic frontmatter field: `feature_model.rs`/`projection.rs`/`validator.rs`'s
`E209` check all read it off any `RawElement` with zero type filtering (confirmed independently
during the SysMLv2 `@SyscribeFeature` work, `ADR-SYS-SYSMLV2-001`). A `PlanningItem` implementing a
product-line feature simply sets `appliesWhen:` like any other element; `feature-check --deep`,
`projection`, and `configure` treat it identically to a native gate with zero solver changes.

## Rationale

- **Why is this in-scope for the traceability graph at all, rather than staying an external
  tracker concern?** Because "guide an LLM step-by-step through development" needs the guidance
  itself — what's next, what's blocked, what counts as proof of done — to be resolvable the same
  way every other cross-reference in this model resolves: by id/qname, checked by the same
  validator, visible in the same web UI and MCP surface. An external tracker can't participate in
  `derivedFrom`/`satisfies`/`verifies` resolution; a native element can.
- **Why single-parent over the more general DAG the research surfaced?** Simplicity that matches
  an existing, already-battle-tested precedent (`Requirement.derivedFrom` + `derivedChildren`) beats
  generality nobody asked for. The single genuinely compelling DAG use case — one piece of evidence
  serving two different leaves — is still expressible today: nothing stops two different
  `PlanningItem`s from independently listing the same `ref:`/`path:` evidence entry: that's evidence
  *reuse* by value, not a graph-structural convergence, and it needs no DAG at all.
- **Why hold this to schema + validation only, no MCP tools yet?** The MCP server's existing
  guarded-write surface (`WRITE_TOOLS`: `create_element`/`update_element`/`move_element`/
  `delete_element`/`apply_changes`/`suspect_accept`) already lets any element type, including a new
  one, be created/updated/moved/deleted with zero new code — a `PlanningItem` gets a working,
  guarded write path for free the moment it's a recognised `ElementType`. A `next_actionable_item`-
  style tool that actively drives an agent loop is a materially different, larger piece of work
  (closer to what LangGraph does at runtime) and is deliberately deferred until the schema itself
  has been used and proven.

## Addendum: `blockedBy:` (REQ-TRS-PLANITEM-007)

`REQ-TRS-PLANITEM-000` already named "dependency" as something this feature exists to make
resolvable in-graph, alongside breakdown and completion evidence, but no field ever implemented
it — `status: blocked` could be declared with nothing saying *what* it's blocked on. Found and
closed as a direct follow-on, not a course correction: a `blockedBy:` field, resolved exactly like
`evidence.ref:` (any element, unrestricted by kind — an undecided `ADR` or an external dependency
is as legitimate a blocker as another `PlanningItem`), with a cycle-detection posture matching
`parent:`. Deliberately **not** required to be non-empty when `status: blocked` (unlike
`evidence:` on a `done` leaf) — being blocked is a transient working state that needs no proof,
only completion does; a stale `blockedBy:` left over after `status:` moves on is instead a warning,
not an error, since the two fields are independently author-maintained.

## Addendum: `assignedTo:` (REQ-TRS-PLANITEM-008)

A `PlanningItem` may declare `assignedTo: <username>` — a Unix-style username, format-checked
unconditionally — optionally checked for roster membership against a `[users]` table declared once
per project in `.syscribe.toml`, mapping each username to its display name, rather than accepting
any string or introducing a new `type: User` model element.

- **Config-declared roster over a new element type.** *Rejected:* a native `User` element
  (`id`, `name`, …), which would let `assignedTo:` resolve through the ordinary cross-reference
  machinery like `parent:` does. Rejected because a user is organizational metadata, not part of
  the traceability graph this format exists to model — adding an element type for it would put a
  person in the same namespace as requirements, tests, and architecture for no traceability
  benefit, and would need its own id scheme, file, and directory placement for what is, in every
  project this was scoped against, a short, rarely-changing list better declared once in config
  (the same reasoning `[ids.prefixes]` and `[repos]` already establish for other project-wide,
  non-traceability configuration).
- **Unix-style username shape, checked unconditionally, not gated by roster configuration.**
  Refined mid-implementation from an initial "any string" design: a `PlanningItem` field standing
  in for a person's identity benefits from the same well-known, restrictive shape a real system
  account name has (`^[a-z_][a-z0-9_-]{0,31}$`, matching `useradd`/`adduser`'s own default policy)
  — lowercase, no spaces, no punctuation beyond `_`/`-`. This check is independent of whether
  `[users]` is configured at all, unlike roster *membership*: a value that isn't even
  username-shaped (a display name typed directly into `assignedTo:`, stray whitespace, mixed case)
  is a defect regardless of whether a roster exists yet to check it against, the same way an
  id-pattern check doesn't wait for anything else to be true first.
- **`[users]` maps username → display name, over a flat `ids`-only array.** Refined from an
  initial flat-array design once "the actual [display] name can be specified in the .syscribe
  config" was confirmed as a real requirement, not a deferred nice-to-have: `[users]` is a plain
  `<username> = "<display name>"` table (`HashMap<String, String>` — no nested per-user sub-table),
  the minimal shape that satisfies both "ids must be declared" and "the display name lives in
  config, not in every frontmatter file that assigns work." `show` resolves and prints the display
  name alongside the raw username when available.
- **A malformed `[users]` key is a config-level warning (`W309`) and is excluded from the roster,
  not a hard failure of the whole table.** Mirrors `[ids.prefixes]`/`W046`'s exact posture: one
  badly-formed entry in a project's own configuration shouldn't take down every other, well-formed
  entry's checking — the malformed one is reported and ignored, not silently accepted nor allowed
  to break the rest.
- **Single scalar over a list (multi-assignee).** *Rejected:* GitHub Issues' own multi-assignee
  model, which `status`/`itemType` otherwise pattern themselves on verbatim. `assignedTo:` mirrors
  `parent:`'s single-scalar shape instead — one person accountable, not a set — since the concrete
  ask was "assignable to *a* user." Widening to a list later is additive, not breaking, if a real
  multi-assignee need surfaces.
- **Roster membership dormant when `[users]` is unconfigured, error (not warning) once it isn't.**
  Matches the opt-in posture every other `.syscribe.toml`-configured table already uses in this
  codebase (`[repos]`, `[ids.prefixes]`, `[matchers]`, …): a project that hasn't declared a roster
  is simply not using that half of the feature (format checking still applies regardless — see
  above). Once a roster *is* declared, an undeclared value is graded as an error, not a warning
  (unlike `blockedBy:`'s staleness `W308`) — there is no legitimate "reference something not yet
  declared" case analogous to staged deferral; an unrecognised assignee is a typo or an out-of-date
  roster, either way a defect worth blocking on.

## Addendum: inline `questions:`, and steps as child items (GH #436; REQ-TRS-PIQ-*, REQ-TRS-PISTEP-001)

Issue #436 asked for structured `steps:` and `questions:` on a `PlanningItem`, because work breakdown
and the decisions awaiting an answer lived as prose tables in the body, where their status could not
be queried, validated or rolled up. The two halves are decided differently.

**Steps are child `PlanningItem`s — no new field.** A step is a unit of work with a status, evidence,
an owner and possible blockers, which is exactly what a child item already is (Decision 1), with the
machinery already built: `E719` on a `done` leaf, `blockedBy:`, `claim`, `W311`. A second, weaker
way to say "this item has parts" would duplicate that and give nested-YAML merge conflicts that one
file per unit avoids. *Rejected:* an inline `steps:` list, with or without per-step evidence — with
evidence it is a child item re-spelled; without it, it is a checklist the tree already provides. What
was missing is a way to *see* the breakdown, so a read-only `steps <PI>` view (and MCP `steps`) renders
the children as a tree with a derived roll-up. The parent's status is **not** derived from its
children and no rule ties them together; the view shows disagreement as a hint only.

**Questions are inline, in a `questions:` list on the item.** A question is not a unit of work: it
is a decision that must be answered before work can proceed, and it belongs to the item it blocks.
Each entry is `{id, text, recommended?, status, answer?, answeredBy?, answeredAt?}` with `status`
`open | answered | deferred`. *Rejected:* (a) a proposed `ADR` plus `blockedBy:` — free, but an ADR
per "which port?" is ceremony; an inline question can be *promoted* to an ADR when it becomes a real
decision; (b) a new element type — referenceable by many items, but a new type, id family and
catalogue for a case nobody asked for. A question is therefore **private to its item**: it has a
local id (`Q1`, `Q2`, …), is addressed as `PI-X#Q1` in messages, and is not a cross-reference target.

- **Detection is structural.** The tool reads the `questions:` field; it never infers a question from
  prose. `questions` lists them across the model, `list PlanningItem --open-questions` and `show`
  surface them, and `validate` checks them. A body with a "Questions" heading but an empty
  `questions:` is an opt-in `validate --hints` finding (`I913`), not a guess at content.
- **Open questions do not make an item `blocked`.** `blockedBy:` stays for dependencies; the two are
  independently author-maintained, as `blockedBy:` and `status:` already are.
- **`done` with an `open` question is a warning (`W317`), not an error.** Unlike a `done` leaf with no
  evidence (`E719`, a correctness defect), an unanswered question may be a deliberate deferral;
  `status: deferred` is the explicit way to say so and raises nothing.
- **`questions:` on any other element type is a warning (`W318`), not silence.** The field is only meaningful on a `PlanningItem`, so elsewhere it is ignored; but a decision recorded on the wrong element would then vanish from `questions` and from every gate without a trace. A warning keeps it visible, and the fix is local — move it to the `PlanningItem` that owns the decision. *Rejected:* ignoring it silently, which is how a typo'd or misplaced field loses information.
- **Malformed entries are errors** (`E724` entry not a mapping or missing `id`/`text`, `E725` duplicate
  id, `E726` status outside the vocabulary, `E727` `answered` with no `answer`), since a question the
  tool cannot read is a question nobody sees.
- **`answeredBy` is an opaque actor id, `answeredAt` a free timestamp string** — the posture
  `claimedBy`/`claimedAt` already take — written by `set <PI> question.answer`, never required.
- **Writes go through `set`** (`question.add`, `question.answer`, `question.defer`), which patches
  the entry in place keeping comments and order, and through a guarded MCP `question` tool; the
  generic MCP `update_element` replaces a whole list and would invite losing entries.

## Consequences

- A model with no `PlanningItem` elements is completely unaffected.
- The leaf-evidence rule (`REQ-TRS-PLANITEM-006`) is severity-graded by status, not a blanket leaf
  check: a leaf `PlanningItem` not yet `status: done` raises nothing (evidence is proof of
  completion, not a prerequisite for starting); once `status: done`, at least one non-waived
  evidence entry is required, or it's an error — claiming done with no proof is a correctness
  defect, not a soft, time-bound gap the way an unassigned-but-still-`approved` leaf `Requirement`
  is (`W300`).
- **Explicitly out of scope**, tracked as follow-on only if a concrete need arises: MCP tools that
  actively drive an LLM through a `PlanningItem` graph (`next_actionable_item`, `mark_evidence`,
  etc.), a formal state-machine-backed status model (reusing the existing HSM feature instead of a
  plain string enum), and any Jira/GitHub sync or `extRef` convention specific to planning items.

## Addendum (2026-12-22): priority

PlanningItem priority and the order in which `next` offers items are decided in
ADR-SYS-PLANITEM-002 (GH #622): an optional `priority: urgent | high | medium | low`, an effective
priority inherited through `blockedBy:`, parent-to-child and unmet non-PlanningItem blockers, and
`next` ordered by effective priority before today's resumable-then-id order.

## Addendum (2026-12-22): acceptance criteria

Per-item acceptance criteria and criterion-tagged evidence are decided in ADR-SYS-PLANITEM-003
(GH #624): an optional `acceptance:` list of `A<n>` criteria, `criterion:` on an `evidence:`
entry, and `E737` for a `done` item with a criterion that no evidence meets. `E719` is unchanged.
