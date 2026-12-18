---
type: TestCase
id: TC-TRS-LSP-044
name: "documentLink links resolvable ids, qualified names and item citations in prose, and nothing for unknown tokens or code"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-044
tags:
  - lsp
  - traceability
---

The token scanner is also unit-tested in `crates/syscribe/src/lsp/links.rs`.

```gherkin
Feature: Document links

  Scenario: links cover resolvable ids in prose and free-text fields and none for unknown tokens
    Given REQ-TR-003's body names REQ-TR-001, `REQ-TR-002`, Parts::TraceUnit, REQ-TR-002#latency, REQ-TR-002 item 2, REQ-NOPE-999 and REQ-TR-002#nope
    And its name field names REQ-TR-002, a text fence names REQ-TR-001 and a gherkin fence names REQ-TR-002
    When documentLink is asked for the file
    Then the resolvable ids, the qualified name and both citations are links
    And REQ-NOPE-999 and the missing item are not
    And the text fence and the derivedFrom line have no link, the gherkin fence and the name line have one
    And REQ-TR-001 targets its file with a tooltip naming "Top requirement"
    And each citation targets REQ-TR-002's file with the cited item's 1-based line as the #L fragment

  Scenario: document link ranges follow the unsaved buffer
    Given REQ-TR-003 is open with an unsaved line naming REQ-TR-001 inserted after the frontmatter
    When documentLink is asked
    Then the inserted line is linked and every range covers its token in the edited text
```
