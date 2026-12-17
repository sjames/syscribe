---
type: Requirement
id: REQ-TRS-CODESYM-002
name: "A change to a baselined code symbol makes the implementedBy link suspect"
status: draft
reqDomain: software
reqClass: system
tags:
  - traceability
  - suspect-links
---

The suspect-link machinery (`ADR-SYS-SUSLINK-001`) shall cover `implementedBy: path#symbol`
entries, so that a change to the symbol's source after review is flagged (GH #564).

## Behavior

- `traceBaselines:` may hold the key `path#symbol`, exactly as written in `implementedBy:`, whose
  value is `blake3:<hex>` of the symbol's source text: from the start of the line where the matcher
  matched the definition to the end of the line holding its closing brace, found by brace counting.
  When the text holds no `{`, or the braces do not balance before the next matched definition, the
  extent ends just before the line of the next matched definition, or at the end of the file. Line
  endings are normalized and surrounding whitespace trimmed before hashing.
- A stored hash that differs from the current one is `W090`, naming the code symbol. An edit outside
  the extent does not change the hash.
- `suspect list` shows suspect and unbaselined code symbols with the links; `suspect accept
  <elem> <path#symbol>`, `--all` and `--all-unbaselined` baseline them, and `--all-unbaselined`
  never overwrites an existing baseline. The MCP `suspect_list` and `suspect_accept` tools include
  them.
- Opt-in and additive: an unbaselined symbol is silent in `validate`; a baselined symbol whose file
  is missing, has no matcher or no longer defines the symbol is not `W090` (`W023`/`W089` own that).
