---
type: ItemDef
name: Waypoint
features:
  - {name: latitude, typedBy: ScalarValues::Real}
  - {name: longitude, typedBy: ScalarValues::Real}
  - {name: label, typedBy: ScalarValues::String, multiplicity: "0..1", doc: "Name of the place, when the point came from a search."}
---

A point on a route, in WGS-84 degrees.
