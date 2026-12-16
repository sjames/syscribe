---
type: TestCase
id: TC-TRS-BENCH-003
name: "The benchmark harness runs an agent command per task, scores the output, and has a no-model dry run"
status: active
testLevel: L2
sourceFile: repo:bench/tests/test_run.py
verifies:
  - REQ-TRS-BENCH-004
  - REQ-TRS-BENCH-006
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

  Scenario: An agent log naming a task folder is flagged
    Given an agent command that prints a path under bench/tasks-epl/…/reference/
    When run.py runs on one task
    Then the task is recorded as contaminated
    Given an agent command that prints nothing
    Then the task is not contaminated and summary.md has no contaminated-excluded row

  Scenario: The natural tier shows natural.md
    When run.py runs with --tier natural on one task
    Then the saved prompt holds that task's natural.md and not its task.md body

  Scenario: The SysML arm lays out a submodel and flags Markdown structure
    Given an agent command that writes a PartDef as Markdown
    When run.py runs with --arm sysml on one task
    Then the output holds sysml/_index.md with sysmlSubmodel: true
    And the saved prompt holds the SysML v2 arm section
    And the task's markdownStructure names the PartDef
    When run.py runs with the default arm
    Then no sysml/ directory is laid out and no markdownStructure is recorded

  Scenario: The ceiling script reads every EPL task's upstream files
    When sysml_ceiling.py reads tasks-epl/NOTICE
    Then every BENCH-EPL task has at least one upstream .sysml file

  Scenario: A run can be re-scored
    Given a finished run whose output directory is replaced by the reference
    When run.py --rescore runs on it
    Then the task's validF1 is 1.0 and its agent status is kept

  Scenario: The prompt never contains the reference
    Given an agent command that saves its standard input
    When run.py runs on every task
    Then each saved prompt contains the task body
    And no file content of that task's reference directory appears in it
```
