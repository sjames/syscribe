---
type: TestCase
id: TC-TRS-BENCH-004
name: "The published task sets, the harness and the scorer together rate a model against its reference"
status: active
testLevel: L3
sourceFile: repo:bench/tests/test_run.py
verifies:
  - REQ-TRS-BENCH-001
tags:
  - benchmark
---

```gherkin
Feature: Authoring benchmark end to end

  Scenario: Every published reference rates 1.0 through the whole pipeline
    Given the task sets bench/tasks and bench/tasks-epl
    When run.py runs with --reference-as-output, so each task's reference is the generated model
    Then syscribe validates every output and the scorer compares it with its reference
    And every task in both sets has validF1 1.0

  Scenario: A saved run is rated again from its outputs
    Given a finished run whose output model is replaced by the task's reference
    When run.py runs with --rescore on that run
    Then the task is rated validF1 1.0 and the agent's exit status is kept
```

The integration-level check of the benchmark as a whole: the task folders, `run.py`, `syscribe`
and `score.py` working together, as opposed to the L2 tests of each part
(`test_dry_run_scores_one` and `test_rescore_recomputes_from_saved_outputs`).
