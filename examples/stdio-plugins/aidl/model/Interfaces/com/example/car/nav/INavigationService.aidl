/*
 * Invented example for the Syscribe AIDL plugin.
 */
package com.example.car.nav;

import com.example.car.nav.Waypoint;
import com.example.car.media.PlaybackState;

/** Turn-by-turn navigation service of the head unit. */
interface INavigationService {
    /** Start guidance to dest; returns false when no route was found. */
    boolean startGuidance(in Waypoint dest, in List<Waypoint> via);

    void stopGuidance();

    /** Whether guidance is running. */
    boolean isGuiding();

    /** The remaining route; fills remainingMeters with the distance left. */
    Waypoint[] getRemainingRoute(out long[] remainingMeters);

    /**
     * Tell navigation what the media player is doing, so voice prompts can
     * duck or pause it.
     */
    oneway void notifyMediaState(PlaybackState state);

    /** Spoken prompt volume, 0 to 10. */
    float getPromptVolume();
}
