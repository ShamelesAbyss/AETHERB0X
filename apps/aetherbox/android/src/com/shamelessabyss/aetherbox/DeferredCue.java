// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** Coalesces one deferred gameplay cue on the world worker. No polling. */
final class DeferredCue {
    private boolean pending;
    private int surface, audioRequest;
    private long world, storage, sinkEpoch;

    boolean arm(int surface, long world, long storage, int audioRequest, long sinkEpoch) {
        if (matches(surface, world, storage, audioRequest, sinkEpoch)) return false;
        this.surface = surface;
        this.world = world;
        this.storage = storage;
        this.audioRequest = audioRequest;
        this.sinkEpoch = sinkEpoch;
        pending = true;
        return true;
    }

    boolean consume(int surface, long world, long storage, int audioRequest, long sinkEpoch) {
        final boolean accepted = matches(surface, world, storage, audioRequest, sinkEpoch);
        pending = false;
        return accepted;
    }

    void clear() { pending = false; }

    private boolean matches(int surface, long world, long storage, int audioRequest, long sinkEpoch) {
        return pending && this.surface == surface && this.world == world
            && this.storage == storage && this.audioRequest == audioRequest
            && this.sinkEpoch == sinkEpoch;
    }
}
