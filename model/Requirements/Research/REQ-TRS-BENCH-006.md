---
type: Requirement
id: REQ-TRS-BENCH-006
name: "The benchmark harness shall run a SysML v2 control arm, scored by the same scorer, with a reader ceiling"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BENCH-001]
breakdownAdr: ADR-SYS-BENCH-001
tags:
  - research
  - benchmark
---

With `--arm sysml`, `bench/run.py` **shall**:

1. lay out the output directory with a root `_index.md` and a `sysml/_index.md` that sets
   `sysmlSubmodel: true`, before the agent runs;
2. add to the prompt, after the instructions of `REQ-TRS-BENCH-004`, a section that asks for
   structure and behaviour as SysML v2 text under `sysml/` and only `Requirement`, `TestCase` and
   `ADR` as Markdown;
3. score the output with `bench/score.py` unchanged, and record `arm` per task and per run;
4. record, per task, `markdownStructure`: the qualified names of the elements the agent wrote as
   Markdown whose type is not `Package`, `Requirement`, `TestCase` or `ADR`, and name their count
   in `summary.md`.

With `--arm syscribe` (the default) the harness **shall** behave as `REQ-TRS-BENCH-004` states.

`bench/sysml_ceiling.py` **shall** read the upstream file list of each EPL task from
`bench/tasks-epl/NOTICE`, put those files from a given SysML-v2-Release checkout under a
`sysmlSubmodel:` package laid out as in item 1, and score it against the task's reference.

`bench/score.py` **shall** score SysML v2 content that Syscribe reads like the same content
written as Markdown (`REQ-TRS-BENCH-003`); in particular, a connection end qualified by its
owner's qualified name is compared relative to the owner, an owned attribute's `value:` is a
value claim of the owner, and a named connection usage that is also its owner's `connections:`
entry is one connection claim.
