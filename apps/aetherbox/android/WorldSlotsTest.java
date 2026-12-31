// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;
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
        for(int i=3;i<WorldSlots.MAX_SLOTS;i++)Files.write(ws.path(ws.newId()).toPath(),old);
        try{ws.newId();throw new AssertionError("slot limit not enforced");}catch(java.io.IOException expected){}
        System.out.println("WorldSlotsTest PASS");
    }
}
