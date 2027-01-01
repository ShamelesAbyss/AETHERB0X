// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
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
    // The mire is sparse even on a continental board. Retain just the
    // active positions for markers so panning needs no second grid scan.
    static final Band[] MIRE = {
        new Band("Clear", "No active mire", 0x00000000, 0x00000000),
        new Band("Trace", "Below the threshold for erosion", 0xff95eed5, 0xff8bddff),
        new Band("Seeping", "Can erode dry ground", 0xff8d8afe, 0xff3462cf),
        new Band("Strong", "A fresh spill can flow downhill", 0xffdf54e8, 0xffed8414),
        new Band("Intense", "A full casting or more", 0xffffbe5a, 0xffffec69)
    };
    static final Band[] HABITAT = {
        new Band("Open water", "Water depth of 160 or more", 0xff175985, 0xff1a3f78),
        new Band("Bare", "No vegetation", 0xff935941, 0xffa65022),
        new Band("Sparse", "1–199 vegetation", 0xffdab561, 0xffeace66),
        new Band("Growing", "200–499 vegetation", 0xff3f9e76, 0xff51bada),
        new Band("Dense", "500 or more vegetation", 0xff184936, 0xff00654e)
    };
    // All wildlife counters refer to Bestiary individuals. A previous observation
    // is used only inside one live world, never as authoritative history.
    static final class Wildlife {
        static final String[] NAMES = {"Verdant Stag", "Lantern Mycelith", "Abyss Shoal",
            "Crystal Grazer", "Aether Drift", "Gloom Stalker"};
        final int[] totals = new int[6], low = new int[6];
        final long[] losses = new long[6];
        final long[] ids;
        final int[] at, origin, energy;
        final byte[] species;
        static final int LOW_ENERGY = 200;
        final long elapsed, lost;
        int moved;

        Wildlife(ByteBuffer b, int side, long[] counters, Wildlife older, long ticks) {
            if (b.remaining() % 13 != 0 || b.remaining() / 13 > 4096)
                throw new IllegalArgumentException("Invalid wildlife rows");
            int n = b.remaining() / 13;
            ids = new long[n]; at = new int[n]; origin = new int[n]; energy = new int[n];
            species = new byte[n];
            elapsed = older == null ? 0 : ticks;
            long delta = 0;
            for (int k=0; k<6; k++) {
                losses[k] = counters[k];
                if (older != null) delta += Math.max(0, losses[k] - older.losses[k]);
            }
            lost = delta;
            for (int i=0, j=0; i<n; i++) {
                ids[i] = b.getLong();
                int x = b.get() & 255, y = b.get() & 255, kind = b.get() & 255;
                energy[i] = b.getShort() & 65535;
                if (ids[i] == 0 || (i>0 && Long.compareUnsigned(ids[i-1],ids[i])>=0)
                    || x>=side || y>=side || kind>=6 || energy[i]>1000)
                    throw new IllegalArgumentException("Invalid wildlife observation");
                totals[kind]++;
                species[i] = (byte)kind;
                if (energy[i]<LOW_ENERGY) low[kind]++;
                at[i] = y*side + x;
                origin[i] = at[i];
                if (older == null) continue;
                while (j<older.ids.length && Long.compareUnsigned(older.ids[j],ids[i])<0) j++;
                if (j<older.ids.length && older.ids[j]==ids[i] && older.species[j]==species[i] && older.at[j]!=at[i]) {
                    origin[i] = older.at[j];
                    moved++;
                }
            }
        }
    }
    // Match the current position only. A prior sighting can be on the other
    // bank, and several individuals can share a tile. Never count map pixels.
    boolean visible(int i, int habitat, int kind, boolean lowOnly) {
        return (kind<0 || wildlife.species[i]==kind)
            && (!lowOnly || wildlife.energy[i]<Wildlife.LOW_ENERGY)
            && (habitat<0 || cells[wildlife.at[i]]==habitat);
    }
    int matches(int habitat, int kind, boolean lowOnly) {
        int n=0;
        for (int i=0; i<wildlife.ids.length; i++) if (visible(i,habitat,kind,lowOnly)) n++;
        return n;
    }
    final Wildlife wildlife;
    final int[] active;
    final int side;
    final long tick;
    final byte[] cells;
    final int[] counts;

    SurfaceChart(byte[] packet) { this(packet, false); }

    SurfaceChart(byte[] packet, boolean mire) { this(packet, mire ? 19 : 18, null); }

    SurfaceChart(byte[] packet, int layer, SurfaceChart previous) {
        boolean mire=layer==19, ecology=layer==21;
        if (!mire && !ecology && layer!=18) throw new IllegalArgumentException("Unknown layer");
        if (packet == null || packet.length < 16) throw new IllegalArgumentException("Missing surface");
        ByteBuffer b = ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN);
        int expected = ecology ? 0x314f4345 : mire ? 0x31524f43 : 0x314f4942; // ECO1, COR1, BIO1
        if (b.getInt() != expected) throw new IllegalArgumentException("Wrong surface layer");
        side = b.getInt();
        tick = b.getLong();
        if (side < 1 || side > 256 || (ecology ? b.remaining()<24+side*side : b.remaining()!=side*side))
            throw new IllegalArgumentException("Invalid surface dimensions");
        long[] counters = ecology ? new long[6] : null;
        if (ecology) for (int k=0; k<6; k++) counters[k] = Integer.toUnsignedLong(b.getInt());
        cells = new byte[side*side];
        counts = new int[ecology ? HABITAT.length : mire ? MIRE.length : BIOMES.length];
        b.get(cells);
        boolean compare = ecology && previous!=null && previous.side==side && previous.tick<tick;
        Wildlife current = ecology ? new Wildlife(b, side, counters, compare ? previous.wildlife : null,
            compare ? tick-previous.tick : 0) : null;
        // Contrast, tint and other display settings can request the same
        // paused observation again. Keep its previous movement window only
        // if no same-tick intervention changed the roster or counters.
        Wildlife prior = ecology && previous!=null && previous.side==side && previous.tick==tick
            ? previous.wildlife : null;
        wildlife = prior!=null && Arrays.equals(current.ids,prior.ids)
            && Arrays.equals(current.species,prior.species)
            && Arrays.equals(current.at,prior.at) && Arrays.equals(current.energy,prior.energy)
            && Arrays.equals(current.totals,prior.totals) && Arrays.equals(current.low,prior.low)
            && Arrays.equals(current.losses,prior.losses) ? prior : current;
        for (int i = 0; i < cells.length; i++) {
            int code = cells[i] & 255;
            if (mire) {
                if (code > 96) throw new IllegalArgumentException("Invalid mire charge");
                code = code == 0 ? 0 : code < 12 ? 1 : code < 36 ? 2 : code < 72 ? 3 : 4;
                cells[i] = (byte) code;
            }
            if (code >= counts.length) throw new IllegalArgumentException("Unknown terrain band");
            counts[code]++;
        }
        int n = mire ? cells.length - counts[0] : 0;
        if (n > 96) throw new IllegalArgumentException("Too many mire deposits");
        active = new int[n];
        if (n > 0) {
            int out = 0;
            for (int i = 0; i < cells.length; i++) if (cells[i] != 0) active[out++] = i;
        }
    }

    String share(int code) {
        double percent = counts[code] * 100.0 / cells.length;
        if (percent == 0) return "0%";
        if (percent < .1) return "<0.1%";
        return String.format(Locale.ROOT, "%.1f%%", percent);
    }
}
