---
type: PlanningItem
id: PI-BENCH-001
name: "Syscribe authoring benchmark (GH #552)"
status: done
itemType: task
achieves: [REQ-TRS-BENCH-001]
tags:
  - research
  - agents
questions:
  - id: Q1
    text: Approve the ADR-SYS-BENCH-001 addendum (natural description tier, scorer name alignment, isolated agent), recorded as a scope-change amendment?
    recommended: approve
    status: answered
    answerBy: human
    answer: Approved (owner, in the 2026-12-16 session).
    answeredAt: 2026-12-16T13:10:22Z
    answeredBy: sjames
evidence:
  - path: repo:docs/research/authoring-benchmark.md
  - path: repo:docs/research/benchmark-runs/2026-12-16
---

SysMBench reports the best model at about 62% F1 generating SysML, with under 150 public SysML v2 examples to learn from. The same kind of tasks, scored by `validate`, would test whether Markdown plus YAML is easier for language models to write.

Steps: the task set (the SysMBench scenarios where licensing allows), the scorer, a baseline run, and a write-up.
