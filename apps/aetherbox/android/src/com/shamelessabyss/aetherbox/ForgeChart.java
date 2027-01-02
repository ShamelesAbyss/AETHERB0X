// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.concurrent.ThreadLocalRandom;

/** One exact, immutable preview request is also the creation receipt. */
final class ForgeChart {
    static final int CANVAS=6;
    static final int[] SIZES={64,96,128,256};
    static final String[] STORIES={
        "Small islands put a premium on good harbours.",
        "Follow broken shores around a drowned heartland.",
        "Explore broad lands divided by open water.",
        "Trace winding rivers through the lowlands.",
        "Scout the long shores of a sea rift.",
        "Find room to settle among volcanic uplands.",
        "Shape the terrain yourself and place the first settlers."
    };

    static final class Request {
        final long seed;
        final int family,side;
        final boolean settled,peaceful,independent;

        Request(long seed,int family,int side,boolean settled,boolean peaceful,boolean independent){
            if(family<0||family>CANVAS||(side!=64&&side!=96&&side!=128&&side!=256))
                throw new IllegalArgumentException("Unsupported chart");
            this.seed=seed;this.family=family;this.side=side;
            this.settled=settled;this.peaceful=peaceful;this.independent=independent;
        }
        static Request fresh(){
            ThreadLocalRandom random=ThreadLocalRandom.current();
            return new Request(random.nextLong(),random.nextInt(CANVAS),64,true,false,true);
        }
        boolean inhabited(){return settled&&family!=CANVAS;}
        String label(){return WorldSlots.PRESETS[7+family];}
        String number(){return Long.toUnsignedString(seed);}
        int selector(){
            return (10+family)|0x2500|(inhabited()?0x200:0)|(peaceful?0x800:0)|(independent?0:0x4000);
        }
        Request geography(int family,int side){
            return new Request(seed,family,side,settled,peaceful,independent);
        }
        Request shuffle(boolean holdFamily,boolean holdSize){
            ThreadLocalRandom random=ThreadLocalRandom.current();
            // Leave canvas and the largest scale as deliberate choices.
            int nextFamily=holdFamily?family:random.nextInt(CANVAS);
            int nextSide=holdSize?side:SIZES[random.nextInt(SIZES.length-1)];
            return new Request(random.nextLong(),nextFamily,nextSide,settled,peaceful,independent);
        }
    }

    /** Seven completed charts including the one on screen. A failed or stale
     * preview never gets a slot. Undo moves a cursor, so even a chart we have
     * just stepped back from remains available for a visual comparison. */
    static final class History {
        private final ArrayList<ForgeChart> charts=new ArrayList<>();
        private int cursor;
        void clear(){charts.clear();cursor=0;}
        int size(){return charts.size();}
        ForgeChart at(int index){return charts.get(index);}
        boolean canGoBack(){return cursor+1<charts.size();}
        ForgeChart back(){return canGoBack()?charts.get(++cursor):null;}

        void remember(ForgeChart next){
            // After browsing back or choosing a thumbnail, one press should
            // take the player to the chart they were actually looking at.
            if(cursor>0)charts.add(0,charts.remove(cursor));
            cursor=0;
            Request r=next.request;
            for(int i=0;i<charts.size();i++){
                Request old=charts.get(i).request;
                if(old.seed==r.seed&&old.family==r.family&&old.side==r.side
                        &&old.settled==r.settled&&old.peaceful==r.peaceful
                        &&old.independent==r.independent){
                    charts.remove(i);
                    break;
                }
            }
            charts.add(0,next);
            if(charts.size()>7)charts.remove(charts.size()-1);
        }
    }

    static final class Site {
        final int x,y,color,people;
        final String town,species;
        Site(ByteBuffer b,int side)throws CharacterCodingException{
            x=b.getInt();y=b.getInt();color=b.getInt();people=b.getInt();
            if(x<0||y<0||x>=side||y>=side||people<0)
                throw new IllegalArgumentException("Founding site outside chart");
            town=string(b);species=string(b);
        }
    }

    final Request request;
    final String name,detail;
    final int wildlife;
    final int[] pixels;
    final Site[] sites;

    static ForgeChart read(Request request,byte[] packet){
        if(packet==null||packet.length>512*1024)return null;
        try{return new ForgeChart(request,ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN));}
        catch(CharacterCodingException|java.nio.BufferUnderflowException|IllegalArgumentException invalid){
            return null;
        }
    }

    private ForgeChart(Request request,ByteBuffer data)throws CharacterCodingException{
        this.request=request;
        if(data.getInt()!=0x31414657||data.getInt()!=request.side)
            throw new IllegalArgumentException("Chart version or scale changed");
        wildlife=data.getInt();
        int count=data.getInt();
        if(count<0||count>64||wildlife<0||(!request.inhabited()&&count>0))
            throw new IllegalArgumentException("Invalid founders");
        name=string(data);detail=string(data);
        pixels=new int[request.side*request.side];
        data.asIntBuffer().get(pixels);
        data.position(data.position()+pixels.length*4);
        sites=new Site[count];
        for(int i=0;i<count;i++)sites[i]=new Site(data,request.side);
        if(data.hasRemaining())throw new IllegalArgumentException("Unrecognized chart data");
    }

    private static String string(ByteBuffer data)throws CharacterCodingException{
        int size=data.getInt();
        if(size<=0||size>2048||size>data.remaining())throw new IllegalArgumentException("Invalid legend");
        ByteBuffer field=data.slice();
        field.limit(size);
        data.position(data.position()+size);
        return StandardCharsets.UTF_8.newDecoder().decode(field).toString();
    }
}
