// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashSet;

/** Decode the same BIO1 packets produced by dominion_biomes in the Rust host. */
public final class SurfaceChartTest {
    private static void reject(byte[] bytes) {
        try {
            new SurfaceChart(bytes);
            throw new AssertionError("Malformed biome chart accepted");
        } catch (IllegalArgumentException expected) {}
    }
    public static void main(String[] args) throws Exception {
        for (boolean safe : new boolean[]{false, true}) {
            HashSet<Integer> colors = new HashSet<>();
            for (SurfaceChart.Band band : SurfaceChart.BIOMES) {
                assert !band.name.isEmpty() && !band.hint.isEmpty();
                assert colors.add(band.ink(safe));
            }
            assert colors.size() == 9;
        }
        for (int side : new int[]{64, 256}) {
            byte[] bytes = Files.readAllBytes(Paths.get(args[0], "biomes-" + side + ".bin"));
            SurfaceChart chart = new SurfaceChart(bytes);
            assert chart.side == side && chart.tick == 0;
            assert Arrays.stream(chart.counts).sum() == side * side;
            assert chart.cells[17 * side + 3] == 8 && chart.counts[8] == 1;
            assert chart.share(8).equals("<0.1%");
            assert SurfaceChart.BIOMES[8].name.equals("Lava");
            for (int n : new int[]{0, 15, bytes.length - 1, bytes.length + 1})
                reject(Arrays.copyOf(bytes, n));
            for (int index : new int[]{0, 5, 16, bytes.length - 1}) {
                byte[] bad = bytes.clone();
                bad[index] = (byte)0xff;
                reject(bad);
            }
            reject(Files.readAllBytes(Paths.get(args[0], "map-2709.bin")));
            System.out.println("PASS live biomes, legend, strict decoder and paused lava at " + side);
        }
    }
}
