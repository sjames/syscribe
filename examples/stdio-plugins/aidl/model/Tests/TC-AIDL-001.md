---
type: TestCase
id: TC-AIDL-001
name: "Head unit service contracts round-trip through a bound client"
testLevel: L3
status: active
verifiesElement:
  - Interfaces::com::example::car::media::IMediaService
  - Interfaces::com::example::car::media::IMediaCallback
  - Interfaces::com::example::car::nav::INavigationService
---

An ordinary native `TestCase` whose `verifiesElement:` names three
`InterfaceDef`s the AIDL plugin emits: links into the imported subtree resolve
by qualified name exactly as they would to a hand-authored element.

```gherkin
Feature: Head unit service contracts

  Scenario: a client drives playback and receives callbacks
    Given a client bound to IMediaService with a registered IMediaCallback
    When it sets a queue of three items and calls play
    Then onNowPlayingChanged reports the first item
    And onPlaybackStateChanged reports PLAYING

  Scenario: navigation ducks media during a prompt
    Given guidance is running on INavigationService
    When the media service notifies PLAYING through notifyMediaState
    Then the next voice prompt is played with media ducked
```
