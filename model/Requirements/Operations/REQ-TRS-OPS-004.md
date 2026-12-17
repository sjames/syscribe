---
type: Requirement
id: REQ-TRS-OPS-004
name: "An operation signature counts as a use of the types it names"
status: draft
reqDomain: software
reqClass: system
tags:
  - operations
---

A type definition that an operation names in its signature shall count as used, so that `W007` ("defined but never used as a supertype or type") is not raised for it (GH #574, found with the AIDL plugin of GH #372).

## Behavior

- On every element that declares `operations:` (a `PortDef`, `InterfaceDef`, `ConnectionDef`, `PartDef` or any other owner), each operation's parameter `typedBy:` (or `type:` when it is not a usage kind such as `Item` or `Part`), its `returnType:` and each entry of its `errors:` (a reference or a list of references) is a use of the definition it names for `W007`.
- The references resolve the way the operation checks resolve them (`W404`, `E670`): from the model root. A reference that does not resolve counts as nothing; `W404` and `E670` report it as before.
- A definition named by no operation signature and by no other use still raises `W007`.
