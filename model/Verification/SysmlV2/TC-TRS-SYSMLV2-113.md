---
id: TC-TRS-SYSMLV2-113
type: TestCase
testLevel: L2
status: active
name: "Verify kindless refs, case action flow and anonymous require/assume constraints round-trip, or are counted in W543"
verifies:
  - REQ-TRS-SYSMLV2-113
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_refs_cases_581.rs
testFunctions:
  - a_named_ref_in_a_part_def_is_a_reference_attribute
  - a_ref_redefinition_with_subsetting_is_a_reference_attribute
  - directed_refs_in_a_port_def_and_port_usage_keep_their_direction
  - a_ref_bound_to_a_feature_chain_keeps_the_chain_as_its_value
  - a_refs_body_members_are_its_children
  - refs_in_flow_interface_connection_occurrence_view_state_and_requirement_bodies_are_reference_attributes
  - a_ref_redefinition_in_a_case_body_is_a_reference_attribute
  - a_reference_attribute_exports_as_a_kindless_ref
  - a_reference_attribute_raises_no_schema_finding
  - an_anonymous_ref_is_counted
  - a_ref_with_a_kind_keyword_or_prefix_is_counted
  - a_ref_bound_to_a_bare_name_is_counted
  - first_start_then_actions_in_a_use_case_are_successions_to_its_child_actions
  - fork_and_join_in_a_use_case_are_its_control_nodes
  - then_use_case_is_a_child_use_case_and_a_succession
  - a_for_loop_and_assignment_in_an_analysis_are_its_sub_actions
  - a_verification_case_flow_round_trips
  - a_cases_action_flow_is_exported_before_its_children
  - first_start_then_an_action_in_an_action_def_is_a_step_and_a_succession
  - a_then_include_after_a_step_is_counted
  - require_and_assume_constraints_are_requires_and_assume_entries
  - an_anonymous_entry_exports_anonymously
  - a_require_constraint_in_a_concern_stays_counted
tags:
  - sysmlv2
  - ingestion
---

Each mapped shape is ingested, exported with `export-sysml` and ingested again; the second read
must give the same elements with the same frontmatter and no `W541`/`W543`.

```gherkin
Feature: Kindless refs, case action flow and anonymous require/assume constraints

  Scenario: A kindless ref is a reference attribute
    Given a sysmlSubmodel with ref usages in part, port, flow, interface, connection, occurrence, view, state, requirement and case bodies
    When it is ingested, exported and ingested again
    Then each named ref is an Attribute with isReference true, its type, direction, redefinition, subsetting, multiplicity and value
    And it is written as "ref name : T" with no attribute keyword
    And a native Attribute with isReference true raises no W047

  Scenario: A case body's action flow is the case's action-flow fields
    Given use case, analysis and verification defs with first start, then action, fork, join, then use case, for, assign and then done
    When they are ingested, exported and ingested again
    Then the steps are subActions, the forks and joins controlNodes and the successions successionConnections
    And fork f followed by then a and then b gives the successions f to a and f to b
    And first start followed by then action a in an action def gives a step a and the succession start to a

  Scenario: Require and assume constraints are entries
    Given a requirement def with an anonymous require constraint, a named assume constraint and typed require constraints
    When it is ingested, exported and ingested again
    Then they are requires and assume entries, with a name only where the member had one
    And no name such as assume1 is invented on export

  Scenario Outline: Shapes with no target are counted
    Given a sysmlSubmodel containing <member>
    When the model is validated
    Then W543 counts <kind> <n> times

    Examples:
      | member                                               | kind               | n |
      | ref : X (anonymous) in a part def                    | reference usage    | 1 |
      | derived ref d : X in an occurrence def               | reference usage    | 1 |
      | ref r : X = q (a bare name)                          | reference value    | 1 |
      | first start; then include X; then done;              | case action member | 2 |
      | require constraint { true } in a concern def         | require constraint | 1 |
```
