---
type: TestCase
id: TC-TRS-MCP-050
name: "update_element rewrites only the changed frontmatter blocks"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/mutate/update.rs
verifies:
  - REQ-TRS-MCP-049
tags:
  - mcp
  - mutation
---

Unit tests in `crates/syscribe-model/src/mutate/update.rs` (`preserve_*` and
`fallback_*` tests).

```gherkin
Feature: Format-preserving frontmatter updates

  Scenario: comments survive a field update
    Given a frontmatter with full-line comments, inline comments and blank lines
    When status is updated
    Then only the status line differs and every comment and blank line is unchanged

  Scenario: quoting of untouched keys is kept
    Given keys written with single and double quotes
    When another key is updated
    Then the quoted keys are byte-identical

  Scenario: a nested list is replaced as a whole block
    Given a features list with nested maps and an inline comment inside it
    When features is updated
    Then the whole old block is gone, the new list is written with the file's indentation
    And the keys before and after it are unchanged

  Scenario: a key is removed
    When a field is set to null
    Then its block is deleted and the comment above it is kept

  Scenario: a key is added
    When a field that is not in the file is given
    Then it is appended at the end of the frontmatter

  Scenario: the body is untouched unless doc is given
    When fields are updated without doc
    Then the body, including its leading blank lines, is byte-identical
    When doc is given
    Then only the body is replaced

  Scenario: unsafe frontmatter falls back to whole re-serialisation
    Given a frontmatter with a flow map, an anchor and alias, a complex key, a directive or a carriage return
    When a field is updated
    Then the output equals the whole re-serialisation

  Scenario: both paths parse to the same mapping
    Given a range of frontmatter inputs and field edits
    When each is updated
    Then the format-preserving output parses to the same mapping as the whole re-serialisation
```
