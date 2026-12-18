---
type: TestCase
id: TC-TRS-REQGRAPH-002
name: "req-graph answers are cached per model version and truncated nodes count what was left out"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-server/tests/req_graph_edit.rs
verifies:
  - REQ-TRS-REQGRAPH-002
tags:
  - server
---

```gherkin
Feature: requirement graph cache

  Scenario: cache hit
    Then a repeated query, in any parameter order, is a hit with identical JSON, another query walks the cached index and the overview shares it

  Scenario: invalidation
    Then a reload starts a new model version, the next answer is a miss and shows the change, and an error is not cached

  Scenario: N more
    Then a node cut short by the node cap carries the number of neighbours left out, and nothing does when nothing was cut
```
