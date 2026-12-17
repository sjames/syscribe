# LLM-Assisted Modeling

`GUIDE · LLM WORKFLOW`

Syscribe is designed to be written by an LLM and checked by the validator. The LLM handles the creative work of turning a description into a structured model; the validator is the ground truth on every rule. Neither alone is sufficient — but together they produce a correct, traceable model faster than either a human or a tool could alone.

This page explains the full workflow, from loading the prompt to generating diagrams. It suits writing a whole model from a description. To build a project step by step with an agent connected over MCP, see [Start a project with an agent](new-project.md).

---

## Getting the Prompt

The prompt is embedded directly in the validator binary. An LLM with shell access can load it without any additional setup:

```bash
syscribe --agent-instructions
```

This prints the complete generation prompt to stdout — all instructions, schemas, examples, and checklists. Pipe it wherever you need it:

```bash
# Into a file for editing before pasting
syscribe --agent-instructions > prompt.md

# Or read it directly into a Claude Code session
syscribe --agent-instructions | pbcopy
```

The prompt and the validator are always in sync: `--agent-instructions` is embedded at compile time from `prompts/create-model.md`.

The prompt covers the core authoring workflow and, near the top, tells the agent how to **discover the rest from the installed binary** rather than guess: `syscribe help` (command index), `syscribe help <command>`, `syscribe spec <section>` (including `behaviour`, `evidence`, `diagrams` and `variability`, which print the model-guide pages), `template <type>`, and over MCP `describe_type` and `explain_finding`. A test (`agent_prompt_covers_every_command`) fails when a command is added without a row in the prompt's CLI tables, and another checks that every `spec` section the prompt names exists.

---

## Two Modes

### Mode A — New Model

Use when creating a model from scratch. Fill in the context block at the top of the prompt:

```
Mode: NEW MODEL

System name:       Autonomous Inspection Drone
System short code: AID
Domain:            unmanned aerial vehicle for infrastructure inspection

Top-level stakeholder goals:
  - The UAV shall complete inspection missions without operator intervention
  - The UAV shall not cause injury to persons or property

Architecture elements:
  - FlightController (software)
  - GPSReceiver (hardware)
  - BatteryPack (hardware)
  - GroundControlStation (system)

Key interfaces:
  - Command uplink / telemetry downlink between FC and GCS
  - Power bus between battery and avionics

Safety concerns:
  - Battery depletion during flight
  - Loss of command link
```

### Mode B — Change Request

Use when the model already exists and you need to add, modify, or deprecate elements. Provide the existing IDs so the LLM cannot accidentally create duplicates:

```
Mode: CHANGE REQUEST

Change request title: Add redundant IMU requirement

Change description:
  A second IMU is being added for redundancy. We need a new hardware
  requirement covering dual-IMU cross-checking and a HIL test case.

Change type:
  [x] New derived requirement(s) under an existing parent

Existing Requirement IDs in use:
  REQ-AID-SAFE-000, REQ-AID-FC-001, REQ-AID-SAFE-001

Existing ADR IDs in use:
  ADR-AID-SAFE-001, ADR-AID-PERF-001

Existing TestCase IDs in use:
  TC-AID-FC-001, TC-AID-SAFE-001

Elements affected by this change:
  - Requirements::FaultTolerantFCReq  (REQ-AID-FC-001, approved, reqDomain: software)
  - AID::Avionics::FlightController   (domain: software, satisfies: [REQ-AID-FC-001])
```

Get the existing IDs from the validator output:

```bash
syscribe -m model/ 2>/dev/null | grep -E 'REQ-|TC-|ADR-'
```

---

## Incremental Validation Workflow

The prompt instructs the LLM to **validate after every batch of files**, not at the end. The LLM runs the CLI itself, reads the output, fixes errors in the same response, and only moves to the next batch when the current one is clean.

### The eight batches

