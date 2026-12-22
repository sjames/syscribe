---
type: Requirement
id: REQ-TRS-PLANITEM-018
name: "set adds acceptance criteria and attributes evidence to them; MCP writes are gated on E734, E735 and E736"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
  - cli
  - mcp
---

Syscribe shall write acceptance criteria and their evidence through checked commands
(`ADR-SYS-PLANITEM-003` decisions 6 and 7).

1. {#acceptance-add} `syscribe set <PI> acceptance.add [id=<A<n>>] text=<t>` shall append `{id, text}`
   with `id` the given one or, without `id=`, the next `A<n>` above every id the item uses, and shall
   refuse an empty `text`, an `id` that is not `A<n>` or is already in use, or an element that is not a
   `PlanningItem`, with exit 1 and nothing written.
2. {#evidence-criterion} `syscribe set <PI> evidence.add ref=<r>|path=<p>|commit=<c> criterion=<A1>[,<A2>…]`
   shall write `criterion:` as a scalar for one id and as a list for two or more, and shall refuse an
   id the item's `acceptance:` does not define with `E736`'s message, exit 1 and nothing written.
3. {#merge} When an entry with the same target is already present, `evidence.add` with `criterion=`
   shall add the named ids to that entry's `criterion:` and leave every other key of the entry
   unchanged; without `criterion=` the 0.66.0 no-op shall stay.
4. {#preserve} Each of these operations shall leave every byte outside the edited list unchanged, and
   shall accept `--dry-run`, `--by`, `--reason` and `--commit`.
5. {#mcp-spec} The MCP field specification of `PlanningItem` shall list `acceptance` as
   `list<{id: A<n>, text}>` and `criterion?` on the `evidence` entry.
6. {#mcp-gate} A guarded write (MCP, web API, `apply_changes`) that introduces `E734`, `E735` or `E736`
   shall be refused.

## Rationale

`set` checks a value before it is written, so a mistyped criterion never reaches the file. Merging
into an existing entry lets an agent attribute evidence it already recorded. A malformed or mistyped
criterion lets an item pass with a part missing, so it gates a write as `E729` and `E716` do.
