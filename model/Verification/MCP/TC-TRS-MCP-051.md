---
type: TestCase
id: TC-TRS-MCP-051
name: "Incremental guarded writes decide exactly as the full path for random writes (property test)"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/guarded_write_incremental.rs
testFunctions:
  - incremental_guarded_writes_equal_the_reference
verifies:
  - REQ-TRS-MCP-050
tags:
  - mcp
  - mutation
  - performance
---

A seeded property test (`SYSCRIBE_GW_SEED`, `SYSCRIBE_GW_CASES` widen or vary a run). Each case draws a
random write: the edits of the incremental-validation property test (`TC-TRS-LSP-054`, shared in
`tests/synth/edits.rs`: a reference retargeted, added or removed, an id, status, name or type changed,
the YAML broken, an element emptied, a feature flipped, a sheet row added or removed, a new file, two
files at once) plus what a write tool does: remove a file, create one in a new package directory, write
a file that is not a model document (`.syscribe.toml`, an SVG, a note). Every write runs as a dry run
and as a commit through the reference path (`guarded_write_cached`, the copy walked) and through the
incremental one (`guarded_write_live`), the model put back in between. The outcome (written, reason,
the four deltas as multisets, the diff), the inspected candidate and the committed findings must be
equal; after a dry run or refusal the incremental path's model must equal the loaded one field for
field, and after a commit a walk of the model as written. The models are the LSP test fixture,
`examples/single-file-feature-model`, `examples/reqif-overlay` (read-only base files: the model guards
refuse), `examples/ple-fixture`, and synthetic product-line and flat models. The ignored benchmark
`benchmark_guarded_write_on_10k_elements` in the same file and `mcp_write_latency` in
`crates/syscribe/tests/` measure the stages and the MCP round trip on 10,000 elements.

```gherkin
Feature: The incremental guarded write decides as the full path

  Scenario Outline: a random write to a model
    Given the model <model> loaded once, with its baseline findings
    When a random write is made through the reference path and through the incremental path
    Then both are written or both refused, for the same reason
    And the new and resolved errors and warnings, the diff and the inspected candidate are equal
    And after a dry run or refusal the loaded model is as it was
    And after a commit the kept model equals a walk of the model as written

    Examples:
      | model                          |
      | the LSP fixture                |
      | the single-file feature model  |
      | the imported-overlay example   |
      | the product-line fixture       |
      | a synthetic product line       |
      | a synthetic flat model         |
```
