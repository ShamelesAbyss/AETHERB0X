// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Cross-check the Android decoder against real dominion_picker Rust exports. */
public final class DominionChartTest {
    public static void main(String[] args) throws Exception {
        for(String flags : new String[]{"2709","6709","2f09","6f09","3d09"}) {
            byte[] packet=Files.readAllBytes(Paths.get(args[0],"map-"+flags+".bin"));
            DominionChart map=new DominionChart(packet);
            assert map.side==64 && map.tick==0 && map.courts.size()==4;
            Set<Integer> colors=new HashSet<>();
            Set<String> people=new HashSet<>();
            int area=0;
            for(DominionChart.Town t:map.courts.values()){
                assert t.court() && t.subjects==5 && t.towns==1;
                assert map.owner(map.tiles[t.y*map.side+t.x])==t;
                colors.add(t.color);
                people.add(t.species());
                assert t.area>0;
                area+=t.area;
            }
            assert colors.size()==4 && people.size()==4 && area<map.tiles.length;
            for(int n:new int[]{0,24,packet.length-1,packet.length+1}){
                try{
                    new DominionChart(Arrays.copyOf(packet,n));
                    throw new AssertionError("Malformed map accepted");
                }catch(java.nio.BufferUnderflowException|IllegalArgumentException expected){}
            }
            System.out.println("PASS "+flags+" "+people+" · "+area+" land tiles governed out of "+map.tiles.length+" total tiles");
        }
    }
}
