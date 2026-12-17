/*
 * Invented example for the Syscribe AIDL plugin. Not taken from any real
 * Android source.
 */
package com.example.car.media;

/** Transport state of the head unit's media player. */
@Backing(type="byte")
enum PlaybackState {
    STOPPED = 0,
    BUFFERING,
    PLAYING,
    PAUSED,
    /** Playback stopped because the source reported an error. */
    ERROR = 10,
}
