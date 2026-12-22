---
type: Requirement
id: REQ-TRS-PLANITEM-015
name: "A PlanningItem may declare acceptance: criteria, each an A<n> id and a text, checked by validate"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
---

A `PlanningItem` shall accept an optional `acceptance:` list whose entries are `{id, text}`: `id` is
`A<n>` (`A` followed by one or more digits), local to the item, and `text` states one deliverable of
the item (GH #624, `ADR-SYS-PLANITEM-003` decision 1).

1. {#malformed} An `acceptance:` that is not a list of mappings, or an entry without a non-empty `id`
   or `text`, or an `id` that is not `A<n>`, shall be error `E734`, naming the entry.
2. {#duplicate} Two entries of one item with the same `id` shall be error `E735`, naming the id.
3. {#other-types} `acceptance:` on an element that is not a `PlanningItem` shall be ignored there and
   shall raise warning `W335` naming the element.
4. {#citations} Citations in an entry's `text` (`REQ-X#slug`, `PI-Y#Q2`, `PI-Y#A1`) shall be checked
   as citations in the body are, so a dangling one is `W092`.
5. {#unchanged} An item without `acceptance:` shall raise no finding that it does not raise in
   Syscribe 0.66.0.
6. {#hint} `validate --hints` shall raise `I914` for a PlanningItem whose body has a heading
   *Acceptance criteria* or *Definition of done*, or a Markdown task-list line (`- [ ]` or `- [x]`),
   while `acceptance:` is absent or empty.
7. {#discover} `syscribe template PlanningItem` shall show a commented `acceptance:` block and a
   `criterion:` key on an evidence entry, and `help PlanningItem`, `help --search acceptance`,
   `help tasks`, `explain` for `E734`, `E735`, `E736`, `E737`, `W335` and `I914`, the agent guide, spec
   §23.13 and the validation catalogues (`prompts/spec/validation.md`, `docs/validation/rules.md`)
   shall describe the field.

## Rationale

`E719` accepts one resolving entry as proof that an item is done, so an item that delivered five of
six parts passes (GH #624). The list states what the item has to deliver, in the item, before the work
starts. The `A<n>` shape follows `Q<n>` for questions.
