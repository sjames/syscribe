---
id: TC-TRS-SYSMLV2-116
type: TestCase
testLevel: L2
status: active
name: "Verify attribute multiplicities, attribute and item body members, enumeration literal values and enumeration metadata are read, or counted."
verifies:
  - REQ-TRS-SYSMLV2-116
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_gh602.rs
testFunctions:
  - an_attribute_usage_keeps_its_multiplicity_and_ordering
  - an_attribute_usage_keeps_its_prefix_keywords_and_short_name
  - an_end_attribute_is_counted
  - an_enumeration_usage_keeps_its_multiplicity
  - the_members_of_an_attribute_def_and_an_attribute_usage_are_children
  - a_value_expression_is_its_text_and_a_bare_name_is_counted
  - an_unmapped_member_of_an_attribute_body_is_counted
  - enumeration_literal_values_and_units_are_read
  - the_doc_and_metadata_of_an_enumeration_and_its_literals_are_read
  - an_enumeration_literal_member_with_no_target_is_counted
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_gh602.rs`; run with `cargo test -p syscribe-model --test sysmlv2_gh602`.

```gherkin
Feature: Reading attribute multiplicities, attribute bodies and enumerations (TC-TRS-SYSMLV2-116)

  Scenario: An attribute usage keeps its multiplicity and ordering
    Given a part def with attributes typed Integer[1..4], String[0..*], Integer[2] ordered nonunique and a mass = 12.5 [SI::kg]
    When it is ingested, exported and ingested again
    Then the multiplicities are 1..4, 0..* and 2, codes is ordered and nonunique, mass has unit SI::kg and no multiplicity
    And both readings are equal with nothing dropped and nothing counted

  Scenario: An attribute usage keeps its prefix keywords and short name
    Given a part def with an abstract, a derived and a constant attribute and one with the short name v
    When it is ingested, exported and ingested again
    Then they carry isAbstract, isDerived, isConstant and shortName v in both readings

  Scenario: An end attribute is counted
    Given a connection def with end attribute e
    When it is ingested
    Then end feature is counted once

  Scenario: An enumeration usage keeps its multiplicity
    Given a part def with enum modes[0..2] : Mode
    When it is ingested, exported and ingested again
    Then modes has multiplicity 0..2 in both readings

  Scenario: The members of an attribute def and an attribute usage are children
    Given an attribute def Settings with three attributes, an attribute usage cfg with a nested attribute and an item usage pkt with a nested attribute
    When it is ingested, exported and ingested again
    Then each nested attribute is a child Attribute, header has the value Cdd_Gateway.h and mode the value Mode::off

  Scenario: A value expression is its text and a bare name is counted
    Given attributes bound to ("a", "b"), n * 2 and the bare name n
    When it is ingested
    Then the first two values are their text and the bare name is counted once as value expression

  Scenario: An unmapped member of an attribute body is counted
    Given an attribute def with an attribute and a connect member
    When it is ingested
    Then the attribute is a child and the connect is counted once

  Scenario: Enumeration literal values and units are read
    Given enum def Level { low = 0.25 [SI::m]; mid = 1; high; }
    When it is ingested, exported and ingested again
    Then low has value 0.25 and unit SI::m, mid value 1 and high no value

  Scenario: The doc and metadata of an enumeration and its literals are read
    Given an enum def prefixed #Tag with a doc, an @Tag application, a literal prefixed #Tag and a literal with an @Tag application in its body
    When it is ingested, exported and ingested again
    Then the enumeration has the doc and two metadata entries, and each of the two literals has its metadata with the type resolved

  Scenario: An enumeration literal member with no target is counted
    Given an enum literal with a typing and a doc in its body
    When it is ingested
    Then enumeration literal member is counted twice
```
