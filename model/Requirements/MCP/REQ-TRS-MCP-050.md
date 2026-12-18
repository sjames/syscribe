---
type: Requirement
id: REQ-TRS-MCP-050
name: "A guarded write revalidates the edited files incrementally and decides exactly as the full path"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: Decisions::MCPServerADR
tags:
  - mcp
  - mutation
  - performance
---

The guarded write shared by the MCP write tools, the web server's write routes and the CLI's
`set` (`syscribe_model::mutate`) shall build its candidate model by splicing the files the edit
changed into the loaded model, as the editor's incremental revalidation does (`REQ-TRS-LSP-053`,
`ADR-SYS-LSP-006`), instead of walking a copy of the whole model, and shall decide every write as
the full path does (GH #583).

## Behavior

1. {#splice} The edit is still made in a candidate copy of the model; only the files it changed
   are read back, and when every one is a model document they are spliced into the loaded model
   (`incremental::Revalidator::splice`), a removed file included. Any other change (the
   configuration, a sidecar, a companion file) or an edit the splice cannot reproduce walks the
   copy instead.
2. {#identical} Written or refused, the reason, the new and resolved errors and warnings, the diff,
   the candidate the caller inspects and the findings kept as the next baseline equal those of the
   reference path that walks the copy (`mutate::guarded_write_cached`). Validation is the same full
   validation; the incremental path has no rule of its own.
3. {#one-model} The loaded model is moved into the write, not copied, so one model is held
   (`REQ-TRS-MCP-MEM-000`). After a dry run or refusal the edit is spliced back out and the model is
   as it was, without reading the model again. After a commit the spliced model is the store's
   model when the files on disk differ from those before the write only at the files it changed,
   with the content it validated; otherwise the store reads the model again.
4. {#reads} The MCP store validates its model at most once per model state: the read tools and the
   first write's baseline share that validation.
5. {#measured} The stages of a guarded write and of the store's refresh after it are measured on
   the 10,000-element synthetic models (`stage_timer`) and reported before and after.
