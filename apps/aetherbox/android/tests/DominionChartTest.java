// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Cross-check the Android decoder against real dominion_picker Rust exports. */
public final class DominionChartTest {
    private static DominionChart shifted(byte[] src,long tick,int cell,int value){
        byte[] copy=src.clone();
        java.nio.ByteBuffer b=java.nio.ByteBuffer.wrap(copy).order(java.nio.ByteOrder.LITTLE_ENDIAN);
        b.putLong(16,tick);
        b.putInt(24+4*cell,value);
        return new DominionChart(copy);
    }
    private static void checkReach(byte[] src){
        DominionChart first=new DominionChart(src);
        int id=first.courts.values().iterator().next().id;
        int cell=0;
        while(first.tiles[cell]!=0)cell++;
        int area=first.courts.get(id).land;
        DominionChart sea=shifted(src,1,cell,id|DominionChart.MARITIME);
        sea.compareBorders(first);
        assert sea.courts.get(id).land==area;
        assert sea.courts.get(id).frontier().isEmpty();
        DominionChart next=shifted(src,2,cell,id|DominionChart.DISPUTED);
        next.compareBorders(sea);
        DominionChart.Town ruler=next.courts.get(id);
        assert ruler.land==area+1&&ruler.challenged==first.courts.get(id).challenged+1;
        assert ruler.frontier().equals(" ↑")&&ruler.recent().equals("Last change · gained 1 tile");
        DominionChart paused=shifted(src,2,cell,id);
        paused.compareBorders(next);
        assert paused.courts.get(id).frontier().equals(" ↑");
        DominionChart later=shifted(src,26,cell,id);
        later.compareBorders(paused);
        assert later.courts.get(id).frontier().equals(" ↑");
        DominionChart faded=shifted(src,27,cell,id);
        faded.compareBorders(later);
        assert faded.courts.get(id).frontier().isEmpty();
        DominionChart lost=shifted(src,28,cell,0);
        lost.compareBorders(faded);
        assert lost.courts.get(id).frontier().equals(" ↓");
        DominionChart reset=shifted(src,0,cell,id);
        reset.compareBorders(lost);
        assert reset.courts.get(id).frontier().isEmpty();
    }
    public static void main(String[] args) throws Exception {
        checkReach(Files.readAllBytes(Paths.get(args[0],"map-2709.bin")));
        System.out.println("PASS kingdom land, maritime exclusion, recent claims, loss and rewind");
        byte[] prayers=Files.readAllBytes(Paths.get(args[0],"circles.bin"));
        DominionChart shrines=new DominionChart(prayers,true);
        assert shrines.listening==2&&!shrines.gatherings.isEmpty();
        for(DominionChart.Town t:shrines.gatherings){
            assert t.circle.followers>0&&t.circle.followers<t.people;
            assert !t.circle.deity.isEmpty()&&!t.circle.sign.isEmpty();
            assert shrines.cities.get(t.id)==t;
        }
        try{new DominionChart(prayers);throw new AssertionError("Stale chart accepted");}
        catch(IllegalArgumentException expected){}
        DominionChart quiet=new DominionChart(Files.readAllBytes(Paths.get(args[0],"quiet.bin")),true);
        assert quiet.listening==1&&quiet.gatherings.isEmpty();
        System.out.println("PASS live speakers, quiet world and mismatched map rejection");
        DominionChart orders=new DominionChart(Files.readAllBytes(Paths.get(args[0],"campaign.bin")));
        DominionChart.Column first=orders.troops.get(0);
        String observed=first.origin+" "+first.target+" "+first.count+" "+first.goalX+" "+first.goalY
            +" "+first.food+" "+first.cause;
        assert observed.equals(Files.readAllLines(Paths.get(args[0],"campaign.txt")).get(0));
        assert !first.contact && !first.returning();
        for(int id:new int[]{first.origin,first.target})assert orders.cities.get(id).species().equals("Human");
        System.out.println("PASS human rivals, actual strength, destination, cause and provisions");
        byte[] charter=Files.readAllBytes(Paths.get(args[0],"goblin.bin"));
        DominionChart fifth=new DominionChart(charter);
        assert fifth.courts.size()==5;
        DominionChart.Town goblin=fifth.owner(fifth.tiles[33*fifth.side+31]);
        assert goblin!=null && goblin.court() && goblin.species().equals("Goblin");
        assert goblin.census[5]==5 && goblin.subjects==5;
        charter[0]=0x31;
        try{
            new DominionChart(charter);
            throw new AssertionError("Accepted obsolete census width");
        }catch(IllegalArgumentException expected){}
        System.out.println("PASS Goblin court, census and old packet rejection");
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
