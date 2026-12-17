---
type: TestCase
id: TC-TRS-DEPL-004
name: "Every software component is deployed somewhere"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/deployment.rs
verifies:
  - REQ-TRS-DEPL-004
tags:
  - deployment
---

```gherkin
Feature: Every software component is deployed somewhere

  Scenario: undeployed component
    Given a model with a deployment node
    Then a software part allocated to no node is W734

  Scenario: deployed through containment
    Then a task contained by an image allocated to a node raises nothing

  Scenario: allocated to a part that is not a node
    Then it is still W734

  Scenario: no deployment nodes
    Then nothing is reported
```
