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

    // Two creatures on the same water tile, one just below the threshold,
    // plus a third on dense vegetation. Sampling cannot change the roster.
    private static void filters(){
        java.nio.ByteBuffer b=java.nio.ByteBuffer.allocate(40+4+3*13).order(java.nio.ByteOrder.LITTLE_ENDIAN);
        b.putInt(0x314f4345).putInt(2).putLong(4).position(40);
        b.put(new byte[]{0,1,2,4});
        b.putLong(1).put(new byte[]{0,0,2}).putShort((short)199);
        b.putLong(2).put(new byte[]{0,0,2}).putShort((short)200);
        b.putLong(3).put(new byte[]{1,1,0}).putShort((short)80);
        SurfaceChart s=new SurfaceChart(b.array(),21,null);
        assert s.matches(-1,-1,false)==3 && s.matches(-1,-1,true)==2;
        assert s.matches(0,2,false)==2 && s.matches(0,2,true)==1;
        assert s.matches(4,0,true)==1 && s.matches(0,0,false)==0;
        assert s.matches(-1,5,false)==0 && s.matches(4,2,false)==0;
        assert s.visible(0,0,2,true) && !s.visible(1,0,2,true);
        // Swapping the two low-energy species leaves totals and energy equal.
        // Never reuse stale identities merely because the counts match.
        b.put(54,(byte)0).put(80,(byte)2);
        SurfaceChart swapped=new SurfaceChart(b.array(),21,s);
        assert swapped.wildlife!=s.wildlife && swapped.matches(4,2,true)==1;
        b.putLong(8,5L).put(52,(byte)1).put(53,(byte)1);
        SurfaceChart moved=new SurfaceChart(b.array(),21,swapped);
        assert moved.wildlife.origin[0]==0 && moved.wildlife.at[0]==3;
        assert moved.matches(0,0,true)==0 && moved.matches(4,0,true)==1;
    }

    public static void main(String[] args) throws Exception {
        filters();
        for(int side : new int[]{64,256}){
            byte[] initial=Files.readAllBytes(Paths.get(args[0],"eco-"+side+"-0.bin"));
            byte[] later=Files.readAllBytes(Paths.get(args[0],"eco-"+side+"-8.bin"));
            SurfaceChart start=new SurfaceChart(initial,21,null);
            SurfaceChart end=new SurfaceChart(later,21,start);
            SurfaceChart.Wildlife w=end.wildlife;
            assert end.side==side && end.tick==8 && w.elapsed==8;
            assert Arrays.stream(end.counts).sum()==side*side;
            assert Arrays.stream(w.totals).sum()==w.ids.length && w.ids.length>0;
            for(int k=0;k<w.totals.length;k++){
                assert end.matches(-1,k,false)==w.totals[k];
                assert end.matches(-1,k,true)==w.low[k];
                int total=0;
                for(int h=0;h<SurfaceChart.HABITAT.length;h++)total+=end.matches(h,k,false);
                assert total==w.totals[k];
            }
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
