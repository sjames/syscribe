# stdio Plugin Example: AIDL interface importer (Python)

A reference **interface-description plugin** (GH #372, `REQ-TRS-PLUGIN-001`):
it imports Android Interface Definition Language (`.aidl`) files into a
Syscribe model as `InterfaceDef`, `ItemDef` and `EnumerationDef` elements,
through the ordinary stdio plugin protocol (`ADR-SYS-PLUGIN-002`,
`docs/model-guide/stdio-plugins.md`). Syscribe itself has no AIDL parser.

The AIDL files describe an invented car head unit: a media service, its
one-way callback, a navigation service, a `MediaItem` and a `Waypoint`
parcelable and a `PlaybackState` enum. They are written for this example and
not taken from any Android source.

## Layout

```
aidl_plugin.py               the plugin: standard-library Python 3, no install step
test_aidl_plugin.py          its unit tests (python3 test_aidl_plugin.py)
model/
  .syscribe.toml             [plugins.aidl] and a [matchers] pattern for .aidl
  _index.md                  root package
  Interfaces/
    _index.md                foreignFormat: aidl  -> the whole subtree goes to the plugin
    com/example/car/media/   IMediaService, IMediaCallback (oneway), MediaItem, PlaybackState
    com/example/car/nav/     INavigationService (imports media.PlaybackState), Waypoint
  Tests/TC-AIDL-001.md       a native TestCase naming three imported interfaces
```

## Running it

```bash
cargo build -p syscribe   # once

# The raw envelope the plugin returns (no merge, no validation)
./target/debug/syscribe -m examples/stdio-plugins/aidl/model plugins run aidl --dry-run

# Validate: the plugin runs inside the model walk; its elements are checked like any other
./target/debug/syscribe -m examples/stdio-plugins/aidl/model validate

# The plugin's own tests
python3 examples/stdio-plugins/aidl/test_aidl_plugin.py
```

`validate` reports **0 errors and 2 `W007` warnings** ("defined but never used
as a supertype or type") on the two services, `IMediaService` and
`INavigationService`: nothing in this small model types a part or port by
them. The types used only in operation signatures (`IMediaCallback`,
`MediaItem`, `Waypoint`) count as used. The cross-package import, every operation
type and every `implementedBy:` resolve: no `W404`, `W023` or `W089`.

## What the plugin emits

`package com.example.car.media;` becomes the packages `com`, `com::example`,
`com::example::car` and `com::example::car::media` under `Interfaces`. Each
declaration becomes one element, named by its qualified name, for example
(`MediaItem.aidl`, as the merged frontmatter reads):

```yaml
type: ItemDef
name: MediaItem
implementedBy: Interfaces/com/example/car/media/MediaItem.aidl#MediaItem
features:
  - {name: MAX_ARTWORK_BYTES, typedBy: ScalarValues::Integer, isConstant: true, value: 262144}
  - {name: mediaId, typedBy: ScalarValues::String}
  - {name: artist, typedBy: ScalarValues::String, multiplicity: "0..1"}   # @nullable
  - {name: durationMs, typedBy: ScalarValues::Integer, default: 0}
  - {name: genres, typedBy: ScalarValues::String, multiplicity: "0..*"}   # List<String>
  - {name: artwork, typedBy: ScalarValues::Integer, multiplicity: "0..*"} # @nullable byte[]
```

The full mapping table is in `docs/model-guide/stdio-plugins.md`, section 11.

- Methods become `operations:`; `in`/`out`/`inout` are kept as `direction`;
  `oneway` (on `IMediaCallback`, and on `IMediaService.seekTo` alone) is
  `isAsync: true`.
- Types resolve through the file's `import`s, then the enclosing
  declarations, then the file's own package, to the qualified name of the
  element the plugin emits for them.
- Every declaration has `implementedBy: <path>.aidl#<Name>`, relative to the
  model root. `W023` checks the file exists; the `[matchers]` pattern in
  `.syscribe.toml` lets `W089` check the declaration is still in it (no
  built-in matcher covers `.aidl`, so without the pattern `W089` is silent).
  `W023` and `W089` look at the `InterfaceDef`s only, as for any element.
- Symbol drift works as for any element: `suspect accept` stores the
  baseline in `Interfaces/_index.md`, under `elementBaselines:` keyed by the
  element's qualified name (the elements have no file of their own), and
  `validate` reports a later change to the declaration as `W090`:

  ```bash
  M=examples/stdio-plugins/aidl/model
  ./target/debug/syscribe -m $M suspect list                 # six unbaselined declarations
  ./target/debug/syscribe -m $M suspect accept \
      Interfaces::com::example::car::media::MediaItem \
      Interfaces/com/example/car/media/MediaItem.aidl#MediaItem
  # edit a field of MediaItem, then:
  ./target/debug/syscribe -m $M validate                     # W090 on Interfaces/_index.md
  ```

  An edit outside the declaration (the file's header comment, another
  declaration) does not make it suspect. The checked-in example carries no
  baselines; try this on a copy.

## Diagnostics

Anything the plugin cannot read becomes a `diagnostics` entry naming the file
and line, folded by Syscribe into one `W551` on `Interfaces/_index.md`; the
declarations it could read are still emitted. Try it: add `@Frobnicate` before
`interface IMediaService`, or delete a `;`, and run `validate`.

Reported: unknown annotations, syntax errors (the member or declaration is
skipped), `Map`, `IBinder`/file-descriptor platform types and generic type
parameters (`typedBy` left out), a type no `.aidl` file declares, an import
that names nothing, a `oneway` method with an `out` parameter or a result, and
a declaration repeated in two files.

## Re-running

The output depends only on the files: they are read in sorted order and
declarations are emitted in file order, so two runs give byte-identical
envelopes. A change to an `.aidl` file shows up as a change to the imported
elements on the next `validate`, `show` or `export`.
