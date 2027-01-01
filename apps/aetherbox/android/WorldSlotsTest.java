// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.UUID;

public final class WorldSlotsTest {
    private static byte[] header(long seed,int preset) {
        byte[] b=new byte[32];b[0]='A';b[1]='B';b[2]='J';b[3]='1';
        for(int i=0;i<8;i++)b[4+i]=(byte)(seed>>>(8*i));
        b[14]=(byte)preset;return b;
    }
    public static void main(String[] args) throws Exception {
        final Path root=Files.createTempDirectory("aetherworld-slots");
        final WorldSlots ws=new WorldSlots(root.toFile());
        assert ws.list().isEmpty();
        final byte[] legacy=header(-1L,0), old=header(9L,1), second=header(9L,1);
        Files.write(ws.path(WorldSlots.LEGACY).toPath(),legacy);
        final String alpha=ws.newId();Files.write(ws.path(alpha).toPath(),old);
        final String beta=ws.newId();Files.write(ws.path(beta).toPath(),second);
        assert !alpha.equals(beta)&&ws.list().size()==3;
        assert ws.list().get(0).label.contains("18446744073709551615");
        final WorldSlots reopened=new WorldSlots(root.toFile());
        byte[] importBearing=Arrays.copyOf(header(9L,1),32+32+228);
        importBearing[3]='2'; importBearing[24]=1;
        Files.write(reopened.path(beta).toPath(),importBearing);
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
        Files.write(reopened.path(beta).toPath(),Arrays.copyOf(importBearing,importBearing.length-1));
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&e.recover);

