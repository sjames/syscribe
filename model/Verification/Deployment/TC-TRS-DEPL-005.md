---
type: TestCase
id: TC-TRS-DEPL-005
name: "A derived Deployment diagram draws the nodes and what runs on them"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/deployment_diagram.rs
verifies:
  - REQ-TRS-DEPL-005
tags:
  - deployment
  - visualisation
---

```gherkin
Feature: A derived Deployment diagram

  Scenario: nesting
    Given a SoC with a core, a partition and two processes
    Then each node is drawn inside its container with its kind as the stereotype

  Scenario: allocated components
    Then each component is drawn inside the node it is allocated to, in every §12.9 form

  Scenario: replication
    Then a replicated component is drawn inside each of its hosts with a replicated badge

  Scenario: unallocated component
    Then it is not drawn

  Scenario: subjects
    Then a node subject draws that node, and a subject that is neither a package nor a node is W418

  Scenario: export
    Then PlantUML nests components in nodes, and Mermaid draws a subgraph per node
```
