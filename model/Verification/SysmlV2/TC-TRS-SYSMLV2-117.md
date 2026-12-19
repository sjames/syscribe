---
id: TC-TRS-SYSMLV2-117
type: TestCase
testLevel: L2
status: active
name: "Verify export-sysml writes every string value as a correctly escaped string literal and reads back an enumeration literal's metadata."
verifies:
  - REQ-TRS-SYSMLV2-117
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_gh602.rs
testFunctions:
  - a_string_value_that_only_looks_like_a_chain_or_a_path_is_quoted
  - string_values_with_quotes_backslashes_and_newlines_read_back_unchanged
  - the_doc_and_metadata_of_an_enumeration_and_its_literals_are_read
  - an_enumeration_usage_keeps_its_multiplicity
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_gh602.rs`; run with `cargo test -p syscribe-model --test sysmlv2_gh602`.

```gherkin
Feature: String literals in export-sysml (TC-TRS-SYSMLV2-117)

  Scenario: A string value that only looks like a chain or a path is quoted
    Given a part def with features valued Cdd_Gateway.h, include/Cdd_Gateway.h, 3 and n * 2
    When it is exported to SysML v2
    Then the first two are string literals, n * 2 is an expression, and the text parses with no diagnostic

  Scenario: String values with quotes, backslashes and newlines read back unchanged
    Given string features holding a file name, a Windows path, a quoted word, a newline and a tab, and an apostrophe, a string tagged value with a backslash, quotes and a newline, an Attribute valued Cdd_Gateway.h and an enumeration literal valued x.y
    When it is exported and the text is ingested
    Then the text parses with no diagnostic and every value reads back unchanged

  Scenario: Enumeration literal metadata is written in the literal's body
    Given an enumeration whose literals carry metadata
    When it is exported and ingested again
    Then the literals carry the same metadata and nothing is dropped

  Scenario: An enumeration multiplicity is written before the typing
    Given an Enumeration usage with multiplicity 0..2
    When it is exported and ingested again
    Then it is written enum modes [0..2] : Mode and reads back with multiplicity 0..2
```
