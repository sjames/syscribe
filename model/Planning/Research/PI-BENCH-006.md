---
type: PlanningItem
id: PI-BENCH-006
name: "Benchmark SysML v2 control arm"
status: done
itemType: task
parent: PI-BENCH-001
tags:
  - research
  - benchmark
questions:
  - id: Q1
    text: 'Approve the ADR-SYS-BENCH-001 addendum point 7 (SysML v2 control arm: structure and behaviour as SysML v2 under a sysmlSubmodel package, Requirement/TestCase/ADR as Markdown, reader ceiling from the upstream EPL sources), recorded as a scope-change amendment?'
    recommended: approve
    status: answered
    answerBy: human
    answer: Approved (owner, in the 2026-12-16 session).
    answeredAt: 2026-12-16T17:34:19Z
    answeredBy: sjames
achieves:
  - REQ-TRS-BENCH-006
evidence:
  - path: repo:docs/research/authoring-benchmark.md
  - path: repo:bench/sysml_ceiling.py
  - path: repo:docs/research/benchmark-runs/2026-12-16/sonnet-5-5-sysml.scores.json
  - path: repo:docs/research/benchmark-runs/2026-12-16/haiku-5-5-sysml.scores.json
---

The 2026-12-16 baseline shows Markdown plus YAML is easy to write, but it does not isolate the format: the tasks, models, agent loop and matching all differ from SysMBench. This control arm isolates it (`REQ-TRS-BENCH-006`, `ADR-SYS-BENCH-001` point 7). `run.py --arm sysml` gives the same agent the same prompt and natural description, but it writes structure and behaviour as SysML v2 text under a `sysmlSubmodel:` package; `Requirement`, `TestCase` and `ADR` stay Markdown. The same scorer scores the export. `bench/sysml_ceiling.py` scores the upstream SysML of the five EPL tasks against their references: 0.787 on average, which exposed the reader defects of `PI-SYSMLV2-READ-001`; 0.882 after those were fixed (2026-12-17).

Run on 2026-12-16 (natural tier): Haiku 5.5 0.641 → 0.591, Sonnet 5.5 0.760 → 0.691 (rescored 2026-12-17 with the scorer and reader fixes) mean `validF1`, Markdown → SysML v2, all models valid, same cost and time. The analysis is in `docs/research/authoring-benchmark.md`. The owner approved addendum point 7 (Q1). The YAML improvements the runs suggested are filed as GH #559–#563.
