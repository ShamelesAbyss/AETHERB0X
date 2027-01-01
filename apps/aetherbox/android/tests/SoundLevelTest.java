// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.util.ArrayList;
import java.util.List;

/** Host-only test: fake setter verifies the worker cursor, not Android playback. */
public final class SoundLevelTest {
    public static void main(String[] args) {
        List<Float> attempts = new ArrayList<>();
        boolean[] accept = {true};
        SoundLevel.TrackGain gain = new SoundLevel.TrackGain(v -> {
            attempts.add(v);
            return accept[0];
        });
        assert gain.refresh(SoundLevel.FULL);
        assert gain.refresh(SoundLevel.FULL);
        accept[0] = false;
        assert !gain.refresh(SoundLevel.LOW);
        accept[0] = true;
        assert gain.refresh(SoundLevel.LOW);
        assert gain.refresh(SoundLevel.LOW);
        assert gain.refresh(SoundLevel.NORMAL);
        assert gain.refresh(SoundLevel.FULL);
        assert attempts.equals(List.of(1.0f, 0.35f, 0.35f, 0.72f, 1.0f));
        SoundLevel.TrackGain replacement = new SoundLevel.TrackGain(attempts::add);
        assert replacement.refresh(SoundLevel.FULL);
        assert attempts.size() == 6; // every newly created track applies initial gain
        assert SoundLevel.LOW.gain > 0.0f && SoundLevel.NORMAL.gain < SoundLevel.FULL.gain;
        System.out.println("SoundLevelTest PASS");
    }
}
