// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.WorldActivity.FirstLightHint;
import com.shamelessabyss.aetherbox.WorldActivity.PlayerControls;

/** Host JVM regression. The nested hint class has no Android or JNI dependencies. */
public final class FirstLightHintTest {
    public static void main(String[] args) {
        String slow = PlayerControls.speedNote("World ready", "0.5×", false);
        assert slow.equals("Simulation speed · 0.5×");
        assert PlayerControls.speedNote(slow, "1×", true).equals("Simulation speed · 1×");
        assert PlayerControls.speedNote(slow, "20×", true).equals("Simulation speed · 20×");
        for (String note : new String[]{"Following Brial", "World save failed", "World saved · paused"}) {
            assert PlayerControls.speedNote(note, "2×", true).equals(note);
        }
        // API 35 wide guest reports a 76 px taskbar, with touch targets
        // reaching 38 px above that boundary. Preserve other safe areas.
        PlayerControls rail = new PlayerControls();
        assert rail.bottomInset(96, 96, 96, 432) == 96;
        assert rail.bottomInset(32, 32, 0, 740) == 32;
        assert rail.bottomInset(0, 0, 76, 740) == 0;
        assert rail.bottomInset(96, 96, 96, 432) == 96;
        assert rail.bottomInset(76, 76, 76, 740) == 114;
        assert rail.bottomInset(77, 77, 77, 600) == 116;
        assert rail.bottomInset(125, 76, 76, 740) == 125;
        assert rail.bottomInset(16, 0, 76, 740) == 16;
        assert rail.bottomInset(96, 96, 96, 432) == 192;
        assert rail.bottomInset(560, 96, 96, 432) == 560;
        assert rail.bottomInset(32, 32, 0, 432) == 32;
        assert rail.bottomInset(0, 0, 96, 432) == 0;
        assert rail.bottomInset(76, 76, 76, 740) == 114;
        assert new PlayerControls().bottomInset(96, 96, 96, 432) == 96;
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
