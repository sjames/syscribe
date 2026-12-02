---
id: REQ-TRS-REPO-008
type: Requirement
name: "The MCP server, the language server and the web browser shall resolve and show peer elements read-only, as the CLI read queries do"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

The long-running front ends **shall** see peer elements as the CLI read queries do
(`REQ-TRS-REPO-004`, GH #545). Each installs the `repoImports:` mounts of the model it serves
when `[repos]` is configured.

- **MCP server**: a read tool that looks an element up by reference (fetching one element,
  checking a reference, tracing or listing what verifies one, impact) **shall** resolve a
  reference that only a peer element matches. It returns that element with `"repo": "<alias>"`
  and its peer file, marked read-only. A search tool **shall** include matching peer elements,
  each carrying `"repo"`. A write tool **shall** refuse a peer element, as today.
- **Language server**: go-to-definition on a cross-repo reference in a local file **shall** go
  to the peer element's file. Hover **shall** show the peer element tagged with its repo. A
  peer reference **shall not** be reported as unresolved by any LSP-specific check.
- **Web browser**: `/ui/detail/<ref>` and `/api/elements/<ref>` **shall** render or return a
  peer element named by its mount path, peer qname or stable id, tagged with its repo and
  read-only, with no edit controls. The write routes refuse it.

With no `[repos]` configured, every output is unchanged.

**Acceptance criteria:** against `qual/fixtures/TC-TRS-REPO/clean/model`, fetching
`REQ-SEN-001` and `Sensing::SensorUnit` through MCP returns them with `"repo": "sensing"`. An
MCP search for `SensorUnit` includes the peer element. LSP definition on
`typedBy: Sensing::SensorUnit` in `HomeHub.md` targets the peer `SensorUnit.md`.
`GET /api/elements/REQ-SEN-001` returns the peer requirement with `"repo": "sensing"`, and
`GET /ui/detail/Sensing::SensorUnit` renders it.
