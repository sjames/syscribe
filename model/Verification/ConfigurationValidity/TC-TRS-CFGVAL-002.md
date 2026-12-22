---
type: TestCase
id: TC-TRS-CFGVAL-002
name: "validate reports an alternative or or group whose selected-child count is outside its cardinality"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - an_alternative_group_with_two_or_no_selected_children_is_e217
  - an_exact_cardinality_is_read_as_n_to_n_and_the_or_group_outside_it_is_e218
  - the_deep_encoding_reads_the_exact_cardinality_the_same_way
verifies:
  - REQ-TRS-CFGVAL-002
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Group cardinality (TC-TRS-CFGVAL-002)

  Scenario: alternative group
    Given a Configuration that selects both children of the alternative group Platform
    And a Configuration that selects Platform and neither child
    When validate runs
    Then E217 is reported on each

  Scenario: exact cardinality
    Given an or group with cardinality "2" and a Configuration that selects three of its children
    When validate runs
    Then E218 is reported stating the cardinality 2..2 and the count 3

  Scenario: the solver encoding agrees
    When configure judges the same Configuration
    Then it is not satisfiable, and a Configuration with two children is
```
