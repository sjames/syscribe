---
type: Requirement
id: REQ-TRS-BENCH-005
name: "A baseline run and a write-up comparing it with SysMBench shall be published"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: inspection
derivedFrom: [REQ-TRS-BENCH-001]
breakdownAdr: ADR-SYS-BENCH-001
tags:
  - research
  - benchmark
---

`docs/research/authoring-benchmark.md` **shall** describe the task sets, the claim classes and
the fields that are scored, and how to run the harness. Once a baseline has been run it **shall**
also report, for each model and task set, the mean `validF1`, mean F1 and valid fraction, beside
SysMBench's published SysMEval-F1. It **shall** state that exact matching on normalised keys is
stricter than SysMEval's judgement by a language model, and that the task sets differ.
