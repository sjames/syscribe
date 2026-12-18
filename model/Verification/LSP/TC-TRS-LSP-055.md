---
type: TestCase
id: TC-TRS-LSP-055
name: "One-file-edit revalidation of a 10,000-element model within 300 ms in release (benchmark)"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe-model/tests/incremental_validation.rs
testFunctions:
  - benchmark_one_file_edit_on_10k_elements
verifies:
  - REQ-TRS-LSP-053
tags:
  - lsp
  - diagnostics
  - performance
---

The benchmark of GH #429. It is `#[ignore]`d and non-gating in the default suite (a timing assertion
under the parallel test run would be flaky, and a debug build is several times slower); it asserts
the 300 ms target only in a release build:

`cargo test --release -p syscribe-model --test incremental_validation -- --ignored --nocapture`

It prints the stages of a load (walk, resolver, revalidator index), of a full validation (per stage,
from `stage_timer`), and for four one-file edits (a status, a reference, an id, a new file) the splice,
the whole-model findings and the projected findings of one Configuration, plus a memoized repeat. The
end-to-end LSP measure is the ignored `the_document_local_pass_answers_in_under_100_ms_on_10k_elements`
in `crates/syscribe/tests/lsp_validate_on_type.rs`, which in a release build also asserts the
whole-model publish within 300 ms.

```gherkin
Feature: Revalidation latency on a large model

  Scenario: a one-file edit of a 10,000-element model
    Given a synthetic product line and a synthetic flat model of 10,000 elements each, loaded once
    When a requirement's status, a test case's reference, a requirement's id or a new file is edited
    Then the whole-model findings take at most 300 ms in a release build
    And the findings of the CONF-SYN-001 projection take at most 300 ms
    And asking again for the same overlay is answered from the memo
```