| Batch | Contents | Errors to watch |
|---|---|---|
| 1 — Skeleton | `syscribe init` when there is no model yet (root `_index.md` + `.syscribe.toml`), then the other `_index.md` package files | None expected |
| 2 — Architecture elements | PartDef, ItemDef, PortDef, InterfaceDef, ActionDef, Part, Port | E303 (`domain` invalid), E315 (cross-domain supertype), E110/E111 (unresolved `supertype`/`typedBy`) |
| 3 — ADRs | All `ADR` elements — must exist before Requirements cite them | E300 (bad ID pattern), E301 (missing fields), E304 (bad status) |
| 4 — Requirements | Parent Requirements first, then children | E310 (missing `breakdownAdr`), E311 (unresolved `breakdownAdr`), E103 (bad `derivedFrom`) |
| 5 — TestCases | One per leaf Requirement | E011 (no gherkin), E013 (empty `verifies`), E102 (unresolved `verifies`) |
| 6 — Satisfaction links | Add `satisfies:` to architecture elements | E114 (unresolved `satisfies`), E312 (parent in satisfies), E313 (domain mismatch) |
| 7 — Allocations | `Allocation` elements for cross-domain binding | E502/E503 (unresolved from/to) |
| 8 — Diagrams | `Diagram` elements — after all model elements exist | E400 (no mermaid block), W402 (unresolved shape ref), W403 (bad edge endpoint) |

### What this looks like in practice

The LLM writes a batch, runs the validator, and shows the result inline before continuing:

```
Writing Batch 3 — ADRs...

[new: model/Decisions/SafetyDecompADR.md]
---
type: ADR
id: ADR-AID-SAFE-001
name: "Decompose safety goal into fault-detection and safe-landing sub-requirements"
status: accepted
---
...

Running: syscribe -m model/

## 2. Validation Findings
> All validation rules pass — 0 errors, 0 warnings.

✓ 0 errors — continuing to Batch 4.
```

If there are errors, the LLM fixes them in the same response before declaring the batch done.

### Target state

```
0 errors
0 warnings — or only advisory warnings you have reviewed and accepted
(standard-library types such as ScalarValues::* resolve built-in and raise nothing)
```

---

## Tracking the Work Itself — `PlanningItem`

The eight batches above are a plan for building the model; `PlanningItem` (`ADR-SYS-PLANITEM-001`, format spec §23) is how that plan — and any later change request — can be made durable and checked into the model itself, instead of living only in an ephemeral session-scoped todo list. It's the same shape of thing as a GitHub issue hierarchy: a strict single-parent tree (`parent:`), a top-level item states which `Requirement`(s) it `achieves:`, and a leaf item claiming `status: done` needs at least one resolving `evidence:` entry (a `ref:` to a real element, or a `path:` to the code/test that proves it) before the validator will accept it.

This is optional — nothing about the eight-batch workflow requires it. It's most valuable for a multi-session or multi-agent effort, where "what's left, what's blocked, what counts as proof of done" needs to survive between sessions the same way the model itself does. This repository's own `model/Planning/` tracks its own feature work this way (see e.g. `PI-HPLE-001` and its children); `examples/planning-item/` is a complete standalone worked example.

<!-- syscribe-example: expect E719 reason="the evidence path is illustrative and absent on disk, so the done item has no resolving evidence in isolation" -->
```yaml
# model/Planning/MyFeature/PI-MYFEATURE-001.md — one PlanningItem per unit of work
---
type: PlanningItem
id: PI-MYFEATURE-001
name: "Add the thing"
status: done
itemType: feature
achieves: [REQ-MYFEATURE-001]
evidence:
  - path: "repo:crates/syscribe-model/tests/myfeature.rs"
---
```

Prefer `syscribe set`/`claim`/`release` over hand-editing these fields once a `PlanningItem` exists:

```bash
syscribe -m model/ set PI-MYFEATURE-001 evidence.add path=crates/syscribe-model/tests/myfeature.rs
syscribe -m model/ set PI-MYFEATURE-001 status=done   # refuses a typo'd enum value outright; on a
                                                      # PlanningItem this also warns (non-blocking) if
                                                      # an achieves: Requirement isn't actually verified
                                                      # yet (W310), instead of that surfacing later,
                                                      # buried in a full-model `validate` run
```

For a multi-agent effort specifically, `claim`/`release` make "is anyone already on this?" answerable without reconstructing it from `git status` or an orchestrator's own memory of what it dispatched:

