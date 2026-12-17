---
type: Requirement
id: REQ-TRS-PLUGIN-002
name: "A generator plugin turns model elements into files that Syscribe writes and records in a manifest"
status: draft
reqDomain: software
reqClass: system
tags:
  - plugins
  - generators
---

A project shall be able to generate files from the model (interface stubs, glue, ARXML) with an external program, with no generator in the core: `syscribe generate <alias> [--config C] [--out DIR] [--dry-run]` (GH #373, ADR-SYS-GEN-001).

## Behavior

- **Configuration.** `[plugins.<alias>]` in `.syscribe.toml` with `kind = "generator"` and the existing keys (`command`, `args`, `timeout_ms`), plus an optional `out` (default output directory, relative to the model root; default `generated/<alias>`). A generator named by `foreignFormat:` or `ingest-results --format plugin:`, or a plugin of another kind named by `generate`, is `E552`.
- **Request.** Syscribe spawns the command and writes one JSON object to its stdin: `protocolVersion` (1), `alias`, `modelRoot` and `outDir` (both absolute), `config` when given, `exportSchemaVersion`, and `elements`, the element list of `export --resolved`, projected onto the configuration when `--config` is given (then also `effectiveParameters`).
- **Response.** The plugin writes one JSON object to stdout: `{files: [{path, content, sources}], diagnostics}`. `sources` lists the ids or qualified names of the elements the file was generated from; `diagnostics` (strings, or objects with a `message`) are relayed to the user. Unknown fields are rejected.
- **Syscribe writes the files.** Each `path` is relative to the output directory; an absolute path, a `..` or empty segment, a backslash, a duplicate path or the manifest's own name is refused, as is a `sources` entry that names no element that was sent. Any refusal, and any failure to run the plugin (not found, non-zero exit, `timeout_ms` exceeded, invalid envelope), is `E554` and nothing is written. Writes go through the shared write layer, so `--dry-run` writes nothing and `[agents] protected_paths` apply. A file whose content is unchanged is not rewritten; a file a previous run recorded and the generator no longer produces is removed.
- **Manifest.** Syscribe writes `<out>/.syscribe-generated.json`: `schemaVersion`, `generator` (the alias), `protocolVersion`, `config` (or null), and `files` sorted by path, each with `path`, `contentHash` (`blake3:` of the bytes written) and `sources`, each source with `ref` (as the generator wrote it), `qname`, `id` when the element has one, and `projectionHash` (the element's suspect projection hash at generation time). The manifest carries no timestamp.
- **Header.** Every generated file starts with a header naming the generator and its source element ids and saying it must not be edited, in the target language's comment style; writing it is the generator's job and part of the documented contract.
- **Same trust level** as the other plugins: no sandbox, only the `timeout_ms` kill.

## Acceptance

`generate` on a worked example writes the generated files and the manifest; a path-traversal attempt, a crash and a timeout each fail with `E554` and write nothing; `--dry-run` writes nothing; `--config` sends the projected elements. The contract and the manifest schema are documented in `docs/model-guide/generators.md`, `syscribe help generate` and the spec (§12.8.2).
