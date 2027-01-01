// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;

/** Rust host fixtures from chart::dominion_ecology_observes_exact_residents_and_replays. */
public final class EcologyTest {
    private static void reject(byte[] bytes) {
        try {
            new SurfaceChart(bytes,21,null);
            throw new AssertionError("Accepted malformed ECO1");
        } catch (IllegalArgumentException expected) {}
    }

    public static void main(String[] args) throws Exception {
        for(int side : new int[]{64,256}){
            byte[] initial=Files.readAllBytes(Paths.get(args[0],"eco-"+side+"-0.bin"));
            byte[] later=Files.readAllBytes(Paths.get(args[0],"eco-"+side+"-8.bin"));
            SurfaceChart start=new SurfaceChart(initial,21,null);
            SurfaceChart end=new SurfaceChart(later,21,start);
            SurfaceChart.Wildlife w=end.wildlife;
            assert end.side==side && end.tick==8 && w.elapsed==8;
            assert Arrays.stream(end.counts).sum()==side*side;
            assert Arrays.stream(w.totals).sum()==w.ids.length && w.ids.length>0;
            int moved=0;
            for(int i=0;i<w.ids.length;i++){
                int j=Arrays.binarySearch(start.wildlife.ids,w.ids[i]);
                assert w.origin[i]==(j>=0?start.wildlife.at[j]:w.at[i]);
                if(w.at[i]!=w.origin[i])moved++;
            }
            assert moved==w.moved && moved>0;
            assert new SurfaceChart(later,21,end).wildlife==w;
            byte[] changed=later.clone();
            changed[16]++;
            assert new SurfaceChart(changed,21,end).wildlife.elapsed==0;
            assert new SurfaceChart(initial,21,end).wildlife.moved==0;
            int base=40+side*side;
            for(int n:new int[]{0,15,39,base-1,initial.length-1,initial.length+1})
                reject(Arrays.copyOf(initial,n));
            assert new SurfaceChart(Arrays.copyOf(initial,base),21,null).wildlife.ids.length==0;
            for(int i:new int[]{0,5,40,base+10,base+12}){
                byte[] bad=initial.clone();
                bad[i]=(byte)255;
                reject(bad);
            }
            byte[] same=initial.clone();
            System.arraycopy(same,base,same,base+13,8);
            reject(same);
            byte[] losses=later.clone();
            losses[16]=3;
            assert new SurfaceChart(losses,21,start).wildlife.lost==3;
            System.out.println("PASS ECO1 "+side+" · "+w.ids.length+" animals · "+moved+" moved");
        }
    }
}
