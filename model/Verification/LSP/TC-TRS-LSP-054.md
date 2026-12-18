---
type: TestCase
id: TC-TRS-LSP-054
name: "Incremental findings equal a full validation for random edits (property test)"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/incremental_validation.rs
testFunctions:
  - incremental_findings_equal_a_full_validation
verifies:
  - REQ-TRS-LSP-053
tags:
  - lsp
  - diagnostics
  - performance
---

A seeded property test (`SYSCRIBE_INCR_SEED`, `SYSCRIBE_INCR_CASES` widen or vary a run). For each
model a `Revalidator` is built once over the loaded elements; every case draws a random overlay of one
or two documents, compares its findings with a full walk and validation of a copy of the model with
the overlay written to disk (then restored), and asks again to check the memo. The models are the LSP
test fixture, `examples/single-file-feature-model` (a `featureTree:` sheet, Configurations),
`examples/reqif-overlay` (imported requirements with overlays: the re-walk path),
`examples/ple-fixture`, and synthetic product-line and flat models. The two feature models are also
compared in the projection of one Configuration. Findings are compared as multisets of code, file,
message and severity. The unit tests `the_overlay_validates_like_the_saved_edit` and
`an_unchanged_overlay_validates_like_the_disk_model` in `crates/syscribe/src/lsp/overlay.rs` cover the
LSP's use of the same API.

```gherkin
Feature: Incremental revalidation matches a full validation

  Scenario Outline: a random edit of a model
    Given the model <model> loaded once
    When a random overlay of one or two documents is laid over it
    Then the incremental findings equal those of a full walk and validation of the saved edit
    And asking again for the same overlay returns the same findings
    And with a Configuration selected the projected findings equal those of the saved edit's projection

    Examples:
      | model                          |
      | the LSP fixture                |
      | the single-file feature model  |
      | the imported-overlay example   |
      | the product-line fixture       |
      | a synthetic product line       |
      | a synthetic flat model         |
```
