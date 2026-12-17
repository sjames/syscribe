---
type: Requirement
id: REQ-TRS-CODESYM-001
name: "The symbol of an implementedBy path#symbol entry exists in the file"
status: draft
reqDomain: software
reqClass: system
tags:
  - traceability
  - implementation-trace
---

When an `implementedBy:` entry has the form `path#symbol`, the tool shall check that the symbol is
defined in the file, using the `[matchers]` function patterns that `W009` uses (GH #564).

## Behavior

- The path part (before the last `#`) is resolved like any `implementedBy:` path (§12.8); `W023`
  judges the path part only, so `src/x.rs#f` raises `W023` only when `src/x.rs` is missing.
- When the file exists and a matcher covers its extension, the last segment of the symbol (split on
  `::`, `.`, `#`, `/`, as for `testFunctions`) must be captured by one of the extension's patterns.
  Otherwise the element gets one `W089` naming the entry.
- No `W089` on a `draft` element, for a remote URI or package-registry reference, when the file is
  missing (that is `W023`), or when no matcher covers the file's extension (no generic text match).
- Same element types as `W023` (`Part`, `PartDef`, `Interface`, `InterfaceDef`); gateable with
  `--deny W089`.
