---
type: Package
name: ClusterDemo
---

Standalone example of imported read-only requirements with local overlays
(`ADR-SYS-OVERLAY-001`, spec §8.24): an OEM instrument-cluster specification is
imported from ReqIF into `Imported/`, and everything this model adds to those
requirements lives in `Overlays/`. See `../README.md`.
