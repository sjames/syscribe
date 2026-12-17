---
type: Requirement
id: REQ-TRS-PLUGIN-003
name: "generate --check reports a generated file that is stale or was edited by hand"
status: draft
reqDomain: software
reqClass: system
tags:
  - plugins
  - generators
---

`syscribe generate <alias> --check` shall tell whether the generated files under the output directory still match the model, so CI can gate on it (GH #373, ADR-SYS-GEN-001).

## Behavior

- **No writes.** `--check` writes nothing.
- **Hand edits.** A file the manifest names whose content hash differs from the recorded one, or that is missing, is reported naming the file.
- **Model changes.** A source element whose current projection hash differs from the recorded one, or that no longer exists, is reported naming the element and the file generated from it. The projection is the suspect projection (`suspect::projection_hash`), so an editorial change does not count. With a recorded configuration, the hashes are taken on the model projected onto it.
- **Fresh output.** Syscribe runs the generator (with the recorded configuration unless `--config` is given) and reports each file whose fresh content differs from the file on disk, each file the generator now produces that is not on disk, and each recorded file it no longer produces.
- **Exit codes.** 0 when nothing is stale; 2 when anything above is reported; 1 on an error (no manifest is stale, not an error; a generator that fails to run is `E554`, exit 1). Each problem is printed on its own line with the reason, followed by the command that regenerates the directory.
- **Opt-in in `validate`.** With `validate = true` on the generator's `[plugins.<alias>]` entry, `validate` reports hand edits, missing files and changed or vanished sources as `W554`, read from the manifest alone; it never runs the generator. Without the key nothing is reported.

## Acceptance

Right after `generate`, `--check` exits 0; after an operation of a source `InterfaceDef` is edited in the model, it exits 2 naming the element; after a generated file is edited by hand, it exits 2 naming the file; `validate` with `validate = true` reports both as `W554`.
