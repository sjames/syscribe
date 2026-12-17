---
type: Requirement
id: REQ-TRS-SETGEN-004
name: "Writers refuse, or edit in place, an element that has no file of its own"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - mcp
---

A writer shall never apply a change meant for an element without a file of its own to the
file that element's `file_path` points at (GH #578). Such elements are those a
`foreignFormat:` plugin emits, those of an `annotationFormat:` package, those read from a
`sysmlSubmodel: true` package's `.sysml`/`.kerml` files, and the `FeatureDef`s of a
`FeatureModel` sheet's `featureTree:`.

1. {#refuse} `set`, `move` and the MCP `update_element`, `move_element`, `delete_element`
   and `apply_changes` tools (and the web server's element write routes) refuse a plugin,
   annotated-source or SysML element with exit 1 (MCP: a tool error), writing nothing. The
   message names where the element's fields are authored: the plugin alias and its source
   package, the marker comment as `file:line`, or the `.sysml` file.
2. {#feature-tree} `set` and MCP `update_element` on a `featureTree:` entry edit that entry in
   place in the sheet's `featureTree:` list: only the entry's own lines change, and every
   other byte of the sheet is kept. An edit the entry cannot take (its `name`, which is its
   place in the tree, or its body; a flow-style entry) is refused, naming the sheet and the
   entry. `move` and `delete` of an entry are refused, naming the sheet and the entry.
