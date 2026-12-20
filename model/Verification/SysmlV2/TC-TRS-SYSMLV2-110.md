---
id: TC-TRS-SYSMLV2-110
type: TestCase
testLevel: L2
status: active
name: "Verify the body members sysml-v2-parser 0.62 parses are read into their target and round-trip, or are counted in W543."
verifies:
  - REQ-TRS-SYSMLV2-110
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_577.rs
testFunctions:
  - usages_in_a_state_body_are_the_states_children
  - a_package_in_an_element_body_is_its_child_package
  - a_satisfy_in_a_nested_package_is_lifted
  - behavioural_and_case_variants_are_variant_usages
  - a_named_loop_node_keeps_its_name
  - usages_in_a_case_body_are_the_cases_children
  - ports_features_and_performs_in_an_occurrence_body_are_read
  - a_keyword_less_feature_in_an_occurrence_body_is_read
  - connection_def_ends_and_connection_usage_members_are_read
  - a_view_or_rendering_in_a_view_body_is_its_child
  - a_usage_in_a_sub_state_is_counted
  - a_succession_in_a_state_body_is_counted
  - an_anonymous_ref_in_a_state_body_is_counted
  - a_variant_perform_is_counted
  - a_bare_variant_reference_marks_its_sibling
  - a_dangling_bare_variant_reference_is_counted
  - the_body_of_a_bare_variant_reference_is_counted
  - a_references_clause_on_a_step_declaration_is_counted
  - a_references_clause_on_a_loop_node_declaration_is_counted
  - an_allocation_end_name_is_counted
  - the_ends_of_an_n_ary_allocate_are_counted
  - a_then_with_no_source_in_a_case_body_is_counted
  - a_result_expression_of_a_case_is_counted
  - an_anonymous_constraint_in_a_constraint_body_is_counted
  - a_member_of_a_flow_definition_body_is_counted
  - an_end_of_an_allocation_definition_is_counted
  - an_anonymous_ref_in_a_connection_def_body_is_counted
  - an_anonymous_ref_in_a_view_body_is_counted
  - an_anonymous_ref_in_an_occurrence_body_is_counted
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_577.rs`; run with
`cargo test -p syscribe-model --test sysmlv2_read_gaps_577`. A mapped construct is checked by ingesting
it, exporting the ingested subtree with `export-sysml` and ingesting the export again: the same
elements with the same frontmatter, and no `W541`/`W543`.

```gherkin
Feature: Body members sysml-v2-parser 0.62 parses are mapped or counted (TC-TRS-SYSMLV2-110)

  Scenario: Usages in a state body are the state's children
    Given a state def whose body declares a part, attribute, item, port, action, in attribute, constraint, requirement and occurrence usage
    When it is ingested, exported with export-sysml and ingested again
    Then each usage is a child element of the state def of its kind, and both reads are equal

  Scenario: A package in an element body is its child package
    Given packages declared in an action def, part def, part usage, state def, occurrence def and requirement def body
    When it is ingested, exported and ingested again
    Then each package is a Package owned by that element with its members, and both reads are equal

  Scenario: A satisfy in a nested package is lifted
    Given a part def body declaring package Q with part def W and satisfy R by W
    When it is ingested
    Then W satisfies R and no W543 is raised

  Scenario: Behavioural and case variants are variant usages
    Given a variation part def with variant action, requirement, state, constraint and use case members
    When it is ingested, exported and ingested again
    Then each is a usage of its kind with isVariant true and variantOf the variation

  Scenario: A bare variant naming a sibling usage marks it as a variant
    Given a variation part def with part a : X and a bare variant a, written before or after the part
    When it is ingested, exported and ingested again
    Then a is the only element at its qualified name, a Part with isVariant true and variantOf the variation, and both reads are equal

  Scenario: A named loop node keeps its name
    Given an action def with action n while, action m loop … until and action k for
    When it is ingested, exported and ingested again
    Then its LoopAction sub-actions are named n, m and k

  Scenario: Usages in a case body are the case's children
    Given an analysis def, a use case def and a verification def whose bodies declare usages, an in attribute and an attribute def
    When it is ingested, exported and ingested again
    Then each is a child element of the case of its kind

  Scenario: Ports, features and performs in an occurrence body are read
    Given an occurrence def and an occurrence usage with a port, a perform, an attribute and a part
    When it is ingested, exported and ingested again
    Then the port, attribute and part are children and the perform is a performs entry

  Scenario: A keyword-less feature in an occurrence body is read
    Given an occurrence def with in cap : Real
    When it is ingested, exported and ingested again
    Then cap is a child Attribute with direction in

  Scenario: Connection def ends and connection usage members are read
    Given a connection def with two ends and a part, and a named connection usage with a part
    When it is ingested, exported and ingested again
    Then the def has both ends in ends and each part is a child

  Scenario: A view or rendering in a view body is its child
    Given a view usage whose body declares a view and a rendering usage
    When it is ingested, exported and ingested again
    Then both are children of the view

  Scenario Outline: A member with no Syscribe target is counted
    Given the SysML v2 text <text>
    When it is ingested
    Then no W541 is raised and W543 counts <kind> <n> times

    Examples:
      | text                                                                  | kind                     | n |
      | a part and an attribute usage in a sub-state                          | sub-state member         | 2 |
      | succession s first a then b in a state def                            | succession               | 1 |
      | ref : X (anonymous) in a state def                                    | reference usage          | 1 |
      | variant perform x in a variation                                      | variant perform          | 1 |
      | variant b naming no usage of the variation                            | variant reference        | 1 |
      | variant a { attribute b : X; } naming a sibling part                  | variant reference body   | 1 |
      | action q references x in an action def                                | reference subsetting     | 1 |
      | action n references x while true in an action def                     | reference subsetting     | 1 |
      | allocation al allocate logical ::> a to physical ::> b                | allocation end name      | 2 |
      | allocation al allocate (a, b, c)                                      | n-ary allocation end     | 3 |
      | then s2 with nothing before it in an analysis def                     | case action member       | 1 |
      | a result expression m * 2 in an analysis def                          | case result expression   | 1 |
      | an anonymous constraint { a > 1 } in a constraint def                 | constraint body member   | 1 |
      | attribute a : Real in a flow def                                      | occurrence body member   | 1 |
      | end l and end p in an allocation def                                  | end feature              | 2 |
      | ref : X (anonymous) in a connection def                               | reference usage          | 1 |
      | ref : X (anonymous) in a view def                                     | reference usage          | 1 |
      | ref : X (anonymous) in an occurrence def                              | reference usage          | 1 |
```
