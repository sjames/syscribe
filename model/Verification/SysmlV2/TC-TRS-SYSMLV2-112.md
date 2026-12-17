---
id: TC-TRS-SYSMLV2-112
type: TestCase
testLevel: L2
status: active
name: "Verify constraint, calc, requirement and action body members are read into their target and round-trip, or are counted in W543"
verifies:
  - REQ-TRS-SYSMLV2-112
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_581.rs
testFunctions:
  - features_and_nested_constraints_of_a_constraint_body_are_its_children
  - export_writes_a_constraints_children_before_its_expression
  - a_named_assert_constraint_is_an_asserted_child_constraint
  - features_of_a_calc_body_are_its_children
  - usages_in_a_requirement_body_are_its_children
  - non_step_members_of_an_action_body_are_its_children
  - a_definition_in_a_use_case_body_is_its_child
  - a_named_event_occurrence_in_a_port_body_is_its_child
  - first_start_then_a_sub_state_marks_it_initial
  - a_keyword_less_package_member_is_an_attribute_of_the_package
  - an_untyped_redefinition_exports_without_an_invented_type
  - a_require_constraint_in_a_requirement_body_is_counted
  - a_frame_in_a_requirement_body_is_counted
  - a_concern_in_a_requirement_body_is_counted
  - a_variant_in_a_requirement_body_is_counted
  - a_statement_in_a_calc_body_is_counted
  - a_bind_in_an_action_body_is_counted
  - a_variant_in_an_action_body_is_counted
  - an_anonymous_calc_in_an_action_body_is_counted
  - a_metadata_usage_in_an_action_body_is_counted
  - an_anonymous_assert_constraint_is_counted
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_581.rs`; run with
`cargo test -p syscribe-model --test sysmlv2_read_gaps_581`. A mapped construct is checked by ingesting
it, exporting the ingested subtree with `export-sysml` and ingesting the export again: the same
elements with the same frontmatter, and no `W541`/`W543`.

```gherkin
Feature: Constraint, calc, requirement and action body members are mapped or counted (TC-TRS-SYSMLV2-112)

  Scenario Outline: A member with a target round-trips through export-sysml
    Given the SysML v2 text <text> in a sysmlSubmodel package
    When it is ingested, exported with export-sysml and ingested again
    Then it is read as <target> both times, with the same frontmatter and no W541 or W543

    Examples:
      | text                                                         | target                                   |
      | attribute a, part p, b : T and constraint inner in a constraint def | children of the ConstraintDef     |
      | assert constraint c1 : C and assert not constraint c2 { … }  | child Constraint, isAsserted (isNegated) |
      | attribute k in a calc def                                    | child Attribute                          |
      | attribute, requirement, part and requirement def in a requirement def | children of the RequirementDef  |
      | attribute f, calc c, state s, occurrence o in an action def  | children of the ActionDef                |
      | item def Signal in a use case def                            | child ItemDef                            |
      | event occurrence sent in a port usage body                   | child EventOccurrence                    |
      | first start then off; state off; in a state def              | isInitial: true on sub-state off         |
      | t : T; at package level                                      | Attribute of the package                 |

  Scenario: Export writes a constraint's children before its expression
    Given a constraint def with attribute a and the expression a > 0
    When it is exported with export-sysml
    Then attribute a is written before a > 0

  Scenario: An untyped redefinition exports without an invented type
    Given part def B :> A { :>> x = 5; } where A declares attribute x : Real
    When it is exported and read back
    Then no ScalarValues::Integer is written and x has no typedBy

  Scenario Outline: A member with no target is counted
    Given the SysML v2 text <text>
    When it is ingested
    Then no W541 is raised and W543 counts <kind> <n> times

    Examples:
      | text                                                       | kind                 | n |
      | require constraint { … } and assume constraint { … }       | require constraint   | 2 |
      | frame concern c : C in a requirement def                   | frame                | 1 |
      | concern c : C in a requirement def                         | concern              | 1 |
      | variant requirement r1 in a variation requirement          | variant              | 1 |
      | perform action a : A in a calc def                         | calc action member   | 1 |
      | bind b.y = x in an action def                              | bind                 | 1 |
      | variant action a1 and a2 in a variation action def        | variant              | 2 |
      | calc : F in an action def                                  | calc                 | 1 |
      | metadata M in an action def                                | action body metadata | 1 |
      | assert constraint { m > 0 } in a part def                  | constraint member    | 1 |
```
