// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.StringJoiner;

public final class FamilyTrailTest {
    // 1 welcomed 2 and 3, 2 welcomed 4, 3 welcomed 5. 4 welcomed 6.
    // 2 has since died. A same-named founder (7) has no relation.
    static void row(ByteBuffer b,int id,int parent,int entered,int lost,int home) {
        b.putInt(id).putInt(parent).putShort((short)entered).putShort((short)lost)
         .putShort((short)0).put((byte)1).put((byte)home).put((byte)(parent==0?0:1));
    }
    public static void main(String[] args) throws Exception {
        ByteBuffer b=ByteBuffer.allocate(512).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{65,66,75,49}).putShort((short)60).putShort((short)1)
                .putShort((short)2).putInt(7).put(new byte[]{1,65,1,66,1,67});
        row(b,1,0,1,0,1);row(b,2,1,3,30,0);row(b,3,1,4,0,1);
        row(b,4,2,22,0,2);row(b,5,3,26,0,1);row(b,6,4,44,0,2);row(b,7,0,52,0,1);
        FamilyBook book=FamilyBook.read(Arrays.copyOf(b.array(),b.position()));
        assert book!=null;
        FamilyTrail path=FamilyTrail.from(book,4);
        assert path.founder==1;
        int[] expected={6,1,3,5};
        assert path.living.size()==expected.length;
        for(int i=0;i<expected.length;i++)assert path.living.get(i).person.id==expected[i];
        assert path.living.get(0).role().equals("Adopted child");
        assert path.living.get(1).role().equals("Guardian’s guardian");
        assert path.living.get(2).role().equals("Guardian’s sibling");
        assert path.living.get(3).role().equals("Cousin");
        assert FamilyTrail.from(book,7).living.isEmpty();
        assert FamilyTrail.from(book,2).living.size()==5;
        assert FamilyTrail.from(book,6).living.get(0).person.id==4;
        assert FamilyTrail.from(book,999)==null && FamilyTrail.from(null,1)==null;
        int[] a=HearthMark.draw(1,4,false);
        assert Arrays.equals(a,HearthMark.draw(1,4,false));
        assert !Arrays.equals(a,HearthMark.draw(1,5,false));
        assert !Arrays.equals(a,HearthMark.draw(1,4,true));
        assert a.length==1024 && a[0]==0 && a[16+16*32]!=0;
        System.out.println("Family trail crosses losses, respects household boundaries and draws stable pins.");
        weave(book);
        evolvingFamily();
        deepLine();
        if(args.length==1)watershed(Files.readAllBytes(Paths.get(args[0])));
        if(args.length==2 && "--proof".equals(args[0])){
            compareRoutes(args[1],"three-generations",18);
            compareRoutes(args[1],"continuous-expansion",6);
            lanterns(args[1]);
        }
        System.out.println("Family loom passed inheritance, branches, movement, loss and world isolation.");
    }

    private static void lanterns(String directory) throws Exception {
        FamilyBook book=FamilyBook.read(Files.readAllBytes(Paths.get(directory,"three-generations.abk")));
        LanternYears y=new LanternYears(book,new PatternAtlas(book,FamilyTrail.from(book,22).subject));
        assert y.carriers()==5 && y.towns.size()==3;
        assert y.event().tick==680 && y.event().subject.id==22;
        LanternBay bay=new LanternBay(y);
        int[] end=bay.render(0).clone();
        assert !Arrays.equals(end,bay.render(7));
        y.seek(y.position()-1);
        assert y.carriers()==4 && y.event().tick==679 && y.event().subject.id==14;
        assert y.event().kind==FamilyBook.Memory.FOUNDED;
        int to=y.event().townId;
        assert y.present[to]==1;
        y.seek(y.position()-1);
        assert y.present[to]==0 && y.carriers()==4;
        y.seek(-1);
        assert y.carriers()==1 && y.event()==null && !Arrays.equals(end,bay.render(0));
        y.seek(9999);
        assert Arrays.equals(end,bay.render(0));
        LanternYears fir=new LanternYears(book,new PatternAtlas(book,FamilyTrail.from(book,5).subject));
        int loss=0;
        for(int i=1;i<=fir.changes.size();i++) {
            fir.seek(i);
            if(fir.event().tick==224 && fir.event().subject.id==12) {
                int place=fir.event().townId;
                assert fir.present[place]==0;
                fir.seek(i-1);
                assert fir.present[place]==1;
                loss++;
            }
        }
        assert loss==1;
        System.out.println("Lantern Years replayed Erik’s departure, Thorn’s adoption and the last light at Cairnwatch.");
    }

    // The native game and Android register independently reconstruct every stop.
    private static void compareRoutes(String directory,String name,int guardian) throws Exception {
        FamilyBook book=FamilyBook.read(Files.readAllBytes(Paths.get(directory,name+".abk")));
        assert book!=null && FamilyTrail.from(book,22).subject.guardian.id==guardian;
        List<String> expected=Files.readAllLines(Paths.get(directory,name+".txt"));
        List<String> actual=new ArrayList<>();
        for(FamilyBook.Person root:book.people) {
            if(root.guardian!=null)continue;
            PatternAtlas a=new PatternAtlas(book,root);
            for(PatternAtlas.Town t:a.stops){
                StringJoiner ids=new StringJoiner(",");
                for(FamilyBook.Person carrier:t.living)ids.add(Integer.toString(carrier.id));
                actual.add(root.id+"|"+WovenBand.name(root)+"|"+a.reach+"|"+a.depth+"|"+t.id+
                        "|"+t.taught+"|"+t.local+"|"+(t.departure==null?0:t.departure.tick)+"|"+ids);
            }
        }
        Collections.sort(actual);
        Collections.sort(expected);
        if(expected.isEmpty() || !actual.equals(expected))
            throw new AssertionError(name+" expected "+expected+" but read "+actual);
        System.out.println(name+" matched "+actual.size()+" native line and town records.");
    }

    private static void weave(FamilyBook book) {
        HouseholdCloth.Visits v=new HouseholdCloth.Visits();
        HouseholdCloth first=v.open(11,FamilyTrail.from(book,1));
        assert first.woven==1 && first.stitches.size()==6 && first.towns==2;
        assert first.gain(book.people.get(5))==3;
        assert first.gain(book.people.get(4))==2;
        assert !first.complete() && !first.stitches.contains(book.people.get(6));
        assert first.story(1).contains("Lost in year 30");
        assert first.story(3).contains("Unwoven");
        assert first.story(3).contains("Passed down by A  #2");
        int[] start=WovenBand.draw(first,0);
        assert start.length==WovenBand.WIDTH*WovenBand.HEIGHT;
        HouseholdCloth branch=v.open(11,FamilyTrail.from(book,6));
        assert branch.woven==4 && branch.gain(book.people.get(1))==0;
        assert branch.gain(book.people.get(4))==2;
        assert !Arrays.equals(WovenBand.draw(branch,0),start);
        assert Arrays.equals(WovenBand.draw(first,0),start); // snapshot remains immutable
        assert v.open(11,FamilyTrail.from(book,4)).woven==4; // no double count
        HouseholdCloth full=v.open(11,FamilyTrail.from(book,5));
        assert full.complete() && full.woven==6;
        assert full.story(3).contains("B → C");
        assert v.open(11,FamilyTrail.from(book,7)).woven==1; // unrelated namesake
        assert v.open(11,FamilyTrail.from(book,1)).complete();
        assert v.open(12,FamilyTrail.from(book,1)).woven==1; // same seed loaded afresh
    }

    // Duplicate settlement names must not merge two different towns.
    private static FamilyBook season(int home,boolean child,boolean lost) {
        ByteBuffer b=ByteBuffer.allocate(256).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{65,66,75,49}).putShort((short)60).putShort((short)1)
                .putShort((short)2).putInt(child?3:2).put(new byte[]{1,65,1,66,1,66});
        row(b,1,0,1,0,1);row(b,2,1,2,lost?30:0,lost?0:home);
        if(child)row(b,3,2,22,0,2);
        return FamilyBook.read(Arrays.copyOf(b.array(),b.position()));
    }

    private static void evolvingFamily() {
        FamilyBook twinTowns=season(2,false,false);
        PatternAtlas atlas=new PatternAtlas(twinTowns,twinTowns.people.get(1));
        assert atlas.reach==2 && atlas.depth==2 && atlas.stops.size()==2;
        assert atlas.stops.get(0).name.equals(atlas.stops.get(1).name);
        assert atlas.stops.get(0).id!=atlas.stops.get(1).id;
        assert atlas.stops.get(0).taught==1 && atlas.stops.get(0).local==0;
        HouseholdCloth.Visits v=new HouseholdCloth.Visits();
        HouseholdCloth before=v.open(1,FamilyTrail.from(season(1,false,false),2));
        HouseholdCloth after=v.open(1,FamilyTrail.from(season(2,false,false),2));
        assert before.complete() && before.towns==1 && after.towns==2;
        assert Arrays.equals(WovenBand.draw(before,1),WovenBand.draw(after,1));
        HouseholdCloth born=v.open(1,FamilyTrail.from(season(2,true,false),1));
        assert !born.complete() && born.woven==2 && born.stitches.size()==3;
        HouseholdCloth lost=v.open(1,FamilyTrail.from(season(2,true,true),3));
        assert lost.complete() && lost.woven==3 && lost.story(1).contains("Lost");
        HouseholdCloth pruned=v.open(2,FamilyTrail.from(season(2,false,true),1));
        assert pruned.complete() && pruned.stitches.size()==1;

        ByteBuffer b=ByteBuffer.allocate(35).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{65,66,75,49}).putShort((short)1).putShort((short)1)
                .putShort((short)1).putInt(1).put(new byte[]{1,65,1,66});
        row(b,1,0,1,1,0);
        HouseholdCloth gone=v.open(3,FamilyTrail.from(FamilyBook.read(b.array()),1));
        assert gone.stitches.isEmpty() && !gone.complete() && gone.towns==0;
    }

    private static void deepLine() {
        int n=98340;
        ByteBuffer b=ByteBuffer.allocate(18+17*n).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{65,66,75,49}).putShort((short)1).putShort((short)1)
                .putShort((short)1).putInt(n).put(new byte[]{1,65,1,66});
        for(int i=1;i<=n;i++)row(b,i,i-1,1,i==n?0:1,i==n?1:0);
        FamilyBook deep=FamilyBook.read(b.array());
        PatternAtlas trace=new PatternAtlas(deep,deep.people.get(n-1));
        assert trace.reach==1 && trace.depth==n && trace.root.id==1;
        HouseholdCloth c=new HouseholdCloth.Visits().open(1,FamilyTrail.from(deep,n));
        assert c.complete() && c.woven==n && c.focus==n-1;
        assert WovenBand.draw(c,n-1).length==WovenBand.WIDTH*WovenBand.HEIGHT;
        assert !Arrays.equals(WovenBand.draw(c,0),WovenBand.draw(c,n-1));
    }

    // Optional native ABK2 snapshot from the three-generations demonstration.
    private static void watershed(byte[] packet) {
        byte[] original=packet.clone();
        FamilyBook book=FamilyBook.read(packet);
        assert book!=null && book.year==22;
        PatternAtlas dawn=new PatternAtlas(book,FamilyTrail.from(book,22).subject);
        assert dawn.root.id==6 && dawn.depth==3 && dawn.reach==2 && dawn.similar==3;
        assert dawn.stops.stream().anyMatch(t->t.name.equals("Cairnford") && t.living.size()==4
                && t.local==3 && t.taught==4);
        PatternAtlas fir=new PatternAtlas(book,FamilyTrail.from(book,5).subject);
        assert fir.stops.stream().anyMatch(t->t.name.equals("Cairnwatch") && t.living.isEmpty()
                && t.witness().id==12 && t.departure.tick==224 && t.detail().contains("lost"));
        System.out.println(dawn.heading()+" / "+fir.heading());
        HouseholdCloth.Visits v=new HouseholdCloth.Visits();
        int[] route={6,22,14,16}, expected={1,3,4,5};
        for(int i=0;i<route.length;i++) {
            FamilyTrail trail=FamilyTrail.from(book,route[i]);
            HouseholdCloth cloth=v.open(1,trail);
            assert cloth.woven==expected[i] && cloth.stitches.size()==5 && cloth.towns==2;
            assert cloth.complete()==(i==3);
            assert trail.subject.home.equals(i==2?"Cairnreach":"Cairnford");
            System.out.println(trail.subject.title()+" in "+trail.subject.home+" / "+cloth.progress());
        }
        HouseholdCloth thorn=v.open(2,FamilyTrail.from(book,22));
        assert thorn.woven==3 && !thorn.complete();
        assert thorn.story(0).contains("Dawn") && thorn.story(3).contains("Swallow");
        assert thorn.story(4).contains("Fir") && thorn.story(4).contains("Krag Slate  #18");
        assert v.open(2,FamilyTrail.from(book,14)).woven==4;
        assert v.open(2,FamilyTrail.from(book,16)).complete();
        assert Arrays.equals(packet,original);
    }
}
