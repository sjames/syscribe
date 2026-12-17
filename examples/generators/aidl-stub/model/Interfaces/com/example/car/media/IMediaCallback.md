---
type: InterfaceDef
testExempt: "worked example of the AIDL stub generator; the generated interfaces are tested in the service implementations"
name: IMediaCallback
operations:
  - name: onPlaybackStateChanged
    isAsync: true
    parameters:
      - {name: state, typedBy: Interfaces::com::example::car::media::PlaybackState, direction: in}
      - {name: positionMs, typedBy: ScalarValues::Integer, direction: in}
  - name: onNowPlayingChanged
    isAsync: true
    parameters:
      - {name: item, typedBy: Interfaces::com::example::car::media::MediaItem, direction: in}
---

Listener the media service calls back on. Every operation is one-way: the
service never blocks on a slow client.