```bash
syscribe -m model/ claim PI-MYFEATURE-001 --by agent-session-01VRUS   # refuses if claimed by someone else
syscribe -m model/ release PI-MYFEATURE-001                           # on completion or handoff
```

Two simultaneously-active (`in_progress` or claimed) `PlanningItem`s that overlap by `achieves:`
or an `evidence[].path` raise `W311` on the next `validate` — the same signal, surfaced
automatically even if `claim` was skipped.

When an agent is blocked on a decision, it records the question on the item instead of guessing
(`set <PI> question.add text="…" [recommended=…]`). Some decisions belong to a person — a product
owner — and the model can say so: a question with `answerBy: human` (or every question, when
`.syscribe.toml` sets `[agents] human_only_answers = true`, unless it says `answerBy: any`) is refused
to an agent's `question.answer` and to every MCP write tool, and `validate` raises `W323` when git
history shows an agent wrote its answer anyway. `syscribe questions --json` gives each question's
`answerBy` and, once committed, who wrote the answer (`answerProvenance`), so a script gating on owner
answers can trust them:

```yaml
questions:
  - id: Q1
    text: Ship the UART2 console in the release build?
    recommended: "no"
    status: open
    answerBy: human        # only a person answers this one
```

A project can make the link between planning and delivered work stricter with the opt-in `[planning]` table in `.syscribe.toml` (format spec §23.11). `require_testcase_evidence = true` warns (`W319`) on every `active` TestCase that no `PlanningItem`'s `evidence: - ref:` names — tested work that was never recorded against a plan. `syscribe coverage --json` lists the same set as `testCasesWithoutPlanningEvidence` whether or not the gate is on; accept an existing backlog with `validate --write-baseline` / `--baseline-file` and fail only on new gaps. A malformed `[planning]` entry is `W322`.

```toml
[planning]
require_testcase_evidence = true
```

The commit that delivered the work can be evidence too — `evidence: - commit: <sha>` (7–40 hex), resolved against the repository's history by `validate` (`E728` for a typo'd, rebased-away or ambiguous hash; skipped when the model is not in a git repository). Record it with `syscribe set <PI-id> evidence.add commit=<sha>`, list an item's commits with `syscribe log --item <PI-id>`; `steps --json` and `context` show each commit's full sha and subject. `[planning] require_commit_evidence = true` warns (`W321`) on a done leaf with no commit, and `check_commit_paths = true` warns (`W320`) when a commit touches none of the paths the item names.

---

## Diagram Generation

The prompt includes full diagram instructions. The LLM generates two kinds of diagrams, both embedded directly in the `.md` file body.

### Mermaid (preferred for traceability and flow)

Use `diagramKind: Mermaid` and embed a fenced mermaid block. No SVG authoring required. Best for: requirement derivation trees, architecture overviews, sequence interactions, state machine summaries.

````markdown
---
type: Diagram
name: RequirementTrace
diagramKind: Mermaid
subject: Requirements
---

Requirement derivation showing how stakeholder goals break into leaf requirements.

```mermaid
graph TD
  %% ref: REQ-AID-SAFE-000
  SAFE["REQ-AID-SAFE-000<br/>Safety Goal"]
  %% ref: REQ-AID-FC-001
  FC["REQ-AID-FC-001<br/>Fault Detection ≤ 50 ms"]
  %% ref: REQ-AID-LAND-001
  LAND["REQ-AID-LAND-001<br/>Safe Landing"]

  SAFE --> FC
  SAFE --> LAND

  style SAFE fill:#fce7f3,stroke:#ec4899
  style FC   fill:#fef3c7,stroke:#f59e0b
  style LAND fill:#fef3c7,stroke:#f59e0b
```
````

### Embedded SVG (preferred for BDD, IBD, StateMachine, Requirement)

Use `svgMode: inline` and embed a fenced `svg` block. The `shapes:` and `edges:` frontmatter document the diagram for traceability; the SVG is what the browser renders. The browser loads a shared symbol library (`_diagram-symbols.svg`) so the LLM can reference standard SysML symbols by id.

````markdown
---
type: Diagram
name: SystemBDD
diagramKind: BDD
svgMode: inline
subject: AID::AIDSystem
shapes:
  s-root: {ref: "AID::AIDSystem", kind: PartDef}
  s-fc:   {ref: "AID::Software::FlightController", kind: PartDef}
