---
type: FeatureDef
id: FEAT-VEHICLE-TOWING
name: Towing
groupKind: optional
requires: [FEAT-PACK-ACTIVE-COOLING]   # a FeatureDef of the consolidated battery-pack tier
---

Trailer towing. Towing draws sustained high current, so a towing vehicle needs a pack with active
cooling. `requires:` names the battery-pack tier's `ActiveCooling` directly — a cross-tier
constraint (`ADR-SYS-HPLE-002`, `REQ-TRS-HPLE-006`): it is judged against what the consolidated
`CONF-PACK-STD-001` selected, so a Configuration that selects `Towing` and consolidates a pack
without active cooling is `E219`. The battery-pack tier is unchanged by it and exports
`ActiveCooling` (its `_index.md`), so the reference is allowed.
