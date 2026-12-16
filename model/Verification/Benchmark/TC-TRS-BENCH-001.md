---
type: TestCase
id: TC-TRS-BENCH-001
name: "Every benchmark task folder is well formed and its reference model validates with no error"
status: active
testLevel: L2
sourceFile: repo:bench/tests/test_tasks.py
verifies:
  - REQ-TRS-BENCH-002
tags:
  - benchmark
---

```gherkin
Feature: Benchmark task sets

  Scenario: Both task sets are present and large enough
    Given the folders bench/tasks and bench/tasks-epl
    Then bench/tasks holds at least 12 tasks covering at least 6 domains
    And bench/tasks-epl holds at least 5 tasks and has a LICENSE naming EPL-2.0 and a NOTICE

  Scenario: Every task.md is well formed
    Given every task folder
    Then its task.md has id, domain, difficulty from 1 to 5, a non-empty constructs list and a non-empty body
    And a port's task.md has a source

  Scenario: The description names every stable id of the reference
    Given every task folder
    When the stable ids of its reference model are listed
    Then each one appears in the task.md body

  Scenario: Every natural description is free of identifiers and modelling vocabulary
    Given every task folder
    Then its natural.md has no backtick and no listed modelling term
    And it names every stable id of the reference

  Scenario: Every reference model validates
    Given every task folder
    When syscribe validate runs on its reference directory
    Then no error is reported
```
