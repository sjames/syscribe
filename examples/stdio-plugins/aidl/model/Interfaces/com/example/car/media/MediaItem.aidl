/*
 * Invented example for the Syscribe AIDL plugin.
 */
package com.example.car.media;

/** One playable entry: a track, a radio station or a podcast episode. */
@JavaDerive(equals=true, toString=true)
parcelable MediaItem {
    /** Upper bound on the artwork size the head unit decodes, in bytes. */
    const int MAX_ARTWORK_BYTES = 262144;

    /** Stable identifier assigned by the media source. */
    @utf8InCpp String mediaId;
    String title;
    @nullable String artist;
    @nullable String album;
    /** Duration in milliseconds; 0 for a live stream. */
    long durationMs = 0;
    boolean isLiveStream = false;
    /** Free-form genre tags reported by the source. */
    List<String> genres;
    @nullable byte[] artwork;
}
