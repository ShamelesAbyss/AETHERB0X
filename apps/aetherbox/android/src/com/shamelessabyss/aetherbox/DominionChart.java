// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** A map observation. It is never written to a world or used to advance it. */
final class DominionChart {
    static final int DISPUTED=1<<24, OCCUPIED=1<<25, MARITIME=1<<26, ID=0xffffff;
    static final String[] KIN={"Human","Elf","Dwarf","Orc","Lantern Kin","Goblin"};
    static final String[] TIES={"Unknown","Allied","At war","Trading","Neutral","Truce","Protectorate","Home"};
    final int side, seat;
    final long tick;
    final int[] tiles;
    final Map<Integer,Town> cities=new LinkedHashMap<>(), courts=new LinkedHashMap<>();
    final List<Column> troops=new ArrayList<>();
    final List<Route> routes=new ArrayList<>();

    final int listening;
    final List<Town> gatherings=new ArrayList<>();
    static final class Circle {
        final int followers;
        final String deity,speaker,domain,sign;
        Circle(ByteBuffer b,Town town){
            followers=b.getInt();
            require(followers>0&&followers<town.people);
            deity=string(b);speaker=string(b);domain=string(b);sign=string(b);
            require(!deity.isEmpty()&&!speaker.isEmpty()&&!sign.isEmpty());
            require(domain.equals("Harvest")||domain.equals("Embers")
                ||domain.equals("Tides")||domain.equals("Silence"));
        }
        String size(){return followers+(followers==1?" follower":" followers");}
    }
    static final class Town {
        Circle circle;
        int id,capital,x,y,people,homes,food,hungry,color,accent,emblem,pattern,tie,culture;
        int area,subjects,towns,forces,disputed,occupied;
        int land,challenged,held,landChange,townChange;
        long changedAt;

