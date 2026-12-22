---
type: ADR
id: ADR-SYS-PLANITEM-002
name: "PlanningItem priority: an optional priority: in GitHub's own Urgent/High/Medium/Low vocabulary, an effective priority inherited from the open work that waits on an item, and next ordered by it"
status: proposed
tags:
  - planning
  - agents
  - cli
  - mcp
---

## Context

GH #622 (Syscribe 0.66.0). `next` (CLI) and the MCP tool `next_item` answer "what should I work on?".
They offer unclaimed `in_progress` items first, then every other candidate by id
(`workflow::next`, `REQ-TRS-NEXT-001`). Nothing in the model says that one item matters more than
another. A new urgent item is offered after every older one, and so is an item that much other work
waits for.

A project can already record a priority as a stereotype tagged value, check it with `enumValues`, and
find it with `list --where 'meta.<Def>.<key>=high'`. `next` cannot order by it. Every agent harness
then sorts the candidates itself, and two harnesses on one model can choose differently. The owner's
orchestrator does this today with a tagged value and a loop over `blockedBy:` until nothing rises.

### What exists today

| Piece | Behaviour (0.66.0) |
|---|---|
| `next` / `next_item` | Offers `todo`/`in_progress` items that are unclaimed (or whose claim expired, `ADR-SYS-HARNESS-001` decision 3), leaves or composites whose steps are all `done` (`REQ-TRS-NEXT-002`), with every `blockedBy:` met and no open question reserved to a person. Sort: `resumable` (unclaimed `in_progress`) first, then `id` as a string. Every other item is listed under "Not offered" with a `kind`. `next_item` is in the MCP `planning` profile (`ADR-SYS-MCP-003`). |
| `blockedBy:` | Permissive resolution (any element, `REQ-TRS-PLANITEM-007`), or a question citation `PI-X#Qn`. A blocker is met when it is a `done` PlanningItem, an `accepted` ADR, an `implemented`/`verified` Requirement, any other element with a closing status, or a cited question that is `answered`/`deferred` (`workflow::blocker_met`). `E720` dangling, `E721` cycle, `W308` non-empty while `status` is not `blocked`. |
| `parent:` | Single-parent tree (`E712` cycle). `next` never offers a composite with open steps; it offers the steps. |
| `set` | `SCALAR_FIELDS` (`itemType`, `assignedTo`, …); the value is checked by validating a candidate copy before writing. |
| `list` | `--status`, `--open-questions`, `--where custom.<k>…`/`meta.<Def>.<k>…`. |
| `steps <PI>` | The child tree with a roll-up; `--open`, `--depth`, `--json`. |
| `priority:` key | Already a typed frontmatter field: an **integer** scheduling priority on a software `PartDef`/`Part` (`REQ-TRS-BUD-004`, `E691`), a value-reference attribute (`REQ-TRS-ATTRREF-001`), shown in the design report. On any other type it is `W047` today, so a PlanningItem carrying `priority:` is already flagged. |

### Vocabularies in use

`ADR-SYS-PLANITEM-001` decision 4 takes `status:` and `itemType:` verbatim from GitHub's defaults, so a
priority vocabulary should be checked against GitHub first.

| Tool | Default priority values (most pressing first) | Unset |
|---|---|---|
| GitHub issue fields (GA 2026-07) | Priority single-select created by default: **Urgent, High, Medium, Low** | allowed (no value) |
| GitHub Projects templates / community | `P0`, `P1`, `P2` single-select in some templates and many repositories (e.g. Apache Beam) — a convention, not the default field | — |
| Jira | Highest, High, Medium, Low, Lowest; default Medium | — |
| Linear | Urgent, High, Medium, Low; plus "No priority" (API numbers 1–4, 0 = none) | "No priority" |
| GH #622 proposal | urgent, high, normal (default), low | = normal |

GitHub's own default is Urgent/High/Medium/Low. Linear uses the same four words, and Jira uses Medium as
its default. `normal` appears in none of the three, and `P0`–`P3` is a convention GitHub does not ship.

## Decision

1. **An optional `priority:` on `PlanningItem`, in GitHub's default vocabulary.** The values are
   `urgent | high | medium | low`, lowercase, as `status:` is (`in_progress`). Absent means "not
   triaged" and ranks as `medium`. A value outside the vocabulary is the new error `E729` with a
   did-you-mean hint (`normal` → `medium`, `p0` → `urgent`). It is the GH #622 proposal with
   `normal` renamed `medium` (open question 2). The key stays `priority:`: on a `PartDef`/`Part` it
   remains the integer scheduling priority, and on a PlanningItem it is this enum. A key whose meaning
   depends on the element type already exists (`status:`). On every other type `priority:` stays
   `W047`. *Rejected:* a project-chosen tagged value (Alternatives considered).
