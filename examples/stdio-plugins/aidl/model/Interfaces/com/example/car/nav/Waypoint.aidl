/*
 * Invented example for the Syscribe AIDL plugin.
 */
package com.example.car.nav;

/** A point on a route, in WGS-84 degrees. */
parcelable Waypoint {
    double latitude;
    double longitude;
    /** Name of the place, when the point came from a search. */
    @nullable String label;
    /** Estimated arrival, seconds since the epoch; 0 when unknown. */
    long etaEpochSeconds;
}
