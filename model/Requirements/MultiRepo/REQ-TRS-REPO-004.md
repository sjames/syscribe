---
id: REQ-TRS-REPO-004
type: Requirement
name: "Read queries shall resolve and show peer elements, labelled with their repo, so they never contradict validate"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-REPO-000]
breakdownAdr: Decisions::ComposedPeerViewADR
tags:
  - multi-repo
---

A reference that `validate` accepts as a cross-repo reference **shall** be accepted by the
read queries too (`REQ-TRS-REPO-001`):

- **`check-ref <ref>`** **shall** report it as resolved, naming the peer element, its type and
  its repo.
- **`show <ref>`** **shall** print the peer element (its fields and body) with its repo and
  peer file, marked read-only.
- **`links <elem>`** **shall** show the type of a peer target instead of `(unresolved)`, tagged
  with its repo.
- **`find <text>`** **shall** include matching peer elements, each tagged with its repo.
  **`list`** stays local unless `--repos` is given, which adds peer elements tagged with their
  repo.
- **`trace <ref>`**, **`who-verifies <ref>`** and **`impact <ref>`** **shall** accept a peer
  element as their root and report the **local** elements that link to it (the test cases that
  verify it, the elements that satisfy, refine, derive from or are typed by it). Links inside
  the peer model are not followed.

A peer element appears under its mount path when it lies under a mount, else under its
peer-native qualified name, and always with `[repo <alias>]` in text or `"repo": "<alias>"` in
JSON.

This requirement does not make a peer requirement count as verified in coverage rules or
reports (`ADR-SYS-REPO-001`, out of scope).

**Acceptance criteria:** with a local `TC-HUB-001` that `verifies: [REQ-SEN-001]` (a peer
requirement) and a local part typed by the mounted `Sensing::SensorUnit`: `check-ref` resolves
both forms, `show` prints both, `links` shows the peer types, `find SensorUnit` lists the peer
element, `who-verifies REQ-SEN-001` lists `TC-HUB-001`, and `trace`/`impact` accept the peer
requirement as root. In a model with no `[repos]` every output is unchanged.
