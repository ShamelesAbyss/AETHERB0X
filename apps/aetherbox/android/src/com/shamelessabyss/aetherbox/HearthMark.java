// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** A procedurally drawn enamel pin. Each household has its own sky and
 * mountain, each resident a constellation and pennant. */
final class HearthMark {
    static final int SIDE = 32;
    private static final int[] ENAMEL = {0xff55d9bc,0xffff8475,0xfffab646,
            0xffb4a5ff,0xff8dd4ff,0xffffabc6,0xffb8db63};
    private static final int[][] PALETTES = {
        {0xff27304f,0xffb84c58,0xffff9a57,0xffffdd8c,0xff702b43},
        {0xff172854,0xff277aa1,0xff5ee3ce,0xfffff0a2,0xff255161},
        {0xff342254,0xff874d99,0xffea8bb3,0xffffcf93,0xff502e60},
        {0xff1e3953,0xff367764,0xffadcf6d,0xffffe6a3,0xff175256}
    };

    private static int mix(int x) {
        x ^= x >>> 16;
        x *= 0x7feb352d;
        x ^= x >>> 15;
        return x;
    }

    static int[] draw(int root, int resident, boolean leader) {
        int family = mix(root);
        int individual = mix(resident + 41);
        int[] p = PALETTES[family & 3];
        int[] pixels = new int[SIDE * SIDE];
        int peak = 10 + ((family >>> 6) & 7);
        int sun = peak > 13 ? 9 : 22;
        int glaze=ENAMEL[Math.floorMod(resident,ENAMEL.length)];
        int motif=(resident/2)%4;
        for (int y = 0; y < SIDE; ++y) {
            for (int x = 0; x < SIDE; ++x) {
                int d = (2*x-31)*(2*x-31) + (2*y-31)*(2*y-31);
                if (d > 960) continue;
                int color = y < 9 ? p[0] : y < 14 ? p[1] : p[2];
                if (y <= 10 && (mix(individual ^ (x + 32*y)) & 31) == 0) color = p[3];
                if ((sun-x)*(sun-x)+(11-y)*(11-y) <= 12) color = p[3];
                int ridge = 10 + Math.abs(x-peak)*3/4;
                if (y >= ridge) color = x < peak ? p[4] : p[0];
                if (y >= ridge && y <= 13 && y-ridge < 2) color = 0xfff4e4b3;
                if (y >= 20) color = y == 20 || (y % 3 == 2 && Math.abs(x-sun)<4) ? p[2] : p[4];
                int u = Math.abs(x-16);
                if (y > 26-u/3) color = 0xff0b1a28;
                if (u<=5 && y>=19 && y<=25) color = 0xff0b1a28;
                if (u<=6 && y>=14+u && y<=20) color = y==14+u ? p[3] : glaze;
                if (y>=22 && y<=24 && u<=1) color = p[3];
                if (y==22 && u==3 && ((individual>>>5)&1)==1) color = p[2];
                if (y<16 && y>=8 && x==16) color = p[3];
                int length=3+((individual>>>12)&3);
                if (y>=8 && y<13 && x>16 && x<=17+length-(y==10?2:0))
                    color = leader ? 0xffffd36d : glaze;
                // Repeated silhouettes stand out even without color vision.
                int v=Math.abs(27-y);
                if (v<=2 && u<=4) {
                    boolean cut=motif==0 ? u+v<=2 : motif==1 ? u==v+1 || (v==0&&u<=2)
                            : motif==2 ? u==0 || v==0 && u<=3 : u+v==2;
                    color=cut?glaze:0xff0b1a28;
                }
                if (d>811) color = d>920 ? p[4] : leader ? 0xffffcb68 : p[2];
                pixels[y*SIDE+x] = color;
            }
        }
        return pixels;
    }
}