2. **The effective priority is inherited from the open work that waits on an item.** It is computed
   and never written, and it never lowers an item's own priority.
   - **Open:** a PlanningItem whose `status` is not `done`. `todo`, `in_progress` and `blocked` are all
     open. A `blocked` item is the usual case of waiting.
   - **Waits on:** item W waits on item B when
     - B is named in W's `blockedBy:` (by id or qualified name), and B is a PlanningItem that is not
       `done`; or
     - B is a child of W (`parent: W`) and B is not `done`, because a composite cannot close
       before its steps are done and `next` offers the steps, not the composite (open question 3); or
     - W's `blockedBy:` names an element E that is not a PlanningItem and is not met
       (`blocker_met` is false), and B is an open PlanningItem whose `achieves:` names E. An undecided
       ADR is the usual case: the work that decides it is a PlanningItem that achieves the ADR
       (`E715` allows ADR targets in `achieves:`) (open question 4).
   - A met blocker raises nothing: the item no longer waits for it. A `blockedBy:` entry that cites a
     question (`PI-X#Qn`) raises nothing: answering a question is not work that `next` offers. An
     unresolved entry (`E720`) raises nothing.
   - **Effective priority** of B is the highest own priority of B and of every open item from which
     B can be reached over "waits on" edges, directly or transitively. Items that are not open never
     take part, neither as waiters nor as items on the path.
   - **Cycles** (`E721` for `blockedBy:`, `E712` for `parent:`) need no extra rule or finding. The
     computation is a maximum over a reachability closure, so it terminates on any graph. Every item
     in a cycle gets the highest own priority of the cycle and of everything that waits on it.
   - **Raised by:** when the effective priority is higher than the item's own, `raisedBy` names the
     origin: the open item whose own priority is the effective one and that is nearest (fewest
     edges), ties broken by id. `raisedVia` lists the items on that path, from the origin to the
     item, the item itself not included. When nothing raises an item, both are null.
3. **`next` offers the most pressing item first.** The candidates are sorted by effective priority
   (`urgent` first), then by today's order (`resumable` first, then `id`) (open question 5). The
   candidate set is unchanged: priority never makes an item with an unmet blocker, a live claim, open
   steps or a question waiting on a person a candidate. It changes only the order.
4. **`next --json` and `next_item` carry the priority.** Each candidate and each skipped item gains
   `priority` (own, or null when absent), `effectivePriority` (always one of the four values),
   `raisedBy` (id or null) and `raisedVia` (list or null). The text output shows the effective
   priority beside the status, with "raised by PI-X" when it differs from the own priority. The MCP
   tool gains no parameter, so its schema size (`ADR-SYS-MCP-003`) is unchanged.
5. **`set`, `list`, `steps`, `show` and `context` show it, and `list` filters on it.**
   - `set <PI> priority=<level>` (added to `SCALAR_FIELDS`). The candidate copy is validated, so a
     bad value is refused with `E729` before anything is written.
   - `list PlanningItem --priority <level>[,<level>]` keeps items whose **own** priority is one of
     the levels (`medium` also matches an absent one), as `--status` matches what is written.
     `list --json` carries `priority` and `effectivePriority` (open question 7).
   - `steps <PI>` marks a node whose effective priority is not `medium` (`[high]`, or
     `[urgent, raised by PI-X]`), and `steps --json` carries both fields.
   - `show` and `context` print the own and the effective priority and `raisedBy`.
   - The MCP `field_spec` for PlanningItem gains `priority` with its enum. `update_element`
     needs no change, since the guarded write refuses `E729`.
6. **Claims, `W311`, `done` and the policy are unchanged.** Priority changes no rule of `claim`,
   `release`, claim expiry, `W311` or `done <PI>`, and grants no permission (open question 6).
