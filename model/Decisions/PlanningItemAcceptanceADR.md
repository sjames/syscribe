---
type: ADR
id: ADR-SYS-PLANITEM-003
name: "PlanningItem acceptance criteria: an optional acceptance: list of A<n> criteria, evidence entries that name the criterion they prove, and a done item held to every criterion"
status: proposed
tags:
  - planning
  - agents
  - cli
  - mcp
---

## Context

GH #624 (Syscribe 0.66.0). A `PlanningItem` often asks for several things: "an L1 test case for each
of the six PduR services, the package table, the README". `E719` holds a `done` leaf to one
non-waived, resolving `evidence:` entry. The merge commit is enough. An item that delivered five of
the six things passes `done`, and nothing in the model says which part each entry proves or which
parts the item had to deliver.

The issue gives the reason this belongs in the model: agents report work as complete when a part is
missing, and a reviewer has to find the missing part. The same failure is the second one Anthropic
reports for long-running coding agents: a later session "would look around, see that progress had been
made, and declare the job done", or marked features done before they were tested. Their remedy is a
list of what must pass, written before the work starts, which the working agent may only mark and
may not edit or remove ("It is unacceptable to remove or edit tests"). With the list in the item,
`validate` finds the gap, whichever harness runs the agent.

### What exists today

