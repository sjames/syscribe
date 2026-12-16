---
type: TestCase
id: TC-TRS-BENCH-003
name: "The benchmark harness runs an agent command per task, scores the output, and has a no-model dry run"
status: active
testLevel: L2
sourceFile: repo:bench/tests/test_run.py
verifies:
  - REQ-TRS-BENCH-004
tags:
  - benchmark
---

```gherkin
Feature: Benchmark run harness

  Scenario: The dry run scores every reference at 1.0
    When run.py runs with --reference-as-output over both task sets
    Then every task has validF1 1.0
    And scores.json and summary.md are written

  Scenario: An agent that writes nothing scores 0
    Given an agent command that exits without writing a file
    When run.py runs on two tasks
    Then both tasks score 0 and the run completes

  Scenario: A slow agent times out
    Given an agent command that sleeps past --timeout
    When run.py runs on one task
    Then that task is recorded as timed out

  Scenario: The prompt never contains the reference
    Given an agent command that saves its standard input
    When run.py runs on every task
    Then each saved prompt contains the task body
    And no file content of that task's reference directory appears in it
```
