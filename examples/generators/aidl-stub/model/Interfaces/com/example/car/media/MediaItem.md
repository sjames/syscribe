---
type: ItemDef
name: MediaItem
features:
  - {name: mediaId, typedBy: ScalarValues::String, doc: Stable identifier assigned by the media source.}
  - {name: title, typedBy: ScalarValues::String}
  - {name: artist, typedBy: ScalarValues::String, multiplicity: "0..1"}
  - {name: durationMs, typedBy: ScalarValues::Integer, default: 0}
  - {name: genres, typedBy: ScalarValues::String, multiplicity: "0..*"}
---

One playable entry: a track, a radio station or a podcast episode.
