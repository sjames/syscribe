---
type: InterfaceDef
testExempt: "worked example of the AIDL stub generator; the generated interfaces are tested in the service implementations"
name: IMediaService
features:
  - name: MAX_QUEUE_LENGTH
    typedBy: ScalarValues::Integer
    isConstant: true
    value: 500
    doc: Maximum number of entries a queue may hold.
operations:
  - name: getPlaybackState
    doc: Current transport state.
    parameters: []
    returnType: Interfaces::com::example::car::media::PlaybackState
  - name: getNowPlaying
    doc: The item now playing.
    parameters: []
    returnType: Interfaces::com::example::car::media::MediaItem
  - name: setQueue
    doc: Replace the play queue and start at the given index.
    parameters:
      - {name: items, typedBy: Interfaces::com::example::car::media::MediaItem, direction: in, multiplicity: "0..*"}
      - {name: startIndex, typedBy: ScalarValues::Integer, direction: in}
  - name: readQueuePage
    doc: Copy queue entries into items; returns how many were written.
    parameters:
      - {name: offset, typedBy: ScalarValues::Integer, direction: in}
      - {name: items, typedBy: Interfaces::com::example::car::media::MediaItem, direction: out, multiplicity: "0..*"}
    returnType: ScalarValues::Integer
  - name: play
    parameters: []
  - name: seekTo
    doc: Seek without waiting for the player to confirm.
    isAsync: true
    parameters:
      - {name: positionMs, typedBy: ScalarValues::Integer, direction: in}
  - name: registerCallback
    parameters:
      - {name: callback, typedBy: Interfaces::com::example::car::media::IMediaCallback, direction: in}
---

Media playback service of the head unit, bound by the launcher and the cluster.
