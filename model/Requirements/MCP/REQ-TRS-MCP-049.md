---
type: Requirement
id: REQ-TRS-MCP-049
name: "update_element keeps the formatting of the frontmatter it does not change"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: Decisions::MCPServerADR
tags:
  - mcp
  - mutation
---

The frontmatter field update shared by the MCP `update_element` tool, the `update` operation of
`apply_changes` and the web server's `PUT /api/elements/{qname}` route
(`syscribe_model::mutate::apply_update_fields`) shall change only the top-level keys named in
`fields` and leave every other byte of the file as it was (GH #405).

## Behaviour

- **Changed key.** The key's whole block (its key line and its indented continuation lines, list
  items and nested maps) is replaced with the serialised new value. A changed block keeps the
  continuation indentation the file used for that key, and a one-line value keeps a trailing
  inline comment. A field whose new value equals the value already in the file is not rewritten.
- **Removed key** (JSON `null`). The key's block is deleted. Comment lines and blank lines above it
  are kept.
- **Added key.** Appended at the end of the frontmatter, in the order given. A list or map value
  is indented the way the file indents an existing top-level value of the same kind (a file that
  writes `  - item` lists gets an added list in that style, GH #596); with none to follow, the
  serialiser's own layout is used.
- **Everything else is byte-identical**: full-line and inline comments, blank lines, key order,
  quoting style, the blocks of keys that did not change, the delimiters and the body (unless `doc`
  is given, which replaces only the body).
- **Comments.** A comment line directly above a changed key stays where it is; comment lines and
  blank lines that follow the last content line of a block belong to the gap before the next key
  and are never touched.
- **Fallback.** When the frontmatter cannot be split into top-level blocks safely, the whole
  frontmatter is re-serialised as before: no frontmatter, frontmatter that does not parse or is not
  a mapping, a carriage return anywhere in it, a flow-style or sequence document, a complex (`?`),
  quoted, anchored or tagged top-level key, a document marker or directive, a merge key, an alias
  whose anchor lives in another block, or any other line at column 0 that is not a plain key.
- **Equivalence.** The written frontmatter always parses to the same YAML mapping the whole
  re-serialisation would produce; if the format-preserving result does not, the fallback is used.

## Rationale

Clients that keep a user's formatting (a canvas editor for the model, a human with commented
frontmatter) had to edit the YAML themselves and use the binary only to validate, because the
whole re-serialisation dropped comments, quoting and layout everywhere in the frontmatter. With
this, they can use the guarded write path (re-validation and the referential-integrity gate) for
structural fields such as `features:`, `connections:`, `layout:`, `shapes:` and `edges:`.
