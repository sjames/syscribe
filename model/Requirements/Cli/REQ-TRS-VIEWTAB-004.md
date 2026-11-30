---
type: Requirement
id: REQ-TRS-VIEWTAB-004
name: "An expose target names a package before a sibling view of the same name, and can be written from the model root"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
  - documents
  - view
---

An `expose:` target of a `View`/`ViewDef` shall name what its author means even when a view in the same package has the same name as a package (GH #534).

1. {#relative} A relative target is looked up from the view's namespace outwards. When that finds a `View`/`ViewDef` and an element that is not a view has the same qualified name at the model root, the target names that element: a view named `Requirements` in `Views` with `expose: ["Requirements::*"]` lists the members of the package `Requirements`.
2. {#absolute} A target with a leading `::` (`::Requirements::*`) is resolved from the model root only. A target whose first segment is the name of the root package (`Demo::Requirements::*`) is resolved as the rest of the name from the root.
3. {#w502} A wildcard target (`X::*`, `X::**`) that still resolves to a view selects nothing and is warning `W502`, which names the leading `::` form.
