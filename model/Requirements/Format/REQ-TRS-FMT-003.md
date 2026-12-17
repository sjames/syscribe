---
type: Requirement
id: REQ-TRS-FMT-003
name: "E127 says where an endpoint was looked up and how to fix it"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - connections
---

When a `connections:` endpoint's first segment is not a member of the element it is looked up
in (`E127`), the message shall:

1. name the element the segment was looked up in and list that element's members (up to a
   bounded number), so a wrong guess can be corrected;
2. when the endpoint is on a `Connection` element whose owner is a package, say that its
   endpoints resolve against the package and suggest putting the connection in the owning
   part's `connections:`.

## Rationale

`ADR-SYS-FMT-001` point 5 (GH #563). In the authoring benchmark a small model wrote
package-level `Connection` files whose endpoints (`controller::rangeIn`, `user.onOffCmdPort`)
were looked up in the connection itself, and hit `E127` 27 times across three tasks with a
message that did not say where it looked or how to fix it. (`::` and `.` are already equivalent
in an endpoint chain.)