        final byte[] v3=Arrays.copyOf(header(11L,3),32+32);
        v3[3]='3';v3[24]=1;v3[28+8]=44;
        final byte[] v3WithCard=Arrays.copyOf(v3,32+2*32+228);
        v3WithCard[24]=2;v3WithCard[28+32+8]=18;
        for(byte[] fixture:new byte[][]{v3,v3WithCard}){
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        byte[] v4=v3.clone();v4[3]='4';v4[28+8]=45;
        byte[] mixed=v3WithCard.clone();mixed[3]='4';mixed[28+8]=46;
        for (byte[] fixture : new byte[][] {v4,mixed}) {
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        // Shape-only fixtures; Rust remains authoritative for CRC and replay.
        byte[] v5=v4.clone();v5[3]='5';v5[28+8]=47;
        byte[] v5WithCard=mixed.clone();v5WithCard[3]='5';v5WithCard[28+8]=48;
        for (byte[] fixture : new byte[][] {v5,v5WithCard}) {
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        assert WorldSlots.checkpointStatus(v5WithCard,v5WithCard.length-1)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] emptyV5=header(11L,3);emptyV5[3]='5';
        assert WorldSlots.checkpointStatus(emptyV5,emptyV5.length)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        // ABJ6 is a Rust-validated opt-in world-rule history, never cacheable here.
        byte[] v6=v5.clone();v6[3]='6';v6[28+8]=49;v6[28+13]=1;
        byte[] v6WithCard=v5WithCard.clone();v6WithCard[3]='6';v6WithCard[28+8]=49;
        for (byte[] fixture : new byte[][] {v6,v6WithCard}) {
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        byte[] emptyV6=header(11L,3);emptyV6[3]='6';
        assert WorldSlots.checkpointStatus(emptyV6,emptyV6.length)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        assert WorldSlots.checkpointStatus(v6WithCard,v6WithCard.length-1)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        // ABJ7 shelf shape preflight; only native replay can authorize a cast.
        byte[] v7=v6.clone();v7[3]='7';v7[28+8]=50;v7[28+14]=2;
        byte[] v7WithCard=v6WithCard.clone();v7WithCard[3]='7';v7WithCard[28+8]=50;
        for (byte[] fixture : new byte[][] {v7,v7WithCard}) {
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        byte[] emptyV7=header(11L,3);emptyV7[3]='7';
        assert WorldSlots.checkpointStatus(emptyV7,emptyV7.length)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        assert WorldSlots.checkpointStatus(v7WithCard,v7WithCard.length-1)
                ==WorldSlots.CheckpointStatus.RECOVERY;
        // ABJ8 requires explicit ruleset byte 1 (V020) and permits count == 0.
        byte[] emptyV8=header(11L,3);emptyV8[3]='8';emptyV8[15]=1;
        byte[] v8=v7.clone();v8[3]='8';v8[15]=1;v8[28+8]=51;
        byte[] v8Burst=v8.clone();v8Burst[28+8]=52;
        byte[] v8Vent=v8.clone();v8Vent[28+8]=53;
        byte[] v8BothWithCard=Arrays.copyOf(v8,32+4*32+228);
        v8BothWithCard[24]=4;
        v8BothWithCard[28+32+8]=52;
        v8BothWithCard[28+64+8]=53;
        v8BothWithCard[28+96+8]=18;
        for (byte[] fixture : new byte[][] {emptyV8,v8,v8Burst,v8Vent,v8BothWithCard}) {
            Files.write(reopened.path(beta).toPath(),fixture);
            assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            assert !WorldSlots.canUseLocalCache(fixture);
            assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),fixture);
        }
        byte[] badV8Rule0=v8.clone();badV8Rule0[15]=0;
        byte[] badV8Rule2=v8.clone();badV8Rule2[15]=2;
        assert WorldSlots.checkpointStatus(badV8Rule0,badV8Rule0.length)==WorldSlots.CheckpointStatus.RECOVERY;
        assert WorldSlots.checkpointStatus(badV8Rule2,badV8Rule2.length)==WorldSlots.CheckpointStatus.RECOVERY;
        assert WorldSlots.checkpointStatus(v8BothWithCard,v8BothWithCard.length-1)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] badV1Rule1=header(11L,3);badV1Rule1[15]=1;
        assert WorldSlots.checkpointStatus(badV1Rule1,badV1Rule1.length)==WorldSlots.CheckpointStatus.RECOVERY;
        assert !WorldSlots.canUseLocalCache(badV1Rule1);
        byte[] unsupported=v8.clone();unsupported[3]='9';
        Files.write(reopened.path(beta).toPath(),unsupported);
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)
                &&e.status==WorldSlots.CheckpointStatus.NEWER_FORMAT&&e.recover);
        assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),unsupported);
        byte[] truncated=Arrays.copyOf(v3WithCard,v3WithCard.length-1);
        Files.write(reopened.path(beta).toPath(),truncated);
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)
                &&e.status==WorldSlots.CheckpointStatus.RECOVERY);
        assert Arrays.equals(Files.readAllBytes(reopened.path(beta).toPath()),truncated);
        // Portable provider reads are bounded and close before returning. This
        // is shell validation only, not external replay authorization.
        byte[] readSource=header(61L,3);
        final boolean[] inputClosed={false};
        java.io.InputStream partial=new java.io.ByteArrayInputStream(readSource){
            @Override public synchronized int read(byte[] b,int o,int n){return super.read(b,o,Math.min(3,n));}
            @Override public void close(){inputClosed[0]=true;}
        };
        assert Arrays.equals(readSource,WorldSlots.readPortableBackup(()->partial));
        assert inputClosed[0];
        byte[] maxSource=Arrays.copyOf(readSource,WorldSlots.MAX_JOURNAL);
        assert WorldSlots.readPortableBackup(()->new java.io.ByteArrayInputStream(maxSource)).length
                ==WorldSlots.MAX_JOURNAL;
        assert WorldSlots.checkpointStatus(maxSource,maxSource.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] overSource=new byte[WorldSlots.MAX_DURABLE_WORLD+1024];
        java.io.ByteArrayInputStream tooLarge=new java.io.ByteArrayInputStream(overSource);
        try{WorldSlots.readPortableBackup(()->tooLarge);throw new AssertionError("oversize accepted");}
        catch(java.io.IOException expected){assert tooLarge.available()==1023;}
        for(WorldSlots.BackupSource bad:new WorldSlots.BackupSource[]{
                ()->null,
                ()->{throw new java.io.IOException("provider open");},
                ()->new java.io.InputStream(){
                    @Override public int read(){return 0;}
                    @Override public int read(byte[] b,int o,int n){return 0;}
                },
                ()->new java.io.InputStream(){
                    @Override public int read() throws java.io.IOException {throw new java.io.IOException("provider read");}
                },
                ()->new java.io.ByteArrayInputStream(readSource){
                    @Override public void close() throws java.io.IOException {throw new java.io.IOException("provider close");}
                }}){
            try{WorldSlots.readPortableBackup(bad);throw new AssertionError("provider failure accepted");}
            catch(java.io.IOException expected){}
        }
        byte[] newer=readSource.clone();newer[3]='9';
        byte[] newerRead=WorldSlots.readPortableBackup(()->new java.io.ByteArrayInputStream(newer));
        assert WorldSlots.checkpointStatus(newerRead,newerRead.length)==WorldSlots.CheckpointStatus.NEWER_FORMAT;
        byte[] partialHeader=WorldSlots.readPortableBackup(()->new java.io.ByteArrayInputStream(new byte[10]));
        assert WorldSlots.checkpointStatus(partialHeader,partialHeader.length)==WorldSlots.CheckpointStatus.RECOVERY;

        // Export admission is the native snapshot's exact portable envelope,
        // not an app-private cache and not the provider's MIME type.
        assert WorldSlots.freezePortableBackup(null)==null;
        assert WorldSlots.freezePortableBackup(new byte[31])==null;
        assert WorldSlots.freezePortableBackup(new byte[WorldSlots.MAX_JOURNAL+1])==null;
        byte[] liveSnapshot=header(71L,3);
        byte[] detached=WorldSlots.freezePortableBackup(liveSnapshot);
        assert detached!=null&&detached!=liveSnapshot&&Arrays.equals(detached,liveSnapshot);
        liveSnapshot[3]='9';
        assert detached[3]=='1';
        assert WorldSlots.freezePortableBackup(liveSnapshot)==null;
        liveSnapshot[3]='8'; // Wrong marker.
        assert WorldSlots.freezePortableBackup(liveSnapshot)==null;
        liveSnapshot[15]=1;
        assert Arrays.equals(WorldSlots.freezePortableBackup(liveSnapshot),liveSnapshot);

        // Capture the same stream contract used by the chosen Android
        // provider without requiring or touching a real external destination.
        final boolean[] closed={false};
        ByteArrayOutputStream sink=new ByteArrayOutputStream(){
            @Override public void close(){closed[0]=true;}
        };
        WorldSlots.writePortableBackup(detached,()->sink);
        assert closed[0]&&Arrays.equals(sink.toByteArray(),detached);
        try {
            WorldSlots.writePortableBackup(null,()->{throw new AssertionError("invalid bytes opened");});
            throw new AssertionError("invalid bytes accepted");
        } catch(IOException expected){assert expected.getMessage().equals("Backup shape rejected");}
        try {
            WorldSlots.writePortableBackup(detached,()->null);
            throw new AssertionError("null stream accepted");
        } catch(IOException expected){assert expected.getMessage().equals("No document writer");}
        closed[0]=false;
        try {
            WorldSlots.writePortableBackup(detached,()->new OutputStream(){
                @Override public void write(int b) throws IOException {throw new IOException("write");}
                @Override public void close(){closed[0]=true;}
            });
            throw new AssertionError("write failure hidden");
        } catch(IOException expected){assert expected.getMessage().equals("write")&&closed[0];}
        try {
            WorldSlots.writePortableBackup(detached,()->new ByteArrayOutputStream(){
                @Override public void close() throws IOException {throw new IOException("close");}
            });
            throw new AssertionError("close failure hidden");
        } catch(IOException expected){assert expected.getMessage().equals("close");}

        final byte[] emptyNewer=header(11L,3);emptyNewer[3]='3';
        assert WorldSlots.checkpointStatus(emptyNewer,emptyNewer.length)
                ==WorldSlots.CheckpointStatus.RECOVERY;

        // ABD1 durable checkpoint+journal shape preflight; never uses ACP1 local cache.
        byte[] abd1=new byte[44+128+4];
        abd1[0]='A';abd1[1]='B';abd1[2]='D';abd1[3]='1';
        for(int i=0;i<8;i++)abd1[4+i]=(byte)(4507L>>>(8*i));
        abd1[12]=(byte)128;abd1[13]=0;abd1[14]=3;abd1[15]=1;
        for(int i=0;i<8;i++)abd1[16+i]=(byte)(4096L>>>(8*i));
        for(int i=0;i<8;i++)abd1[24+i]=(byte)(4112L>>>(8*i));
        for(int i=0;i<4;i++)abd1[32+i]=(byte)(128>>>(8*i));
        assert WorldSlots.checkpointStatus(abd1,abd1.length)==WorldSlots.CheckpointStatus.READY;
        assert !WorldSlots.canUseLocalCache(abd1);
        assert WorldSlots.freezePortableBackup(abd1)!=null;
        Files.write(reopened.path(beta).toPath(),abd1);
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
        // Paid receipts are 24 bytes each (matching industry::RECEIPT_BYTES).
        byte[] abd1Paid=new byte[44+24+128+4];
        System.arraycopy(abd1,0,abd1Paid,0,44);
        abd1Paid[40]=1;
        assert WorldSlots.checkpointStatus(abd1Paid,abd1Paid.length)==WorldSlots.CheckpointStatus.READY;
        assert WorldSlots.checkpointStatus(abd1Paid,abd1Paid.length-12)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abd2=abd1.clone();abd2[3]='2';
        assert WorldSlots.checkpointStatus(abd2,abd2.length)==WorldSlots.CheckpointStatus.NEWER_FORMAT;
        byte[] abd9=abd1.clone();abd9[3]='9';
        assert WorldSlots.checkpointStatus(abd9,abd9.length)==WorldSlots.CheckpointStatus.NEWER_FORMAT;
        byte[] abdBadSide=abd1.clone();abdBadSide[12]=0;abdBadSide[13]=1; // side = 256
        assert WorldSlots.checkpointStatus(abdBadSide,abdBadSide.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abdBadFlags=abd1.clone();abdBadFlags[42]=1;
        assert WorldSlots.checkpointStatus(abdBadFlags,abdBadFlags.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abdBadTicks=abd1.clone();
        for(int i=0;i<8;i++)abdBadTicks[24+i]=(byte)(4095L>>>(8*i)); // terminal < anchor
        assert WorldSlots.checkpointStatus(abdBadTicks,abdBadTicks.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abdTrunc=Arrays.copyOf(abd1,abd1.length-1);
        assert WorldSlots.checkpointStatus(abdTrunc,abdTrunc.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abdTrailing=Arrays.copyOf(abd1,abd1.length+5); // non-multiple of 228
        assert WorldSlots.checkpointStatus(abdTrailing,abdTrailing.length)==WorldSlots.CheckpointStatus.RECOVERY;
        byte[] abdOver=new byte[WorldSlots.MAX_DURABLE_WORLD+16];
        System.arraycopy(abd1,0,abdOver,0,abd1.length);
        try{WorldSlots.readPortableBackup(()->new java.io.ByteArrayInputStream(abdOver));
            throw new AssertionError("oversize ABD1 accepted");}
        catch(java.io.IOException expected){}
        // Fresh-slot import never overwrites an existing slot.
        String freshId=reopened.newId();
        assert !freshId.equals(alpha)&&!freshId.equals(beta);
        byte[] alphaBefore=Files.readAllBytes(reopened.path(alpha).toPath());
        Files.write(reopened.path(freshId).toPath(),abd1);
        assert Arrays.equals(Files.readAllBytes(reopened.path(alpha).toPath()),alphaBefore);
        assert Arrays.equals(Files.readAllBytes(reopened.path(freshId).toPath()),abd1);

        // Optional actual native output pass-through gate. The native producer
        // and accept/reject oracle remain separate from this metadata test.
        for(String arg:args){
            Path nativeOutput=Path.of(arg);
            byte[] fromNative=Files.readAllBytes(nativeOutput);
            boolean isAbj=fromNative[0]=='A'&&fromNative[1]=='B'&&fromNative[2]=='J'&&fromNative[3]>='1'&&fromNative[3]<='8';
            boolean isAbd=fromNative[0]=='A'&&fromNative[1]=='B'&&fromNative[2]=='D'&&fromNative[3]=='1';
            assert isAbj||isAbd;
            if(isAbd)assert !WorldSlots.canUseLocalCache(fromNative);
            assert Arrays.equals(WorldSlots.freezePortableBackup(fromNative),fromNative);
            assert Arrays.equals(WorldSlots.readPortableBackup(()->new java.io.ByteArrayInputStream(fromNative)),fromNative);
            Files.write(reopened.path(beta).toPath(),fromNative);
            WorldSlots reopenedFresh=new WorldSlots(root.toFile());
            assert reopenedFresh.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
            byte[] retained=Files.readAllBytes(reopenedFresh.path(beta).toPath());
            assert Arrays.equals(fromNative,retained);
            Files.write(Path.of(arg+".shelf-roundtrip"),retained);
        }

        Files.write(reopened.path(beta).toPath(),header(9L,3));
        assert Arrays.equals(Files.readAllBytes(reopened.path(alpha).toPath()),old);
        assert Arrays.equals(Files.readAllBytes(reopened.path(WorldSlots.LEGACY).toPath()),legacy);
        Files.write(Path.of(reopened.path(alpha).getPath()+".bak"),old);
        assert reopened.list().stream().anyMatch(e->e.id.equals(alpha)&&e.recover);
        assert reopened.list().stream().anyMatch(e->e.id.equals(beta)&&!e.recover);
        for(String bad:new String[]{"../../old","/tmp/escape","00000000-0000-4000-A000-000000000000","/legacy",""}){
            try{ws.path(bad);throw new AssertionError(bad);}catch(java.io.IOException expected){}
        }
        final String evil=UUID.randomUUID().toString();
        Files.createSymbolicLink(ws.path(evil).toPath(),ws.path(beta).toPath());
        try{ws.path(evil);throw new AssertionError("symlink followed");}catch(java.io.IOException expected){}
        assert WorldSlots.parseSeed("18446744073709551615")==-1L;
        try{WorldSlots.parseSeed("18446744073709551616");throw new AssertionError("overflow accepted");}
        catch(NumberFormatException expected){}
        for(int i=4;i<WorldSlots.MAX_SLOTS;i++)Files.write(ws.path(ws.newId()).toPath(),old);
        try{ws.newId();throw new AssertionError("slot limit not enforced");}catch(java.io.IOException expected){}
        System.out.println("WorldSlotsTest PASS");
    }
}
