---
type: TestCase
id: TC-TRS-MCP-054
name: "Requests before initialize get -32601 and the session then proceeds normally"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_lifecycle.rs
verifies:
  - REQ-TRS-MCP-051
tags:
  - mcp
  - lifecycle
---

Spawns `syscribe mcp --no-watch` and pipes JSON-RPC lines into stdin, reproducing GH #615.

```gherkin
Feature: Messages sent before initialize

  Scenario: a request before initialize gets method-not-found and the session proceeds
    Given a fixture model directory
    When server/discover, initialize, notifications/initialized and tools/list are sent in that order
    Then server/discover is answered with JSON-RPC error -32601
    And initialize is answered with the server info
    And tools/list returns the tools including get_element
    And the process exits with code 0 when stdin closes

  Scenario: notifications and several requests before initialize are tolerated
    Given a fixture model directory
    When a notification, server/discover, tools/list and ping are sent before initialize
    Then server/discover and tools/list are answered with -32601
    And ping is answered with a result
    And the session after initialize lists the tools

  Scenario: an unknown method after initialize gets method-not-found and the server keeps serving
    Given the server has completed the initialize handshake
    When server/discover and then tools/list are sent
    Then server/discover is answered with -32601
    And tools/list returns the tools

  Scenario: stdin closing before initialize is a clean exit
    Given a fixture model directory
    When server/discover is sent and stdin is closed
    Then server/discover is answered with -32601
    And the process exits with code 0
```
