---
id: REQ-TRS-REPO-011
type: Requirement
name: "The remaining MCP tools, the language server's references and workspace symbols, and the web detail panel shall include peer elements read-only"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

Completing `REQ-TRS-REPO-008` (GH #548), with `[repos]` configured:

- **MCP**:
  - `list_by_type` **shall** accept an opt-in flag, as the CLI `list --repos` does, that adds
    peer elements of the type, each with `"repo"`.
  - `search_text` **shall** include matching peer elements, each with `"repo"`.
  - `follow`, `tree`, `children`, `context` and `graph_query` **shall** accept a peer element as
    their start and report the local elements linking to it. Links inside the peer model are
    not followed: a peer element is a leaf.
  - The coverage tools **shall** accept the same opt-in flag as the CLI `--repos` coverage view
    (`REQ-TRS-REPO-010`).
- **Language server**:
  - `references` on a cross-repo reference **shall** return every local location that
    references the same peer element.
  - `workspace/symbol` **shall** include peer elements, labelled with their repo, pointing at
    the peer file.
  - Rename on a peer element **shall** stay refused.
- **Web browser**: the peer detail panel **shall** list the local elements linking to the peer
  element ("linked from"). `export-html` and `stats` **shall** accept the same opt-in `--repos`
  coverage view.

Without the opt-in flags, and without `[repos]`, every output is unchanged. A tool that cannot
sensibly take a peer element **shall** say so in its error instead of reporting the element as
missing.

**Acceptance criteria:** against `qual/fixtures/TC-TRS-REPO/clean/model`:
- MCP `list_by_type` for `PartDef`, with the flag, includes the peer `Board` with
  `"repo": "sensing"`.
- MCP `follow`/`context` on `REQ-SEN-001` name `TC-HUB-001`.
- LSP `references` on `Sensing::SensorUnit` in `HomeHub.md` returns that location.
- LSP `workspace/symbol` for `SensorUnit` includes the peer element.
- `/ui/detail/REQ-SEN-001` lists `TC-HUB-001` under "linked from".
