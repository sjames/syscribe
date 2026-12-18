---
type: TestCase
id: TC-TRS-LSP-023
name: "The document-local pass publishes first, agrees with the whole model and is fast"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_validate_on_type.rs
verifies:
  - REQ-TRS-LSP-023
tags:
  - lsp
  - diagnostics
---

The agreement scenario is the unit test `local_codes_agree_with_the_whole_model` in
`crates/syscribe/src/lsp/overlay.rs`; the latency scenario is `#[ignore]`d (run with `--ignored`), as
a timing assertion under the parallel suite would be flaky.

```gherkin
Feature: The document-local fast path

  Scenario: the first publish after an edit is the document-local pass
    Given an open requirement with a whole-model W005 published
    When a title: field is typed into its buffer
    Then the first publishDiagnostics after the edit includes E025 and still includes W005
    And it carries the buffer's version

  Scenario: the document-local codes agree with the whole model
    Given this repository's model, the test fixture, and the fixture with documents that raise E001, E002, E004, E006, E007, E008, E011, E013, E020, E025, W001, W006, W008, W047 and W048
    When each file is validated alone and with the whole model
    Then the findings of the document-local codes are the same

  Scenario: the document-local pass is fast on a large model
    Given a synthetic model of 10,000 elements and a debounce of 0
    When an open requirement's id is edited
    Then the document-local publish arrives in under 100 ms
```
