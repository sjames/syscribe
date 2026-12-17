---
type: Package
name: Interfaces
foreignFormat: aidl
---

The head unit's service interfaces, authored as Android Interface Definition
Language (`.aidl`) files in the usual `com/example/...` package directories.
The whole subtree is handed to the `aidl` plugin (`../aidl_plugin.py`, declared
in `.syscribe.toml`), which emits one `InterfaceDef`, `ItemDef` or
`EnumerationDef` per AIDL declaration and a `Package` per segment of each AIDL
`package`.
