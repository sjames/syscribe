---
type: TestCase
id: TC-TRS-VIS-035
name: "A derived BDD or IBD of a SysML submodel has its ports, its connections and every typed part"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/diagram_submodel.rs
testFunctions:
  - the_ibd_of_a_submodel_has_ports_and_connections
  - the_bdd_of_a_submodel_has_port_lines
  - a_feature_of_the_same_name_does_not_hide_a_part_type
  - a_native_model_with_port_files_is_drawn_the_same
verifies:
  - REQ-TRS-VIS-035
tags:
  - visualisation
  - ibd
  - bdd
  - sysmlv2
---

Run with `cargo test -p syscribe --test diagram_submodel`.

```gherkin
Feature: BDD and IBD of a SysML submodel (TC-TRS-VIS-035)

  Scenario: The IBD has ports and connections
    Given a sysmlSubmodel package with part defs Sensor (out port out1) and Ctl (in port in1) and a part def Sys that connects s.out1 to c.in1
    When the derived IBD of Sys is exported as Mermaid
    Then the usages s and c carry their ports out1 and in1
    And one connection joins s.out1 and c.in1

  Scenario: The BDD has port lines
    When the derived BDD of Sys is exported as Mermaid
    Then the blocks Sensor and Ctl list "port out1 (out)" and "port in1 (in)"

  Scenario: A feature of the same name does not hide a part type
    Given a part m typed by the relative name Motor and a FeatureModel with a feature named Motor
    When the derived BDD of Sys is exported
    Then the block Motor and the composition m are drawn

  Scenario: A native model with port files is drawn the same
    Given the same content in the native format with each port in its own Port file and the connection ends as qualified names
    When the derived IBD is exported
    Then it has the same ports and the same connection
```