        String frontier(){
            if(landChange==0&&townChange==0)return "";
            int direction=landChange!=0?landChange:townChange;
            return direction>0?" ↑":" ↓";
        }
        String recent(){
            if(landChange==0&&townChange==0)return "";
            StringBuilder text=new StringBuilder("Last change");
            if(landChange!=0)text.append(landChange>0?" · gained ":" · lost ")
                .append(Math.abs(landChange)).append(Math.abs(landChange)==1?" tile":" tiles");
            if(townChange!=0)text.append(townChange>0?" · gained ":" · lost ")
                .append(Math.abs(townChange)).append(Math.abs(townChange)==1?" town":" towns");
            return text.toString();
        }
        final int[] census=new int[KIN.length];
        String name,tradition,ruler;
        boolean court(){return id==capital;}
        String species(){
            int known=0;
            String name="Unrecorded";
            for(int i=0;i<census.length;i++)if(census[i]>0){name=KIN[i];known++;}
            return known>1?"Mixed":name;
        }
        Town(ByteBuffer b,int side){
            id=b.getInt();capital=b.getInt();x=b.getInt();y=b.getInt();
            people=b.getInt();homes=b.getInt();food=b.getInt();hungry=b.getInt();
            color=0xff000000|b.getInt();accent=0xff000000|b.getInt();
            emblem=b.getInt();pattern=b.getInt();tie=b.getInt();culture=b.getInt();
            require(id>0&&capital>0&&people>0&&inside(x,y,side)&&tie>=0&&tie<TIES.length);
            for(int i=0;i<census.length;i++)census[i]=b.getInt();
            name=string(b);tradition=string(b);ruler=string(b);
        }
    }
    static final class Column {
        static final String[] STAGE={"Mustering","Marching","Holding ground","Returning home"};
        static final String[] CAUSE={"","Supply shortage","Contested border","Retaliation for a raid"};
        int origin,target,x,y,count,phase,goalX,goalY,food,cause;
        boolean contact;
        boolean returning(){return phase==3;}
        String state(){return contact?"Fighting":STAGE[phase];}
        Column(ByteBuffer b,int side){
            origin=b.getInt();target=b.getInt();x=b.getInt();y=b.getInt();
            count=b.getInt();int strike=b.getInt();
            phase=b.getInt();goalX=b.getInt();goalY=b.getInt();food=b.getInt();cause=b.getInt();
            require(inside(x,y,side)&&count>0&&inside(goalX,goalY,side));
            require(phase>=0&&phase<STAGE.length&&food>=0&&cause>0&&cause<CAUSE.length);
            require(strike==0||(strike==1&&!returning()));
            contact=strike==1;
        }
    }
    static final class Route {
        int from,to,x,y;
        boolean ship;
        Route(ByteBuffer b,int side){
            from=b.getInt();to=b.getInt();x=b.getInt();y=b.getInt();ship=b.getInt()!=0;
            require(inside(x,y,side));
        }
    }
    static boolean inside(int x,int y,int n){return x>=0&&y>=0&&x<n&&y<n;}
    static void require(boolean ok){if(!ok)throw new IllegalArgumentException("Invalid map");}
    static String string(ByteBuffer b){
        int n=b.getInt();require(n>=0&&n<=512&&n<=b.remaining());
        byte[] raw=new byte[n];b.get(raw);
        return new String(raw,StandardCharsets.UTF_8);
    }
    Town realm(Town t){return t==null?null:courts.get(t.capital);}
    Town owner(int flags){return cities.get(flags&ID);}
    // Only the immediately preceding observation is retained. A quiet
    // survey or a paused redraw must not erase a just-observed land change.
    void compareBorders(DominionChart previous){
        if(previous==null||previous.side!=side||tick<previous.tick||tick-previous.tick>24)return;
        for(Town crown:courts.values()){
            Town prior=previous.courts.get(crown.id);
            if(prior==null)continue;
            int land=crown.land-prior.land, towns=crown.towns-prior.towns;
            if(land!=0||towns!=0){
                crown.landChange=land;
                crown.townChange=towns;
                crown.changedAt=tick;
            }else if(tick-prior.changedAt<=24){
                crown.landChange=prior.landChange;
                crown.townChange=prior.townChange;
                crown.changedAt=prior.changedAt;
            }
        }
    }
    DominionChart(byte[] packet){this(packet,false);}
    DominionChart(byte[] packet,boolean religions){
        require(packet!=null&&packet.length<=2097152);
        ByteBuffer b=ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN);
        require(b.getInt()==(religions?0x314c4552:0x444f4d32));
        side=b.getInt();
        int n=b.getInt();
        require(side>=1&&side<=256&&n>=0&&n<=side*side);
        seat=b.getInt();tick=b.getLong();
        tiles=new int[side*side];
        for(int i=0;i<tiles.length;i++)tiles[i]=b.getInt();
        for(int i=0;i<n;i++){
            Town t=new Town(b,side);
            require(cities.put(t.id,t)==null);
            if(t.court())courts.put(t.id,t);
        }
        for(Town t:cities.values()){
            Town capital=realm(t);
            if(capital!=null){capital.subjects+=t.people;capital.towns++;}
        }
        for(int f:tiles){
            Town t=owner(f);
            if(t==null)continue;
            if((f&MARITIME)==0)t.area++;
            if((f&DISPUTED)!=0)t.disputed++;
            if((f&OCCUPIED)!=0)t.occupied++;
        }
        for(Town t:cities.values()){
            Town crown=realm(t);
            if(crown==null)continue;
            crown.land+=t.area;
            crown.challenged+=t.disputed;
            crown.held+=t.occupied;
        }
        int armies=b.getInt();require(armies>=0&&armies<=b.remaining()/44);
        for(int i=0;i<armies;i++){
            Column a=new Column(b,side);
            Town city=cities.get(a.origin),capital=realm(city);
            if(city==null)continue;
            troops.add(a);
            if(capital!=null)capital.forces+=a.count;
        }
        int links=b.getInt();require(links>=0&&links<=b.remaining()/20);
        for(int i=0;i<links;i++)routes.add(new Route(b,side));
        if(religions){
            listening=b.getInt();
            int size=b.getInt();
            require(listening>=0&&listening<=2&&size>=0&&size<=n&&(size==0||listening==2));
            for(int i=0;i<size;i++){
                Town t=cities.get(b.getInt());
                require(t!=null&&t.circle==null);
                t.circle=new Circle(b,t);
                gatherings.add(t);
            }
        }else listening=-1;
        require(!b.hasRemaining());
    }
}
