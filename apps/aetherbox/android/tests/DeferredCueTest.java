// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** Headless state proof: one deadline per context, no stale queued wake. */
public final class DeferredCueTest {
    public static void main(String[] args) {
        DeferredCue d = new DeferredCue();
        assert d.arm(2, 4, 8, 3, 5);
        assert !d.arm(2, 4, 8, 3, 5);
        assert d.consume(2, 4, 8, 3, 5);
        assert !d.consume(2, 4, 8, 3, 5);
        for (int i = 0; i < 5; i++) {
            assert d.arm(2, 4, 8, 3, 5);
            assert !d.consume(2 + (i == 0 ? 1 : 0), 4 + (i == 1 ? 1 : 0),
                8 + (i == 2 ? 1 : 0), 3 + (i == 3 ? 1 : 0), 5 + (i == 4 ? 1 : 0));
            assert !d.consume(2, 4, 8, 3, 5);
        }
        assert d.arm(2, 4, 8, 3, 5);
        assert d.arm(2, 5, 8, 3, 5);
        assert d.consume(2, 5, 8, 3, 5);
        assert d.arm(2, 4, 8, 3, 5);
        d.clear();
        assert !d.consume(2, 4, 8, 3, 5);
        System.out.println("DeferredCueTest PASS");
    }
}
