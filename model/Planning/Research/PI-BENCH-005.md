---
type: PlanningItem
id: PI-BENCH-005
name: "Benchmark baseline run and write-up"
status: done
itemType: task
parent: PI-BENCH-001
tags:
  - research
  - benchmark
questions:
  - id: Q1
    text: Which models should the baseline cover? Run bench/run.py --agent-cmd once per model, with --results outside the repository, and hand over each scores.json for the write-up.
    recommended: Sonnet 5.5 and Haiku 5.5 through claude -p
    status: answered
    answerBy: human
    answer: Sonnet 5.5 and Haiku 5.5 through claude -p (owner, 2026-12-16 session).
    answeredAt: 2026-12-16T13:12:47Z
    answeredBy: sjames
evidence:
  - path: repo:docs/research/authoring-benchmark.md
  - path: repo:docs/research/benchmark-runs/2026-12-16
---

`docs/research/authoring-benchmark.md` (`REQ-TRS-BENCH-005`). The baseline was run on 2026-12-16 at the owner's request (Haiku 5.5 and Sonnet 5.5 through `claude -p`, both tiers); the scores are in `docs/research/benchmark-runs/2026-12-16/` and the analysis in the page.
