---
type: Requirement
id: REQ-TRS-MCP-008
name: "Write tools are guarded by dry-run, a validation delta, and a referential-integrity commit gate"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: Decisions::MCPServerADR
tags:
  - mcp
  - write
---

Every MCP write tool (`create_element`, `update_element`, `move_element`, `delete_element`, and
`apply_changes`) shall implement a common write-guard protocol so an LLM can propose a change,
inspect its effect, and only then commit it.

## Guard protocol

- **`dry_run` defaults to true.** A call without an explicit `dry_run: false` shall compute the
  effect of the change in memory and **not** modify the disk. Disk shall be byte-for-byte
  unchanged after any `dry_run` call.
- **Validation delta.** Every write call (dry-run or commit) shall return the change to the
  validation state it would cause — the set of newly introduced and newly resolved findings —
  computed by comparing validation before and after the would-be change, partitioned into
  `newErrors`/`resolvedErrors`/`newWarnings`/`resolvedWarnings`. The error lists shall contain
  **every** validator error the change introduces or resolves, not only those that gate the
  commit; each error entry shall carry a boolean `gating` that is `true` exactly for the codes
  the commit gate refuses on (below) and `false` otherwise.
- **Location independence.** The candidate shall be validated in a copy staged so that a path
  relative to the model root that leaves it (a `[plantuml] style_file = "../…"`, a
  `sourceFile:`/evidence `path:` of `../…`, a `[repos]` peer) resolves to the same file it does
  for the real tree — as a sibling of the model root, falling back to the system temp dir only
  when the parent is not writable — and finding messages that name the candidate root shall be
  normalised to the real root, so a finding present both before and after the change cancels
  out of the delta rather than appearing as one new and one resolved finding. The staging
  directory shall be removed after every call.
- **Referential-integrity commit gate.** A commit (`dry_run: false`) shall be refused, returning
  the delta and `written: false`, if the change would break referential integrity — i.e. leave a
  cross-reference (`supertype`, `typedBy`, `redefines`, `subsets`, `references`, `crosses`,
  `verifies`, `derivedFrom`, `satisfies`, `allocatedFrom`/`allocatedTo`, a `plant:` definition, a
  user-defined `links:` target, a PlanningItem `parent`, `achieves` or `blockedBy` entry, a
  requirement's `breakdownAdr`) resolving to no element, where no such dangling reference was there
  before the change (built-in stdlib types and an element of a loaded `[repos]` peer count as
  resolving) — reported as an `EREF` entry in `newErrors`, unless an explicit override is
  configured (`SYSCRIBE_MCP_ALLOW_NEW_ERRORS=1`). The user-defined link-type errors
  (`E630`–`E636`) gate the same way. So does a reference on a gated field that resolves to the
  wrong kind of element (GH #603): `E104` (`verifies:` not a native Requirement), `E105`
  (`derivedFrom:` not a native Requirement), `E235` (a Configuration's `derivedFrom:` base not a
  Configuration), `E311` (`breakdownAdr:` not an ADR), `E711` (`parent:` not a PlanningItem) and
  `E715` (`achieves:` not an achievable kind); and a PlanningItem `evidence[].ref` with no
  `rationale:` that resolves to nothing (`E716`), while a waived entry raises nothing and commits.
  A `blockedBy:` entry citing a question (`PI-X#Q1`, `REQ-TRS-PLANITEM-007`) resolves when the item
  has that question. An element named by an unwaived `evidence[].ref` is a referrer for
  `delete_element`, like one named by a gated field. The refusal's `reason` names the first gating error. A batch
  (`apply_changes`) is judged as a whole, so a reference to an element an earlier operation of the
  same batch creates resolves (GH #594). The gate intentionally targets graph corruption
  rather than every validator `Error`: incremental authoring of incomplete drafts (e.g. a stub
  requirement whose normative body is not yet written, which the full validator flags `E012`)
  must remain creatable; such errors are reported in the delta with `gating: false` but do not
  block. Only a code that means "this reference points at the wrong thing or at nothing" gates.
  The web write routes share this gate, and the CLI `set` refuses every error it would introduce,
  so the three write paths agree on these codes. Whole-model validator warnings introduced or resolved by the change are
  surfaced in `newWarnings`/`resolvedWarnings` for context but do not block.
- **Store rebuild.** After a successful commit the in-memory store shall be rebuilt so
  subsequent reads reflect the change.
