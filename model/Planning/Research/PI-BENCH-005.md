---
type: PlanningItem
id: PI-BENCH-005
name: "Benchmark baseline run and write-up"
status: in_progress
itemType: task
parent: PI-BENCH-001
tags:
  - research
  - benchmark
questions:
  - id: Q1
    text: Which models should the baseline cover? Run bench/run.py --agent-cmd once per model, with --results outside the repository, and hand over each scores.json for the write-up.
    recommended: Sonnet 5.5 and Haiku 5.5 through claude -p
    status: open
    answerBy: human
evidence:
  - path: repo:docs/research/authoring-benchmark.md
  - path: repo:docs/research/benchmark-runs/2026-12-16
---

`docs/research/authoring-benchmark.md` (`REQ-TRS-BENCH-005`). The owner runs the baseline, because it calls a paid model: the page describes the method first, and the results are added once a run exists.
