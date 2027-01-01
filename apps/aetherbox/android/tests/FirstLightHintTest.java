// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.WorldActivity.FirstLightHint;

/** Host JVM regression. The nested hint class has no Android or JNI dependencies. */
public final class FirstLightHintTest {
    public static void main(String[] args) {
        for (String text : new String[]{"Rivetkin goblins founded Brasshollow",
                "Rivetkin goblins set out northeast of Sunford", "Recall requested · Len back to Sunford"}) {
            assert FirstLightHint.statusLine("OK: " + text).equals(text);
            assert FirstLightHint.statusLine(text).equals(text);
        }
        for (String original : new String[]{"REJECTED: blocked", "World saved", "A note · OK: unchanged"}) {
            assert FirstLightHint.statusLine(original).equals(original);
        }
        String welcome = FirstLightHint.WELCOME;
        assert welcome.contains("Press Play") && !welcome.contains("First Light");
        assert FirstLightHint.afterPlayback(welcome, false).equals(welcome);
        String started = FirstLightHint.afterPlayback(welcome, true);
        assert started.contains("Find & follow") && !started.contains("Press Play");
        assert FirstLightHint.afterPlayback(started, false).equals(started);
        assert FirstLightHint.afterPlayback(started, true).equals(started);
        for (String message : new String[]{"World saved", "Saved world reopened · checkpoint",
                "Private world reopened · Tick 24", "Back to world"}) {
            String paused = message + " · paused";
            assert FirstLightHint.afterPlayback(paused, false).equals(paused);
            assert FirstLightHint.afterPlayback(paused, true).equals(message);
            assert FirstLightHint.afterPlayback(message, false).equals(message);
        }
        for (String note : new String[]{"Following Brial Briar · drag to release",
                "Saved worlds  ·  World → Load", "Sound muted", "Simulation step refused",
                "First Light  ·  Press Play to wake the valley · custom notice"}) {
            assert FirstLightHint.afterPlayback(note, true).equals(note);
            assert FirstLightHint.afterPlayback(note, false).equals(note);
        }
        System.out.println("Worldforge welcome, Play, Pause, resume and other notices passed.");
    }
}
