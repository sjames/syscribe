/*
 * Invented example for the Syscribe AIDL plugin.
 */
package com.example.car.media;

import com.example.car.media.MediaItem;
import com.example.car.media.PlaybackState;

/**
 * Listener the media service calls back on. Every method is one-way: the
 * service never blocks on a slow client.
 */
oneway interface IMediaCallback {
    void onPlaybackStateChanged(PlaybackState state, long positionMs);
    void onNowPlayingChanged(in MediaItem item);
    void onQueueChanged(in List<MediaItem> queue);
}
