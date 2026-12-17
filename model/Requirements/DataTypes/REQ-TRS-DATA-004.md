---
type: Requirement
id: REQ-TRS-DATA-004
name: "A literal payload value is checked against its field type's range"
status: draft
reqDomain: software
reqClass: system
tags:
  - data-types
---

A literal value given to an event payload field shall lie within the `range:` of the `AttributeDef` that types the field (GH #571, left from GH #366 item 2).

## Behavior

- In an executable state machine, a `send` through a port typed by a `PortDef` gives each payload field a value. When the field of the item's `ItemDef` is typed by an `AttributeDef` with an effective `range:` (its own or the nearest up its supertype chain), a literal value outside that range is `E935`, naming the machine, the transition or state, the field, the value and the range with the type that declares it.
- In a composite `TestCase` scenario, a `<part> receives <Event> via <port> with <field> = <value>` step gives the same field a value; a literal value outside the range is `E935` too, naming the line of the body.
- A literal is a number with an optional sign and an optional unit (`300`, `-2.5`, `90 m/s`). A value with a unit is converted to the type's `unit:` (or, when the type has none, the field's `unit:`) before it is compared, and the message gives the converted value. A value whose kind or dimension does not fit the field is reported by the existing `E935` check, not by this one.
- A value that is an expression (it names a variable, an event field, or combines numbers with an operator) or a `{{…}}` placeholder is not checked.
- A field typed by an `AttributeDef` with no effective `range:`, a field of an untyped port, and a model that declares no `range:` see no new finding.
