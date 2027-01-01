// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.FamilyBook.Person;

/** Six diamonds per length of cloth. All stitches remain inspectable even in
 * long lineages. Every page uses the same small bitmap. */
final class WovenBand {
    static final int WIDTH = 175, HEIGHT = 51;
    static final int SIDE = 27;
    private static final int PAGE = 6;
    private static final int LINEN = 0xffffeac0, GOLD = 0xffefbc67, INK = 0xff141e32;
    private static final int[][] DYES = {
        {0xfff57458, 0xff883947}, {0xff65d6b4, 0xff206262},
        {0xfffaba4f, 0xff935438}, {0xff97bcff, 0xff455b92},
        {0xffed95be, 0xff834872}, {0xffbbdb67, 0xff576c3c}
    };
    // Eleven warp threads, most significant bit at the left.
    private static final String[] NAMES = {
        "Fir", "Dawn", "Swallow", "Boat", "Flame", "Wheat", "Star", "Moon"
    };
    private static final int[][] SIGNS = {
        {0x020,0x070,0x0f8,0x1fc,0x070,0x0f8,0x1fc,0x3fe,0x020,0x020,0x070},
        {0x020,0x222,0x124,0x070,0x0f8,0x6db,0x0f8,0x070,0x124,0x222,0x020},
        {0x400,0x600,0x700,0x781,0x3c3,0x1e7,0x0fe,0x07c,0x038,0x050,0x080},
        {0x020,0x030,0x038,0x07c,0x0fe,0x1ff,0x020,0x7ff,0x3fe,0x1fc,0x000},
        {0x020,0x030,0x038,0x138,0x1bc,0x1fc,0x3fe,0x3de,0x19c,0x088,0x070},
        {0x020,0x070,0x020,0x1ac,0x0f8,0x020,0x1ac,0x0f8,0x020,0x020,0x020},
        {0x020,0x020,0x174,0x0f8,0x1dc,0x7df,0x1dc,0x0f8,0x174,0x020,0x020},
        {0x078,0x0e0,0x1c0,0x380,0x382,0x387,0x382,0x1c0,0x0e6,0x07c,0x000}
    };

    private static int sign(Person p) {
        return (p.id + 3 * p.originId + 5 * p.entered) & 7;
    }

    static String name(Person p) { return NAMES[sign(p)]; }

    private static int[] dye(Person p) {
        return DYES[Math.floorMod(5 * p.id + 7 * p.originId + p.generation, DYES.length)];
    }

    /** The same diamond rides beside the followed resident on the map. */
    static int[] stitch(Person p) {
        int[] pixels = new int[SIDE * SIDE];
        int[] palette = dye(p);
        int[] sign = SIGNS[sign(p)];
        for (int y = -13; y <= 13; y++) {
            for (int x = -13; x <= 13; x++) {
                int d = Math.abs(x) + Math.abs(y);
                if (d > 13) continue;
                int c = d == 13 ? INK : d >= 11 ? palette[0] : d == 10 ? INK : palette[1];
                if (d == 8 && (x == 0 || y == 0)) c = palette[0];
                if (Math.abs(x) <= 5 && Math.abs(y) <= 5 && (sign[y + 5] & (1 << (5 - x))) != 0)
                    c = LINEN;
                pixels[(y + 13) * SIDE + x + 13] = c;
            }
        }
        return pixels;
    }

    static int[] draw(HouseholdCloth cloth, int index) {
        int[] pixels = new int[WIDTH * HEIGHT];
        int first = index / PAGE * PAGE;
        int count = Math.min(PAGE, cloth.stitches.size() - first);
        int[] border = dye(cloth.stitches.get(0));
        int edge = cloth.complete() ? GOLD : border[0];
        int start = (WIDTH - count * 27) / 2;
        for (int y = 0; y < HEIGHT; y++) {
            int h = Math.abs(y - 22);
            for (int x = 0; x < WIDTH; x++) {
                int u = Math.abs(x - 87);
                int k = Math.abs(u % 12 - 6);
                int c = ((x + y) & 1) == 0 ? INK : 0xff192740;
                if (h >= 20) c = cloth.complete() && h == 22 && k % 3 == 0 ? LINEN
                        : h == 21 ? edge : border[1];
                else if (h > 13) {
                    int zigzag = Math.abs(h - 14 - k);
                    if (zigzag <= 1) c = zigzag == 0 ? edge : border[1];
                    if ((h == 15 && k == 6) || (h == 18 && k == 0)) c = LINEN;
                } else if (u > 83) c = u == 85 ? edge : border[1];
                else if (x < start || x >= start + count * 27) {
                    // Repeating small lozenges fill a short first or last page.
                    int d = Math.abs((u - 4) % 14 - 7) + h;
                    if (d == 7 || d == 4 || d < 2)
                        c = d == 7 ? border[1] : d == 4 ? border[0] : GOLD;
                }
                // Short tassels with knotted ends.
                if (y > 44) {
                    if (u > 85 || u % 6 == 3 || y > 48 + u / 6 % 3) c = 0;
                    else c = u % 6 == 0 ? edge : u % 2 == 0 ? border[1] : 0xff233951;
                }
                pixels[y * WIDTH + x] = c;
            }
        }
        for (int i = 0; i < count; i++) {
            Person p = cloth.stitches.get(first + i);
            int center = start + 13 + i * 27;
            int[] tile = cloth.gain(p) == 0 ? stitch(p) : null;
            boolean selected = first + i == index;
            for (int y = -16; y <= 16; y++) {
                for (int x = -13; x <= 13; x++) {
                    int d = Math.abs(x) + Math.abs(y);
                    int offset = (22 + y) * WIDTH + center + x;
                    int c = pixels[offset];
                    if (d <= 13) {
                        if (tile != null) c = tile[(y + 13) * SIDE + x + 13];
                        else if (d == 12 || d == 11 || d == 2) {
                            c = (x & 1) == 0 ? 0xff6b7882 : 0xff39485c;
                        }
                    }
                    if (selected && (d == 13 || Math.abs(y) >= 14 && Math.abs(x) <= Math.abs(y) - 14))
                        c = LINEN;
                    pixels[offset] = c;
                }
            }
        }
        return pixels;
    }
}
