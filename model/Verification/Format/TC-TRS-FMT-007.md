---
type: TestCase
id: TC-TRS-FMT-007
name: "A case carries the ActionDef action-flow fields, checked but never executable"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/case_action_flow.rs
testFunctions:
  - the_action_flow_fields_validate_clean_on_every_case_type
  - a_case_flow_is_not_executable
  - a_succession_endpoint_must_name_a_step_node_or_child
  - an_unknown_step_kind_is_e117
  - an_unknown_control_node_kind_is_e117
  - a_key_the_step_kind_does_not_define_is_w938
  - an_unresolved_step_type_is_e115
  - a_reference_attribute_raises_no_w047_or_e123
tags:
  - format
  - action-flow
verifies:
  - REQ-TRS-FMT-007
---

```gherkin
Feature: Action flow on case types

  Scenario: The fields validate clean on every case type
    Given a CaseDef, Case, AnalysisCaseDef, AnalysisCase, VerificationCaseDef, VerificationCase, UseCaseDef or UseCase
    And it carries subActions, controlNodes and successionConnections from start through a child action to done
    When the model is validated
    Then it raises no W047, E115, E116, E117 or W938

  Scenario: A case flow is not executable
    Given a case whose subActions include an AssignmentAction and whose variables declare its target
    When the model is validated
    Then it raises no E883, E884, E887 or W935

  Scenario Outline: The step checks apply
    Given a case carrying <flow>
    When the model is validated
    Then it raises <code> naming <name>

    Examples:
      | flow                                         | code | name     |
      | a succession to nowhere                      | E116 | nowhere  |
      | a sub-action of kind Teleport                | E117 | Teleport |
      | a control node of kind SpinNode              | E117 | SpinNode |
      | a PerformAction with a guard key             | W938 | guard    |
      | a PerformAction typed by an unknown type     | E115 | Nowhere  |
```
