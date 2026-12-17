/*
 * Invented example for the Syscribe AIDL plugin.
 */
package com.example.car.media;

import com.example.car.media.IMediaCallback;
import com.example.car.media.MediaItem;
import com.example.car.media.PlaybackState;

/** Media playback service of the head unit, bound by the launcher and the cluster. */
interface IMediaService {
    /** Maximum number of entries a queue may hold. */
    const int MAX_QUEUE_LENGTH = 500;
    const String DEFAULT_SOURCE = "usb";

    /** Current transport state. */
    PlaybackState getPlaybackState();

    /** The item now playing, or null when nothing is loaded. */
    @nullable MediaItem getNowPlaying();

    /** Replace the play queue and start at the given index. */
    void setQueue(in List<MediaItem> items, int startIndex);

    /** The current queue. */
    List<MediaItem> getQueue();

    /** Copy up to items.length queue entries into items; returns how many were written. */
    int readQueuePage(int offset, out MediaItem[] items);

    /** Adjust the volume; on return, level holds the value actually applied. */
    boolean setVolume(inout int[] level);

    void play();
    void pause();

    /** Seek without waiting for the player to confirm. */
    oneway void seekTo(long positionMs);

    void registerCallback(IMediaCallback callback);
    void unregisterCallback(IMediaCallback callback);
}