| Piece | Behaviour (0.66.0) |
|---|---|
| `evidence:` | Duck-typed entries `ref:` / `path:` / `commit:` (+ `repo:`), each with an optional `rationale:` that makes it a waiver (`REQ-TRS-PLANITEM-005`, `REQ-TRS-PICOMMIT-001/002`). `E716`/`E717`/`E728` for an unwaived entry that does not resolve. A `ref:` to a PlanningItem resolves whatever that item's status. |
| `E719` | A **leaf** at `status: done` needs one non-waived, resolving entry. A waiver never counts (`planning_evidence::missing_proof` says why). Composites are not checked: "its completion is a function of its children". Inactive entries in a projected variant do not count (`projection.rs`). |
| `done <PI>` / MCP `done_check` | Read-only checklist: `steps`, `questions`, `blockers`, `evidence` (`E719`/`W310` on a candidate copy with `status: done`), `validate`, `gates`, `trace-code`, `status` (handoff). Never writes. |
| `require_before_done` | `[agents]` policy: `evidence` refuses `set status=done` (and a `done` create or update) that would leave `E719` (`agent_policy::check_done_after`). |
| `questions:` | Inline `{id: Q<n>, text, …}`, private to the item, cited as `PI-X#Q1` in prose (`req_items`, `W092` dangling, `W093`/`W094`) and in `blockedBy:` (GH #595). `set question.add` allocates the next free `Q<n>`. `E724`–`E727` malformed, `W318` on another type, `I913` a *Questions* heading with no field. |
| `req_items` | Citation grammar `ELEM#frag`: digits = item number, `Q<n>` = question, lowercase slug = anchor. `PI-X#A1` matches the citation regex but is classified as nothing today (an uppercase fragment is not a slug), so it is ignored, not reported. |
| `set evidence.add` | `ref=` / `path=` / `commit=` [`repo=`] [`rationale=`]; refuses what `validate` would report; the same target already present is a reported no-op. |
| MCP | No evidence tool: `update_element` / `apply_changes` replace the whole `evidence:` list. `field_spec("evidence", "list<{ref|path|commit, repo?, rationale?}>")`. A guarded write is refused on `EREF`, `GATED_TARGET_ERRORS` (incl. `E716`) and `GATED_VALUE_ERRORS` (`E729`). |
| Requirements and TestCases | A `Requirement` states the product's obligations, with item anchors `{#slug}`; a `TestCase` verifies them in Gherkin. `W310` already holds a `done` item to the verification of what it `achieves:`. |

### Practice elsewhere

| Tool | Where "what this item must deliver" lives | Checked? |
|---|---|---|
| GitHub | Markdown task lists (`- [ ]`) in the issue body, counted as "n of m tasks"; for tracked units of work, sub-issues (up to eight levels), which replaced the retired tasklist blocks (April 2025). | No: a box is ticked by hand, and nothing links a ticked box to proof. |
| Jira | Acceptance criteria per work item, usually in the description or a custom field or checklist app; a team-wide Definition of Done applies to every item. Atlassian: "to complete the story, both the DoD and acceptance criteria must be met". | By convention and plug-ins (checklist apps can block a transition). |
| Linear | Checklists in the description, convertible to sub-issues ("Create sub-issue(s) from selection"). | No. |
| Agent harnesses (Anthropic, long-running agents) | A JSON feature list written by an initializer agent, every entry `passes: false`; a coding agent may only change `passes`, after testing. | By the harness, per project. |

Two distinctions carry over. A **criterion is not a unit of work**: GitHub and Linear keep the two apart
(a task-list line versus a sub-issue), and this model already does (a child `PlanningItem` is the unit
of work, `ADR-SYS-PLANITEM-001` addendum on steps). And **acceptance criteria are per item, the Definition
of Done is per project**: here the per-project bar is the existing one (`E719`, `W310`, `[planning]`
gates, `require_before_done`, the stereotype gates `done` runs). None of the tools ties a criterion to
the proof of it, which is what the issue asks for.

## Decision

1. **An optional `acceptance:` list on `PlanningItem`.** Each entry is `{id, text}`:
   - `id` is `A<n>` (`A1`, `A2`, …), local to the item, the same shape as a question's `Q<n>`
     (open question 3). `set <PI> acceptance.add text=…` allocates the next free number and an id is
     never reused for another criterion, so `A2` keeps its meaning when `A1` is removed.
   - `text` is free prose saying what the item must deliver. It is not a requirement: it states a
     deliverable of this work ("each PduR service has an L1 TestCase"), not a property of the product.
     A criterion that is a product obligation belongs in a `Requirement` the item `achieves:`, where
     `W310` already checks it (open question 9). Citations in `text` (`REQ-X#slug`, `PI-Y#Q2`) are
     checked like citations in the body (`W092`).
   - `E734`: `acceptance:` is not a list of mappings, or an entry lacks `id` or `text`, or its `id` is
     not `A<n>`. `E735`: two entries share an `id`. `W335`: `acceptance:` on an element that is not a
     `PlanningItem` is ignored there and warned about, as `W318` does for `questions:`.
   - An item without `acceptance:` keeps exactly today's rules.
2. **An optional `criterion:` on an evidence entry: one id or a list.** It says which criteria the
   entry proves. It goes on any form (`ref:`, `path:`, `commit:`), with or without `rationale:`.
   - `E736`: a `criterion:` that is not an `A<n>` string or a list of them, or that names an id the
     item's `acceptance:` does not define (including an item with no `acceptance:`). The message lists
     the defined ids.
   - An evidence entry without `criterion:` stays allowed on an item with `acceptance:`, and raises
     nothing: a merge commit is proof of the item as a whole (open question 6).
3. **A criterion is met** when at least one evidence entry names it and that entry
   - is not waived and resolves, by the test `E719` uses, except that a `ref:` naming a
     `PlanningItem` counts only when that item is `done` (open question 5); or
   - is waived (carries a non-empty `rationale:`), as the issue proposes. The waiver is shown wherever
     the criterion is shown (open question 4).
   In a projected variant an entry that is inactive does not count, as for `E719`.
4. **A `done` item that declares `acceptance:` must meet every criterion: error `E737`.** The rule
   applies to a leaf and to a composite alike, because declaring `acceptance:` is the item's own claim
   of what it delivers (open question 2). A composite's criteria are usually met by its steps:
   `ref: PI-X-012` with `criterion: A1`, counted when `PI-X-012` is `done`. Criteria are never
   aggregated from children: each child's own criteria are checked on the child. `E737` is an error
   for the reason `E719` is: claiming `done` without the proof is a correctness defect. `E719` itself
   is unchanged, so a leaf whose criteria are all waived still needs one non-waived, resolving entry.
   The message names each unmet criterion with its text, and says when its only entries are
   unresolved ones.
5. **`done <PI>` gains an `acceptance` check.** `skip` when the item has no `acceptance:`; `pass`
   "all 3 criteria met (A3 waived: <rationale>)"; `fail` listing each unmet criterion with its text.
   The `evidence` check keeps `E719`/`W310`, and the `validate` check excludes `E737` on the item, as it
   excludes `E719`, so the failure is counted once. `done --json` lists unmet criteria in `missing`.
   `[agents] require_before_done = ["evidence"]` refuses `done` on `E737` as it does on `E719`.
6. **`set`:**
   - `set <PI> acceptance.add text=<t>` appends `{id: A<next>, text}`.
   - `set <PI> evidence.add ref=… | path=… | commit=… criterion=A1[,A2]` writes `criterion:` (a
     scalar for one id, a flow list for several). An id the item does not define is refused with
     `E736`'s message and nothing is written. When an entry with the same target is already present,
     the criteria are added to that entry instead of the reported no-op of today, so existing evidence
     can be attributed without hand-editing.
   - `--dry-run`, `--by`, `--reason` and `--commit` apply as for every `set` operation.
7. **MCP.** The `PlanningItem` field spec gains `acceptance: list<{id: A<n>, text}>` and `criterion?`
   on the `evidence` entry. No new tool: `update_element` and `apply_changes` write both fields (open
   question 8). `E734`, `E735` and `E736` join the errors that refuse a guarded write: none of them is
   an incomplete draft, and an unreadable or mistyped criterion silently lets an item pass with a part
   missing. `E737` does not gate a write, as `E719` does not; `require_before_done` covers it.
8. **An agent may add criteria but may not remove or reword one** (open question 7). Under the
   `[agents]` policy, a write by an agent that drops an `acceptance:` entry or changes its `text` is
   refused, with the message saying a person removes or rewords a criterion; `id` order and additions
   are free, and a move is exempt (as for link reviews, `check_content` / `check_change`). This is the
   rule the harness practice above relies on: the worker marks the list, it does not edit it.
9. **Citations `PI-X#A1`.** `req_items` gains a criterion part: `A<n>` after a PlanningItem id or
   qualified name is a criterion. `check-ref PI-X#A1` resolves it (printing the text and whether it is
   met), and a dangling one is `W092` like `PI-X#Q9`. A criterion is not a `blockedBy:` target (wait
   on the item; `E720` as today), and not a `traceBaselines:` key.
10. **Display.**
    - `show <PI>` lists the criteria with their state (`met`, `waived`, `unmet`) and the entries
      naming each, then the evidence entries that name no criterion.
    - `context <PI>` prints the criteria under "Acceptance", first, as what the item must deliver, with
      their current state, so an agent sees the bar at the start and after a context reset.
    - `steps <PI>` shows `acceptance 2/3` on a node that declares criteria; `steps --json` carries
      `acceptance: [{id, text, state, evidence: [<entry label>]}]`.
    - `next` is unchanged: criteria change no candidate and no order.
    - `list PlanningItem --json` carries `acceptance: {total, met, waived}` for an item that declares
      criteria.
11. **Hint.** `validate --hints` raises `I914` for a PlanningItem whose body has an *Acceptance
    criteria* (or *Definition of done*) heading, or a Markdown task list (`- [ ]`), while
    `acceptance:` is empty, as `I913` does for questions. Nothing is inferred from prose.
12. **Discoverability** (the project checklist): `syscribe template PlanningItem` shows a commented
    `acceptance:` block and a `criterion:` on an evidence entry; `help PlanningItem`,
    `help --search acceptance`, `help tasks` ("state what a work item must deliver"), `explain` for
    `E734`–`E737`/`W335`/`I914`, the agent guide (write criteria before starting; attribute each piece
    of evidence; never remove a criterion you could not meet, ask), spec §23 (a new §23.13 and the
    A.2 field index), `prompts/spec/validation.md`, `docs/validation/rules.md` and
    `docs/model-guide/agent-harnesses.md`.

### Examples

A leaf item with three criteria, one met by a TestCase, one by a file, one waived:

```yaml
# model/Planning/PduR/PI-PDUR-004.md
---
type: PlanningItem
id: PI-PDUR-004
name: Model the PduR routing services
status: done
parent: PI-PDUR-001
acceptance:
  - id: A1
    text: "Each PduR service in REQ-PDUR-010 has an L1 TestCase"
  - id: A2
    text: "The package page lists every specification item"
  - id: A3
    text: "The README names the PduR configuration"
evidence:
  - ref: TC-PDUR-011
    criterion: A1
  - ref: TC-PDUR-012
    criterion: A1
  - path: model/Requirements/PduR/_index.md
    criterion: A2
  - path: README.md
    criterion: A3
    rationale: "The README section moves to PI-PDUR-009 (owner, PI-PDUR-001#Q2)"
  - commit: "3f9c2a1"
---
```

`validate` raises nothing: `A1` and `A2` are met by resolving entries, `A3` by a waiver, and the commit
is the non-waived, resolving entry `E719` needs. `show` and `done` print `A3 waived: The README section
moves to PI-PDUR-009 (owner, PI-PDUR-001#Q2)`. Remove the `path: model/Requirements/PduR/_index.md`
entry and `validate` reports:

```text
E737 model/Planning/PduR/PI-PDUR-004.md: PlanningItem PI-PDUR-004 is `status: done` but criterion A2
     ("The package page lists every specification item") has no evidence — add it with
     `syscribe set PI-PDUR-004 evidence.add path=<file> criterion=A2`
```

A composite whose criterion is met by a step:

```yaml
# model/Planning/PduR/PI-PDUR-001.md
---
type: PlanningItem
id: PI-PDUR-001
name: PduR model
status: in_progress
achieves: [REQ-PDUR-001]
acceptance:
  - id: A1
    text: "Every routing service is modelled and has an L1 TestCase"
evidence:
  - ref: PI-PDUR-004
    criterion: A1
---
```

`A1` is met once `PI-PDUR-004` is `done`. Before that, `check-ref PI-PDUR-001#A1` prints the text and
`unmet (PI-PDUR-004 is in_progress)`, and setting `PI-PDUR-001` `done` raises `E737`.

## Consequences

- A model with no `acceptance:` on any PlanningItem is unaffected: no new finding, no change to
  `done`, `steps`, `next` or `set evidence.add` without `criterion=`.
- `REQ-TRS-PLANITEM-006` (`E719`, leaves only, waivers never count) is unchanged. The new rule is a
  second, opt-in-by-declaration bar beside it, and `REQ-TRS-PLANITEM-005`'s duck-typed entry gains one
  optional key.
- `set evidence.add` changes behaviour in one case: the same target with `criterion=` merges the
  criteria into the existing entry instead of reporting a no-op. Without `criterion=` it is unchanged.
- `require_before_done` and `done` read one more rule. A project that gates on them holds every item
  with criteria to all of them.
- Agents working under `[agents]` can no longer narrow an item by deleting a criterion; they record
  a question (`question.add`) or a waiver instead, and a person decides.
- The citation grammar gains `A<n>` on a PlanningItem. A fragment such as `#A1` on a Requirement stays
  unclassified (it is not a slug), so no existing citation changes meaning.
- When this ADR is accepted, `ADR-SYS-PLANITEM-001` gets a pointer addendum recorded with
  `amendment.add`, as for `ADR-SYS-PLANITEM-002`.

## Alternatives considered

- **Criteria as child PlanningItems (sub-issues).** Already possible and right for a unit of work with
  its own owner and status. *Rejected as the answer to this issue:* six child files to say "and update
  the README" is the weight GitHub users objected to when tasklists became sub-issues, and the parent's
  own claim of what it delivers would still not be recorded. Criteria and steps coexist: a criterion
  may be met by a step (decision 4).
- **A Markdown task list in the body**, parsed for `- [x]`. *Rejected:* a ticked box is not proof, the
  body is prose the tool does not read for structure (`I913` precedent: detect, never infer), and
  Anthropic reports models are more likely to overwrite Markdown than structured data.
- **Status on each criterion** (`status: met`, the harness's `passes: true`). *Rejected:* it is a
  second, hand-maintained claim beside the evidence, and goes stale the way a ticked box does. The
  state is computed from the evidence that names the criterion.
- **The criterion names its evidence** (`acceptance: [{id, text, evidence: [...]}]`) instead of the
  evidence naming the criterion. *Rejected:* it splits evidence across two lists, breaks `E719`,
  `W319`, `W320`, `W321`, `log --item` and every reader of `evidence:`, and one entry proving two
  criteria would be written twice.
- **A child-side link** (`fulfils: PI-X#A1` on the step, upstream per §12.1). *Rejected:* the step does
  not hold the parent's criteria, and the parent's `evidence:` already points down to its proof; one
  place to look per item is simpler for a reviewer.
- **Criteria taken from the achieved requirements' items** (`REQ-X#slug` as criteria). *Rejected:*
  the deliverables of a work item (a TestCase, a README section, a migration) are not the product's
  obligations; `W310` already holds a done item to the verification of what it achieves.
- **A project-wide Definition of Done in `.syscribe.toml`.** *Not in scope:* the existing gates
  (`E719`, `W310`, `[planning]`, `require_before_done`, stereotype gates) already are the per-project
  bar; this ADR adds the per-item one.
- **Slug ids (`{#readme}`) for criteria.** *Not chosen as recommended* (open question 3).

## Open questions

1. **Field name.**
   - (a) `acceptance:` (the issue) **— recommended**: short, and `criterion:` on the entry reads
     naturally.
   - (b) `acceptanceCriteria:` — Jira's term in full, longer in every item.
   - (c) `doneWhen:` — plain, but not the term any tracker uses.
2. **Which items the criterion rule (`E737`) applies to.**
   - (a) Any `done` item that declares `acceptance:`, leaf or composite; criteria not aggregated
     from children **— recommended**: the declaration is the item's own claim; a composite meets it
     through its steps.
   - (b) Leaves only, as the issue and `E719` say; a composite's `acceptance:` is display only.
   - (c) Leaves only, and a composite's criteria are the union of its children's (aggregation).
3. **Criterion id grammar.**
   - (a) `A<n>`, allocated by `acceptance.add`, never reused **— recommended**: the same shape as
     `Q<n>`, short in `criterion:` lists, no collision with Requirement anchors (lowercase slugs).
   - (b) A lowercase slug (`readme`), as Requirement item anchors are: meaningful, but each must be
     invented, and `PI-X#readme` needs PlanningItem anchors added to the citation rules.
   - (c) Either form.
4. **A criterion whose only evidence is waived.**
   - (a) Met, as the issue proposes; shown as `waived` with its rationale in `show`, `steps`, `done`
     and `check-ref` **— recommended**, together with decision 8 for who may remove a criterion.
   - (b) Met only when the waiver's `rationale:` cites an owner decision (an answered question
     `PI-X#Qn`, a `ReviewRecord`), as `W325` asks of a scope-change amendment; otherwise a warning.
   - (c) Never met: a dropped criterion is removed from `acceptance:` (by a person, decision 8).
5. **A `ref:` to a PlanningItem as criterion evidence.**
   - (a) Counts only when that item is `done` **— recommended**: otherwise a composite meets its
     criterion the moment it names an unfinished step.
   - (b) Counts when it resolves, as for `E719` today.
   - (c) As (a), and `E719` is changed the same way (a separate behaviour change for every model).
6. **Evidence with no `criterion:` on an item that declares `acceptance:`.**
   - (a) Allowed and silent **— recommended**: a merge commit or a review record proves the whole item.
   - (b) An opt-in `[planning] require_criterion = true` warning on each such entry.
   - (c) Always a warning.
7. **Who may remove or reword a criterion.**
   - (a) A person only, under the `[agents]` policy: an agent's write that drops an entry or changes
     its `text` is refused; additions are free **— recommended**.
   - (b) Anyone; changes are visible in `log <PI>` and review.
   - (c) An agent may change criteria until the item leaves `todo`, then only a person.
8. **MCP surface.**
   - (a) `update_element` / `apply_changes` with the field spec, `E734`–`E736` gating, decision 8
     guarding removal **— recommended**: no new tool, so the schema size (`ADR-SYS-MCP-003`) is unchanged.
   - (b) A guarded `acceptance` tool (`add`, `attach evidence`) like `question`, so no client
     replaces a whole list.
9. **Relation to Requirements.**
   - (a) Criteria are free prose about deliverables; citations in them are checked (`W092`);
     the agent guide says to put product obligations in a Requirement **— recommended**.
   - (b) As (a), and `lint-docs` flags a criterion containing `shall` as a probable requirement.
   - (c) No guidance; any text.
10. **Form of the record.**
    - (a) This ADR stays its own decision; `ADR-SYS-PLANITEM-001` gets a pointer addendum recorded
      with `amendment.add` on acceptance **— recommended** (the `ADR-SYS-PLANITEM-002` precedent).
    - (b) An addendum inside `ADR-SYS-PLANITEM-001`.

## Sources

- Anthropic Engineering, "Effective harnesses for long-running agents" — feature list in JSON, every
  entry `passes: false`, agents only change `passes`, premature "done":
  <https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents>
- GitHub changelog, "GitHub Issues & Projects – February 18th update" (tasklist blocks retired
  2025-04-30, sub-issues the replacement):
  <https://github.blog/changelog/2025-02-18-github-issues-projects-february-18th-update/>
- GitHub Docs, "About tasklists":
  <https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/about-tasklists>
- GitHub community discussion, "Sub-issues Public Preview" (sub-issues heavy for simple tracking):
  <https://github.com/orgs/community/discussions/148714>
- Atlassian, "Acceptance criteria":
  <https://www.atlassian.com/work-management/project-management/acceptance-criteria>
- Atlassian, "What is a definition of done?" ("both the DoD and acceptance criteria must be met"):
  <https://www.atlassian.com/blog/jira/8-steps-to-a-definition-of-done-in-jira>
- Linear Docs, "Parent and sub-issues" (checklist to sub-issues):
  <https://linear.app/docs/parent-and-sub-issues>
