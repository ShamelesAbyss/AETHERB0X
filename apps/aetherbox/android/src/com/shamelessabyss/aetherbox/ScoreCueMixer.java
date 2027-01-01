// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** A single already-produced 48kHz stereo event on the existing score track. */
final class ScoreCueMixer {
    private static final int MAX_CUE_SAMPLES = 34_560; // Native 360 ms packet.
    private float[] cue;
    private int cursor;

    // Caller serializes access across the world owner and audio worker.
    boolean offer(float[] pcm) {
        if (cue != null || pcm == null || pcm.length == 0 || (pcm.length & 1) != 0
                || pcm.length > MAX_CUE_SAMPLES) return false;
        for (float s : pcm) if (!Float.isFinite(s) || Math.abs(s) > 1f) return false;
        cue = pcm.clone();
        return true;
    }

    // Score is the worker's already-validated, reusable native block.
    void mix(float[] score) {
        if (cue == null) return;
        int n = Math.min(score.length, cue.length - cursor);
        for (int i = 0; i < n; ++i) {
            final float s = score[i];
            final float event = cue[cursor + i];
            if (event != 0f) {
                // Reserve headroom continuously, with no score gain jump when
                // the authored SFX envelope starts or returns to zero.
                score[i] = Math.max(-1f, Math.min(1f, s + 0.68f * event * (1f - Math.abs(s))));
            }
        }
        cursor += n;
        if (cursor == cue.length) clear();
    }

    void clear() {
        cue = null;
        cursor = 0;
    }
}
