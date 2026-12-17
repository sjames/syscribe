---
type: ADR
id: ADR-SYS-GEN-001
name: "Generators as stdio plugins: Syscribe writes the files and a hash manifest, and checks them for drift"
status: proposed
tags:
  - plugins
  - stdio
  - generators
---

## Context

The model is the source of truth for an interface: its `operations:`, parameters and types. Nothing
generated interface stubs, glue or ARXML from it (GH #373, part of #363). `build-config` generates
build-system files and `export`/`export-sysml` dump the graph, but any code written from those dumps
lives outside the model's view: nobody can tell whether a checked-in stub still matches the
interface it was generated from, or whether someone edited it by hand.

The import direction already has a process model (`ADR-SYS-PLUGIN-002`): a `[plugins.<alias>]` entry
in `.syscribe.toml`, one JSON request on the plugin's stdin, one JSON envelope on its stdout, a
`timeout_ms` kill, no sandbox. Its addendum for results plugins (`REQ-TRS-RESPLUG-001`) added a
`kind` key to the same table, with `E552` when a plugin's kind does not match the use it is put to.

## Decision

1. **A generator is a plugin of `kind = "generator"`** in the existing `[plugins.<alias>]` table, not a
   separate `[generators.<alias>]` table. It keeps `command`, `args` and `timeout_ms`, and the spawn
   code, unchanged, and adds two optional keys: `out` (the default output directory, relative to the
   model root) and `validate` (opt-in drift findings in `validate`). One table and one `kind` check
   mean `E552` already covers every misuse: a generator named by `foreignFormat:` or by
   `ingest-results --format plugin:`, or a foreign/results plugin named by `generate`. A second table
   would have needed its own alias namespace, its own "unknown key" rules and a rule for an alias
   declared in both.
2. **Protocol.** `syscribe generate <alias> [--config C] [--out DIR] [--check] [--dry-run]` writes
   `{protocolVersion: 1, alias, modelRoot, outDir, config?, exportSchemaVersion, elements,
   effectiveParameters?}` to the plugin's stdin. `elements` is the element list of
   `export --resolved` (frontmatter, body, reverse links), projected onto the configuration when
   `--config` is given. The plugin answers `{files: [{path, content, sources}], diagnostics}`.
3. **Syscribe writes, the plugin does not.** The plugin only returns content. Syscribe checks every
   path (relative, inside `--out`, no `..`, no duplicates, never the manifest), every source (it must
   name an element that was sent), and only then writes, through `fsio`, so `--dry-run` and the agent
   `protected_paths` guard apply. One bad file rejects the whole response; nothing is written.
4. **A manifest records what was generated from what.** `<out>/.syscribe-generated.json` holds the
   alias, the configuration and the protocol version, and per file its content hash and, per source
   element, that element's suspect projection hash (`suspect::projection_hash`) at generation time.
   It has no timestamp, so regenerating an unchanged model rewrites nothing. Only a file the
   manifest names is ever removed when the generator stops producing it, as with
   `diagram export --all`'s `.syscribe-generated` list.
5. **Drift.** `generate --check` writes nothing and exits 2 when a generated file was edited by hand
   (content hash), when a source element changed or disappeared since generation (projection hash),
   or when the generator's fresh output differs from what is on disk (including files missing or
   left over). Errors exit 1. With `validate = true` on the entry, `validate` reports the first two
   kinds, read from the manifest alone, as `W554`; it never spawns the generator.
6. **Ownership.** Generated files are never edited by hand. Each starts with a header naming the
   generator and the source element ids, in the comment style of the target language; writing it is
   the generator's job, part of the contract. Round-tripping code edits back into the model is out of
   scope: the import plugins cover the reverse direction.
7. **Same trust level** as every other plugin: a plain OS subprocess with the user's rights, bounded
   only by `timeout_ms`. A failure to run (no entry, not found, crash, timeout, invalid envelope,
   refused path) is `E554` and nothing is written.

## Consequences

- Generators live outside the core, in any language; the reference generator writes AIDL stubs from
  `InterfaceDef` `operations:` (`examples/generators/aidl-stub/`), the reverse of the AIDL import
  plugin.
- The source hashes reuse the suspect projection, so an editorial change (`extRef:`, `status:`, …) to
  a source does not make its output stale, exactly as it does not make a trace link suspect. The
  projection also leaves out `name:`; a generator that writes it is still caught by `--check`,
  which compares the fresh output, but not by `validate`'s manifest-only `W554`.
- A generator that writes non-deterministic content (a timestamp) makes `--check` fail every time;
  determinism is part of the contract.
- `--check` runs the generator, so a CI job that gates on it needs the generator's runtime.
  `validate` only reads the manifest and needs nothing.