7. **Discoverability** (the project checklist): `syscribe template PlanningItem` shows a commented
   `priority:` line; `help PlanningItem`, `help --search priority`, `help tasks` ("pick the most
   pressing work"), `explain E729`, the agent guide, spec §23 (a new §23.12 and the A.2 field index),
   `prompts/spec/validation.md`, `docs/validation/rules.md` and `docs/model-guide/agent-harnesses.md`.

### Examples

An urgent fix waits on a low-priority refactoring, which is a composite with one open step:

```yaml
# model/Planning/Release/PI-REL-012.md
---
type: PlanningItem
id: PI-REL-012
name: Fix the watchdog reset on cold start
status: blocked
itemType: bug
priority: urgent
achieves: [REQ-WDG-004]
blockedBy: [PI-REL-007]
---
```

```yaml
# model/Planning/Release/PI-REL-007.md — a composite, own priority low
---
type: PlanningItem
id: PI-REL-007
name: Split the boot sequence into stages
status: in_progress
priority: low
achieves: [REQ-BOOT-002]
---
```

```yaml
# model/Planning/Release/PI-REL-008.md — the open step of PI-REL-007, no priority of its own
---
type: PlanningItem
id: PI-REL-008
name: Move clock setup into stage 1
status: todo
parent: PI-REL-007
---
```

`PI-REL-012` waits on `PI-REL-007` (`blockedBy:`), which waits on its step `PI-REL-008` (`parent:`).
`next` does not offer `PI-REL-012` (blocked) or `PI-REL-007` (open step). It offers `PI-REL-008`
ahead of every `high`, `medium` and `low` item:

```json
{
  "id": "PI-REL-008", "status": "todo", "kind": "work",
  "priority": null, "effectivePriority": "urgent",
  "raisedBy": "PI-REL-012", "raisedVia": ["PI-REL-012", "PI-REL-007"]
}
```

When `PI-REL-012` is done, nothing raises `PI-REL-008` any longer, and it returns to `medium` (its
absent own priority) without any file being edited.

## Consequences

- A model with no `priority:` on any PlanningItem gets exactly today's `next` order: every item is
  `medium`, and the tie-break is today's sort.
- `REQ-TRS-NEXT-001` is `approved` and says "unclaimed `in_progress` items first, then by id". When
  this ADR is accepted it needs an `amendments:` entry (`kind: scope-change`, `ref:` the owner's
  decision) naming the new primary key, or a successor requirement.
- The effective priority costs one reverse-reachability pass over the open PlanningItems per `next`
  call, linear in items plus `blockedBy:`/`parent:`/`achieves:` edges. `next` already resolves every
  blocker.
- Two harnesses on one model choose the same item, because the order is the tool's and not the
  harness's.
- A project that already keeps a priority as a tagged value migrates once: `set <PI> priority=…` per
  item, or a scripted rewrite. The tagged value keeps working for `list --where`.
- `priority:` gains a second meaning by element type. `explain E691` and `explain E729` both say
  which meaning applies where.

## Alternatives considered

- **A `.syscribe.toml` setting naming a tagged value for `next` to order by** (the issue's
  alternative), e.g. `[planning] priority = "meta.Triage.priority"` with an ordered value list.
  *Rejected (open question 1):* every project must define a stereotype, an `enumValues` list and a
  value order before `next` can use it. The vocabulary then differs per project, so an agent guide,
  a template and `explain` cannot name the values. `set` has no checked path to a tagged value. And
  the same question gets an answer in each project rather than once.
- **`P0`–`P3`.** Used in many repositories and in some GitHub Projects templates. *Rejected:* it is
  not GitHub's default field (Urgent/High/Medium/Low is), the numbering runs against the order
  (a lower number is more pressing), and an LLM writing a value is less likely to confuse
  `urgent` with `low` than `P0` with `P3`.
- **The proposal's `normal`.** *Rejected:* it matches neither GitHub nor Jira nor Linear, all of
  which say Medium; `ADR-SYS-PLANITEM-001` chose familiar vocabulary over new words.
- **A numeric rank or manual order** (Jira Rank, the order of a GitHub Projects view). *Rejected:* a
  total order must be renumbered on every insertion, which gives merge conflicts when several agents
  add items, and it carries no meaning a person can review in one file.
- **No inheritance, own priority only.** *Rejected:* a `high` item then waits behind the `low` work
  that blocks it, which is the problem GH #622 reports.
- **Writing the inherited priority into the blocker's file.** *Rejected:* it goes stale as soon as
  the waiting item is done or re-prioritised, and it would make `next` write, which `REQ-TRS-NEXT-001`
  forbids.
- **Inheritance through `blockedBy:` only** (the issue's proposal 3). *Not chosen as recommended:*
  `next` never offers a composite with open steps, so a priority on a composite, or a blocker that is
  a composite, would reach no item `next` can offer (open question 3).

## Open questions

1. **Field or tagged value.**
   - (a) A native `priority:` field on PlanningItem (Decision 1).
   - (b) A `[planning] priority = "meta.<Def>.<key>"` setting plus an ordered value list; no new field.
   - (c) Both: the native field, and (b) as a fallback read when the field is absent.

   *Recommended: (a).* One vocabulary that the template, `set`, `explain` and the agent guide can name;
   (c) gives two sources for one fact and a rule for which wins.
2. **Vocabulary.**
   - (a) `urgent | high | medium | low`, absent = `medium` — GitHub's default Priority field,
     lowercased.
   - (b) `urgent | high | normal | low`, default `normal` — the GH #622 proposal.
   - (c) `p0 | p1 | p2 | p3`.
   - (d) (a) plus an explicit `none`, as Linear's "No priority".

   *Recommended: (a).* It follows the precedent of `ADR-SYS-PLANITEM-001` decision 4 (GitHub's own
   default, verbatim), and Jira and Linear use the same middle word. An absent value already says
   "not triaged", so (d) adds a value with no new meaning.
3. **Edges of "waits on".**
   - (a) `blockedBy:` to an open PlanningItem only (the issue's proposal 3).
   - (b) (a), plus parent → open child.
   - (c) (b), plus child → parent (a step raises its composite).

   *Recommended: (b).* `next` offers steps, not composites with open steps, so without the parent edge a
   priority set on a composite, or reached through a composite blocker, never changes what `next`
   offers. (c) raises a composite whose priority `next` does not use while it has open steps, and it
   would let one urgent step raise all its siblings through the parent.
4. **A blocker that is not a PlanningItem** (an ADR, a Requirement, another element; or a question
   `PI-X#Qn`).
   - (a) Raises nothing: only PlanningItems carry a priority.
   - (b) Raises the open PlanningItems whose `achieves:` names the unmet blocker; a cited question
     raises nothing.
   - (c) (b), and a cited question raises the item that owns the question.

   *Recommended: (b).* An undecided ADR is the case `REQ-TRS-PLANITEM-007` names, and the work that
   decides it is a PlanningItem that achieves it. (c) raises an item whose own work does not answer the
   question, and an answer is not something `next` offers (`questions` lists open questions).
5. **Order within the candidates.**
   - (a) Effective priority, then `resumable`, then id (Decision 3).
   - (b) `resumable`, then effective priority, then id: started work is always finished first.
   - (c) (a), with the own priority before `resumable` (an item urgent in its own right before one only
     raised to urgent).

   *Recommended: (a).* It is the issue's rule ("within one priority keeps today's order"), and an
   urgent item should not wait behind an unrelated started `low` item. (c) puts the blocker of urgent
   work behind unrelated urgent work, although finishing the blocker is what lets the waiting urgent
   item start.
6. **Interaction with `claim`, `W311` and the agent policy.**
   - (a) None: priority only orders `next`.
   - (b) (a), and `claim` notes when a more pressing unclaimed candidate exists.
   - (c) (a), and a `[agents]` policy key reserving some levels (e.g. setting `urgent`) to a person,
     as `human_only_status` does for statuses.

   *Recommended: (a) now.* (b) and (c) are additive later. (c) only matters once agents are seen
   raising their own items; the commit attribution (`--by`, `log`) already shows who set a priority.
7. **`list` and `steps` filtering.**
   - (a) `list PlanningItem --priority <levels>` on the own priority; both fields in `--json`; `steps`
     shows but does not filter.
   - (b) As (a), but `--priority` matches the effective priority.
   - (c) As (a), plus `--effective-priority <levels>` and `steps --priority <levels>`.

   *Recommended: (a).* `--priority` matches what is written, as `--status` does; `next` is the view
   of the effective priority. (c) can be added once a need appears.
8. **Form of the record.**
   - (a) This ADR, accepted as its own decision; `ADR-SYS-PLANITEM-001` gets a one-line addendum
     pointing to it, recorded with `amendment.add kind=clarification`.
   - (b) On acceptance, the Decision is copied into `ADR-SYS-PLANITEM-001` as "Addendum: `priority:`
     (GH #622)", as `blockedBy:` and `assignedTo:` were; this ADR is then withdrawn and the
     requirements' `breakdownAdr:` move to `ADR-SYS-PLANITEM-001`.
   - (c) As (b), but this ADR stays as the record of the alternatives and is marked `superseded`.

   *Recommended: (a).* `ADR-SYS-PLANITEM-001` is `accepted`, and every later edit to it now needs an
   amendment record (`REQ-TRS-AMEND-*`). A separate ADR keeps the alternatives and open questions as
   reviewed, and the requirements can keep pointing at it.

## Sources

- GitHub Docs, "Managing issue fields in your organization" — the default Priority field and its
  options Urgent, High, Medium, Low:
  <https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/managing-issue-fields-in-your-organization>
- GitHub changelog, "Issue fields are now generally available" (2026-07-02):
  <https://github.blog/changelog/2026-07-02-issue-fields-are-now-generally-available>
- Linear Docs, "Priority" — No priority, Low, Medium, High, Urgent: <https://linear.app/docs/priority>
- Atlassian, "Defining priority field values" (Jira: Highest, High, Medium, Low, Lowest):
  <https://confluence.atlassian.com/adminjiraserver0913/defining-priority-field-values-1353588157.html>
- Apache Beam, "GitHub Issue Priorities" (a P0–P3 convention): <https://beam.apache.org/contribute/issue-priorities>
