---
type: TestCase
id: TC-TRS-LSP-043
name: "The call hierarchy lists a requirement's satisfiers and verifying tests, and a test's verified requirements"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-043
tags:
  - lsp
  - traceability
---

```gherkin
Feature: Call hierarchy over satisfies and verifies

  Scenario: incoming calls of a requirement are its satisfiers then its verifying tests
    Given REQ-TR-003 satisfied by TraceUnit, by TraceHelper through a link type extending satisfies, and verified by TC-TR-001 and TC-TR-002
    When incomingCalls of REQ-TR-003 are asked
    Then the callers are TraceHelper, TraceUnit, TC-TR-001, TC-TR-002 in that order
    And TraceHelper's detail says satisfies (via partSat) and its kind is Class
    And TC-TR-001's detail starts with verifies, its kind is Method and its fromRanges start on the verifies line naming REQ-TR-003

  Scenario: outgoing calls of a test are the requirements it verifies
    When outgoingCalls of TC-TR-002 are asked
    Then they are REQ-TR-003 then REQ-TR-002, in the order written, with fromRanges on their lines
    And TraceHelper's outgoing call is REQ-TR-003

  Scenario: a selected configuration hides inactive callers
    Given syscribe.configuration is CONF-FX-001
    When incomingCalls of REQ-TR-003 are asked
    Then TC-TR-002, gated on Features::Link::Sat, is left out
```
