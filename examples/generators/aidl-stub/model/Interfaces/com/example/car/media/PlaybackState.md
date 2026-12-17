---
type: EnumerationDef
name: PlaybackState
values:
  - {name: STOPPED, value: "0"}
  - {name: PLAYING, value: "1"}
  - {name: PAUSED, value: "2"}
  - {name: ERROR, value: "10", doc: Playback stopped because the source reported an error.}
---

Transport state of the head unit's media player.
