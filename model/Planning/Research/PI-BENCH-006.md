---
type: PlanningItem
id: PI-BENCH-006
name: "Benchmark SysML v2 control arm"
status: todo
itemType: task
parent: PI-BENCH-001
tags:
  - research
  - benchmark
---

The 2026-12-16 baseline shows Markdown plus YAML is easy to write, but it does not isolate the format: the tasks, models, agent loop and matching all differ from SysMBench. A control arm would isolate it. The same agent and the same natural descriptions would produce SysML v2 text instead. That text would be ingested through `sysmlSubmodel:` and scored by the same scorer. The five EPL tasks already have their upstream SysML, which checks the ingestion. The steps are an `--arm sysml` prompt variant in `run.py`, an ingestion wrapper, and a write-up comparing the two arms task by task.
