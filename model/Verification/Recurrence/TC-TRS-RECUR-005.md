---
type: TestCase
id: TC-TRS-RECUR-005
name: "syscribe due lists the agenda sorted by date as text, JSON or iCalendar, filters by type and configuration, gates with --overdue, and MCP due returns the same"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-005
---

Verifies `syscribe due`: sorting by due date, `--type`, `--within`, `--as-of today`, a malformed date as a usage error, `--overdue` exiting 2, `--format ics` writing a VTODO with DUE and RRULE per element, `--config` leaving out deselected elements, and the read-only MCP `due` tool (`crates/syscribe/tests/mcp_due.rs`).

```gherkin
Feature: The due command

  Scenario: Sorted agenda
    Given a monthly alarm test, a yearly service and a passport
    When due is run as of 2026-12-23
    Then they are listed alarm, passport, service

  Scenario: The overdue gate
    Given the same model
    When due --overdue is run as of 2027-06-01
    Then it exits 2
```
