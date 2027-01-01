// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Locale;

/** One observation of the whole board, including tiles outside every realm. */
final class SurfaceChart {
    static final class Band {
        final String name, hint;
        final int color, accessible;

        Band(String name, String hint, int color, int accessible) {
            this.name = name;
            this.hint = hint;
            this.color = color;
            this.accessible = accessible;
        }
        int ink(boolean safe) { return safe ? accessible : color; }
    }

    // Wire order follows chart::biomes, independent of the sprite atlas.
    static final Band[] BIOMES = {
        new Band("Deep water", "Lakes and open seas",           0xff2257b4, 0xff254b91),
        new Band("Shallows",   "Thin layers of water",         0xff36d5d5, 0xff56b4e9),
        new Band("Sand",       "Bare dunes and beaches",       0xfff6c263, 0xfff0df46),
        new Band("Meadow",     "Open ground and low growth",   0xffa2da67, 0xffa4e1ba),
        new Band("Woodland",   "Timber or dense vegetation",   0xff147447, 0xff007558),
        new Band("Stone",      "Rock and stone firebreaks",    0xff9b8db4, 0xffac75bf),
        new Band("Snow & ice", "Ice and frozen uplands",       0xffeffbff, 0xfffcfcfc),
        new Band("Ash",        "Rubble and burning ground",    0xff613849, 0xff3a3130),
        new Band("Lava",       "Molten rock",                  0xffff4c23, 0xffe56b00)
    };
    final int side;
    final long tick;
    final byte[] cells;
    final int[] counts;

    SurfaceChart(byte[] packet) {
        if (packet == null || packet.length < 16) throw new IllegalArgumentException("Missing surface");
        ByteBuffer b = ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN);
        if (b.getInt() != 0x314f4942) throw new IllegalArgumentException("Expected BIO1");
        side = b.getInt();
        tick = b.getLong();
        if (side < 1 || side > 256 || b.remaining() != side * side)
            throw new IllegalArgumentException("Invalid surface dimensions");
        cells = new byte[b.remaining()];
        counts = new int[BIOMES.length];
        b.get(cells);
        for (int code : cells) {
            if (code < 0 || code >= counts.length) throw new IllegalArgumentException("Unknown biome");
            counts[code]++;
        }
    }

    String share(int code) {
        double percent = counts[code] * 100.0 / cells.length;
        if (percent == 0) return "0%";
        if (percent < .1) return "<0.1%";
        return String.format(Locale.ROOT, "%.1f%%", percent);
    }
}
