// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** Game-only output attenuation, separate from Android's media volume. */
enum SoundLevel {
    LOW("Low", 0.35f),
    NORMAL("Normal", 0.72f),
    FULL("Full", 1.0f);

    final String label;
    final float gain;

    SoundLevel(String label, float gain) {
        this.label = label;
        this.gain = gain;
    }

    /** One gain cursor per playback track. Call only on its worker. */
    static final class TrackGain {
        interface Setter { boolean apply(float gain); }

        private final Setter setter;
        private SoundLevel applied;

        TrackGain(Setter setter) { this.setter = setter; }

        boolean refresh(SoundLevel requested) {
            if (applied == requested) return true;
            if (!setter.apply(requested.gain)) return false;
            applied = requested;
            return true;
        }
    }
}
