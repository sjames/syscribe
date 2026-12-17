---
id: TC-TRS-SYSMLV2-111
type: TestCase
testLevel: L2
status: active
name: "Verify reference and cross subsetting are the references: and crosses: fields of a usage"
verifies:
  - REQ-TRS-SYSMLV2-111
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_ref_cross_580.rs
testFunctions:
  - reference_subsetting_on_a_part_is_references
  - cross_subsetting_is_crosses
  - the_clauses_map_on_every_usage_kind_that_is_an_element
  - a_references_clause_on_a_step_stays_counted
  - native_references_and_crosses_resolve_like_subsets
  - native_references_on_a_definition_is_w047
  - native_references_and_crosses_are_graph_edges
  - native_references_export_with_their_keywords
  - the_clauses_map_on_behavioural_and_other_usages
  - the_clauses_map_on_connection_view_and_feature_usages
  - a_feature_chain_target_is_checked_by_its_first_segment
tags:
  - sysmlv2
---

```gherkin
Feature: references: and crosses:

  Scenario: Reference subsetting is references:
    Given "part b : X references a;" and "part c ::> a;" in a sysmlSubmodel
    When the package is ingested
    Then b and c carry "references: [a]" and no subsets:
    And there is no W543
    And export-sysml writes "references a", never ":> a", and reads back the same

  Scenario: Cross subsetting is crosses:
    Given "part b : X crosses a;" and "part c : X => a;"
    When the package is ingested
    Then b and c carry "crosses: [a]" and export-sysml writes "crosses a"

  Scenario: Every usage kind that becomes an element carries the fields
    Given attribute, port, item, occurrence and part usages with a references clause
    When the package is ingested and exported
    Then each carries references: and reads back the same

  Scenario: Behavioural and other usages carry the fields
    Given action, state, requirement, constraint, calc and enum usages with a references clause
    When the package is ingested and exported
    Then each carries references: and reads back the same

  Scenario: Connection, view, rendering, allocation and keyword-less feature usages carry the fields
    Given those usages with a references clause, and "size references m;" in a part def
    When the package is ingested and exported
    Then each carries references: and reads back the same

  Scenario: A feature-chain target is checked by its first segment
    Given "part w references x.a;" where x exists and "part v references y.a;" where y does not
    When the model is validated
    Then only "y.a" is E112

  Scenario: A clause on a step stays counted
    Given "action q references x;" in an action def body
    When the package is ingested
    Then W543 counts one "reference subsetting"

  Scenario: Native fields resolve like subsets:
    Given a Part with references: and crosses: naming a sibling, and one naming nothing
    When the model is validated
    Then the unresolved targets are E112 naming the field, and there is no W047

  Scenario: The fields are W047 on a definition
    Given a PartDef with references: and crosses:
    When the model is validated
    Then W047 names "references" and "crosses"

  Scenario: The fields are graph edges
    Given a Part b with references: [a] and crosses: [a]
    When the model graph is built
    Then b has a references edge and a crosses edge to a

  Scenario: Native fields export with their keywords
    Given the Part b
    When export-sysml runs
    Then it writes "references a" and "crosses a"
```