edges:
  e-comp: {source: s-root, target: s-fc, kind: composition}
---

Block Definition Diagram: top-level decomposition of AIDSystem.

```svg
<svg xmlns="http://www.w3.org/2000/svg" xmlns:sysml="urn:Syscribe:1.0"
     width="400" height="220" viewBox="0 0 400 220">

  <g id="s-root" sysml:ref="AID::AIDSystem" transform="translate(120,20)">
    <use href="#sym-PartDef" width="160" height="56"/>
    <text class="stereotype" x="80" y="14" text-anchor="middle">«part def»</text>
    <text class="label"      x="80" y="38" text-anchor="middle">AIDSystem</text>
  </g>

  <g id="s-fc" sysml:ref="AID::Software::FlightController" transform="translate(120,140)">
    <use href="#sym-PartDef" width="160" height="56"/>
    <text class="stereotype" x="80" y="14" text-anchor="middle">«part def»</text>
    <text class="label"      x="80" y="38" text-anchor="middle">FlightController</text>
  </g>

  <line id="e-comp" x1="200" y1="76" x2="200" y2="140"
        stroke="#333" stroke-width="1.5"
        marker-start="url(#arrow-composition)"/>
</svg>
```
````

### Available SVG symbols

The symbol library provides standard SysML shapes the LLM can reference directly:

| Symbol | Use for |
|---|---|
| `#sym-PartDef` | PartDef and Part blocks |
| `#sym-requirement` | Native Requirement blocks |
| `#sym-testcase` | TestCase blocks |
| `#sym-state` | State nodes (rounded rect) |
| `#sym-initial` | Initial pseudostate (filled circle) |
| `#sym-final` | Final state (bullseye) |
| `#sym-boundary` | IBD system boundary frame |
| `#sym-port` | Port squares on block borders |
| `#sym-actor` | Actor (stick figure) |

Arrow markers: `#arrow-open` · `#arrow-filled` · `#arrow-inherit` · `#arrow-composition` · `#arrow-aggregation` · `#arrow-flow`

---

## Change Request Patterns

The prompt includes seven named patterns. Specify which one applies and the LLM knows exactly which files to create, update, and deprecate — and what side-effects to check.

| Pattern | When to use |
|---|---|
| **A — New stakeholder goal** | A new top-level obligation (regulatory change, new stakeholder) |
| **B — Add derived requirements** | Split an existing parent into verifiable leaf requirements |
| **C — Decompose a leaf** | An existing leaf requirement must become a parent |
| **D — Status progression** | Advance a requirement: `draft → review → approved → implemented → verified` |
| **E — Replace a requirement** | Scope or text changes significantly; new ID, retire the old one |
| **F — Supersede an ADR** | A prior architectural decision is reversed or refined |
| **G — Add an architecture element** | A new hardware or software element satisfies existing requirements |

Pattern C (decompose a leaf) is the most impactful — it cascades to `satisfies:` lists, TestCase `verifies:` entries, and possibly the old TestCase status. The prompt walks through every step automatically.

---

## Tips for Better Results

**Use an LLM with tool access.** Claude Code can run the validator directly between batches, read the output, and fix errors in the same turn — no manual copy-paste. The prompt is written for this mode.

**Give concrete IDs.** List every existing `REQ-*`, `TC-*`, and `ADR-*` ID in the Mode B context block. The LLM cannot discover them otherwise and will invent IDs that collide (error E101).

**Paste the full error line.** The validator format is `Code | File | Message`. The code tells the LLM which rule; the message tells it which element. Both matter.

**Ask for one pattern at a time.** A change request mixing Pattern B and Pattern G works, but separating them produces easier-to-review output.

**Check links manually.** The validator catches every broken cross-reference, but a logically wrong link — a `satisfies:` pointing to the wrong requirement — is not a validator error. Those are your responsibility to review.

**Diagrams go in Batch 8.** Shapes and edges reference model elements, so diagrams must be written after all elements exist. The LLM knows this from the prompt; if you ask for a diagram earlier, remind it to defer.
