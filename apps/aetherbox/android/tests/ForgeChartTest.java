// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** JVM tests for immutable Play requests and fail-closed WFA1 decoding. */
public final class ForgeChartTest {
    private static void field(ByteBuffer b,String text){
        byte[] utf8=text.getBytes(StandardCharsets.UTF_8);
        b.putInt(utf8.length).put(utf8);
    }
    private static byte[] packet(int n,boolean site){
        ByteBuffer b=ByteBuffer.allocate(4*n*n+500).order(ByteOrder.LITTLE_ENDIAN);
        b.putInt(0x31414657).putInt(n).putInt(6).putInt(site?1:0);
        field(b,"Æther");field(b,"Two shores");
        for(int i=0;i<n*n;i++)b.putInt(0xff00aa00+i);
        if(site){
            b.putInt(n-1).putInt(3).putInt(0xff883344).putInt(5);
            field(b,"Mere");field(b,"Goblin");
        }
        return Arrays.copyOf(b.array(),b.position());
    }
    private static void admission(int family,int side){
        byte[] abj=new byte[32];
        abj[0]='A';abj[1]='B';abj[2]='J';abj[3]='F';
        abj[12]=(byte)side;abj[13]=(byte)(side>>8);abj[14]=(byte)(family+7);
        for(int flags:new int[]{161,177,225,241,129,193,255,0,1}){
            abj[15]=(byte)flags;
            boolean supported=flags==161||flags==177||flags==225||flags==241;
            assert WorldSlots.isPortableBackup(abj)==supported;
            assert WorldSlots.canUseLocalCache(abj)==supported;
        }
        abj[15]=(byte)161;
        java.util.zip.CRC32 crc=new java.util.zip.CRC32();
        crc.update(abj,0,28);
        ByteBuffer.wrap(abj).order(ByteOrder.LITTLE_ENDIAN).putInt(28,(int)crc.getValue());
        assert WorldSlots.continueEligible(abj);
        abj[4]^=1;
        assert WorldSlots.isPortableBackup(abj)&&!WorldSlots.continueEligible(abj);
        abj[3]='1';abj[15]=0;assert !WorldSlots.isPortableBackup(abj);
        abj[3]='8';abj[15]=1;assert !WorldSlots.isPortableBackup(abj);
        abj[3]='F';abj[15]=(byte)161;abj[14]=14;assert !WorldSlots.isPortableBackup(abj);
    }
    private static ForgeChart preview(long seed,boolean peaceful){
        ForgeChart.Request r=new ForgeChart.Request(seed,2,64,true,peaceful,true);
        return ForgeChart.read(r,packet(64,true));
    }
    private static void history(){
        ForgeChart.History h=new ForgeChart.History();
        assert h.size()==0&&!h.canGoBack()&&h.back()==null;
        ForgeChart first=preview(-1L,false), second=preview(2,false), third=preview(3,false);
        h.remember(first);h.remember(second);h.remember(third);
        assert h.back()==second&&h.back()==first&&h.back()==null;
        assert h.size()==3&&h.at(0)==third;
        h.remember(third);
        assert h.back()==first;
        ForgeChart peace=preview(-1L,true);
        h.remember(peace);
        assert h.size()==4&&h.at(0).request.peaceful&&h.back()==first;
        assert h.at(1).request.number().equals("18446744073709551615");
        ForgeChart same=preview(-1L,false);
        h.remember(same);
        assert h.size()==4&&h.at(0)==same&&h.back()==peace;
        for(int i=10;i<20;i++)h.remember(preview(i,false));
        assert h.size()==7&&h.at(0).request.seed==19;
        for(int i=18;i>=13;i--)assert h.back().request.seed==i;
        assert !h.canGoBack()&&h.back()==null;
        h.clear();assert h.size()==0&&h.back()==null;
        h.remember(first);assert !h.canGoBack();
    }
    public static void main(String[] args){
        history();
        String full="13762283057876645407";
        long seed=WorldSlots.parseSeed(full);
        assert seed<0;
        for(int f=0;f<=6;f++)for(int n:new int[]{64,96,128,256}){
            admission(f,n);
            ForgeChart.Request r=new ForgeChart.Request(seed,f,n,true,false,true);
            assert r.selector()==(f==6?0x2510:0x270a+f);
            assert r.shuffle(true,true).family==f;
            assert r.shuffle(true,true).side==n;
            assert r.number().equals(full);
            ForgeChart.Request empty=new ForgeChart.Request(seed,f,n,false,true,false);
            assert empty.selector()==(0x6d00|f+10);
            assert empty.label().equals(WorldSlots.PRESETS[7+f]);
            byte[] packet=packet(n,f!=6);
            ForgeChart c=ForgeChart.read(r,packet);
            assert c!=null&&c.request==r&&c.pixels[n]==0xff00aa00+n;
            assert c.name.equals("Æther")&&c.detail.equals("Two shores")&&c.wildlife==6;
            if(f!=6){
                assert c.sites[0].x==n-1&&c.sites[0].species.equals("Goblin");
                assert c.sites[0].people==5&&c.sites[0].town.equals("Mere");
                assert ForgeChart.read(empty,packet)==null;
            }
            for(int cut:new int[]{0,2,14,25,packet.length-1,packet.length+1})
                assert ForgeChart.read(r,Arrays.copyOf(packet,cut))==null;
            for(int off:new int[]{0,4,8,12,16,20}){
                byte[] bad=packet.clone();
                Arrays.fill(bad,off,off+4,(byte)0xff);
                assert ForgeChart.read(r,bad)==null;
            }
        }
        System.out.println("28 charts, malformed packets, 64-bit seeds and ABJF variants passed");
    }
}
