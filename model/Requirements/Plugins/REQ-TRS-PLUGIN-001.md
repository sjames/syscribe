---
type: Requirement
id: REQ-TRS-PLUGIN-001
name: "A reference AIDL plugin imports software interface descriptions as interface and item definitions"
status: draft
reqDomain: software
reqClass: system
tags:
  - plugins
  - interop
  - interfaces
---

The project shall ship a reference stdio foreign-format plugin (ADR-SYS-PLUGIN-002) that imports Android Interface Definition Language (`.aidl`) files into the model, with no AIDL parser in the core (GH #372). It is the first of the interface importers (AIDL, Franca IDL, AUTOSAR ARXML, C/C++ headers) and fixes the mapping the others reuse.

## Behavior

- **Location and runtime.** The plugin lives under `examples/stdio-plugins/aidl/`, is Python 3 with the standard library only, and runs with no install step. A package `_index.md` with `foreignFormat: aidl` and a `[plugins.aidl]` entry in `.syscribe.toml` select it.
- **Mapping.** An AIDL `package` becomes nested namespaces under the foreign package (one `Package` per dotted segment). An `interface` becomes an `InterfaceDef` whose methods are `operations:`; each parameter keeps its direction (`in`, `out`, `inout`; none written is `in`) and type, and a non-`void` result is `returnType`. `oneway`, on the interface or on the method, is `isAsync: true`. A `parcelable` with fields becomes an `ItemDef` with `features:`; an `enum` becomes an `EnumerationDef` with `values:`; a `const` becomes a feature with `isConstant: true` and `value:`.
- **Types.** AIDL primitives map to `ScalarValues` (`int`/`long`/`byte` to `Integer`, `float`/`double` to `Real`, `boolean` to `Boolean`, `String`/`CharSequence`/`char` to `String`). An array or `List<T>` is multiplicity `0..*` on the element type; `@nullable` on a single value is multiplicity `0..1`. A user-defined type name is resolved through the file's `import`s, then its own package, and written as the qualified name of the element the plugin emits for it.
- **Trace.** Every emitted element carries `implementedBy: <path relative to the model root>.aidl#<Name>`, so the §12.8 implementation leg is closed and `W023` checks the file.
- **Robustness.** An annotation the plugin does not know, syntax it cannot parse and a type it cannot map become `diagnostics` entries naming the file and line; the plugin never fails on them and keeps the declarations it could read.
- **Determinism.** The same input files give byte-identical output: files are read in sorted order and elements are emitted in a stable order with stable qualified names.

## Acceptance

A worked example (`examples/stdio-plugins/aidl/`: a small car media and navigation AIDL set with at least two interfaces, a parcelable, an enum, a oneway callback interface and an import between files, a model declaring `foreignFormat: aidl`, and a README) validates with no errors through the real plugin. `docs/model-guide/stdio-plugins.md` documents the envelope for interface-style input and the AIDL mapping table.
