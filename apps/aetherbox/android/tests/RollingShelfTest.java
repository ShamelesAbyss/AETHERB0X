// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.zip.CRC32;
import javax.crypto.spec.SecretKeySpec;

/** JVM transport tests. Artificial payloads exercise the store, not native acceptance. */
public final class RollingShelfTest {
    private static RollingShelf store(Path root,int key) throws IOException {
        byte[] secret=new byte[32];Arrays.fill(secret,(byte)key);
        return new RollingShelf(root.toFile(),create->new SecretKeySpec(secret,"HmacSHA256"));
    }
    private static byte[] finish(ByteBuffer b){
        CRC32 crc=new CRC32();crc.update(b.array(),0,b.capacity()-4);
        b.putInt(b.capacity()-4,(int)crc.getValue());
        return b.array();
    }
    private static ByteBuffer header(ByteBuffer b,long seed){
        return b.putLong(seed).putShort((short)64).put((byte)6).put((byte)129);
    }
    private static byte[] base(long seed,long generation,long tick){
        ByteBuffer b=ByteBuffer.allocate(128).order(ByteOrder.LITTLE_ENDIAN);
        b.putInt(0x31504641).putInt(32).putInt(0x31424641);
        return finish(header(b,seed).putLong(tick).putLong(generation));
    }
    private static byte[] tail(byte[] base,int elapsed){
        ByteBuffer b=ByteBuffer.allocate(52).order(ByteOrder.LITTLE_ENDIAN);
        b.putInt(0x31544641).put(base,12,12).putLong(elapsed).putInt(0)
                .put(base,32,8).put(base,24,8).put(base,base.length-4,4);
        return finish(b);
    }
    private static void require(boolean valid){
        if(!valid)throw new AssertionError("Invalid rolling shelf result");
    }
    interface Attempt {void run() throws Exception;}
    private static void refused(Attempt call) throws Exception{
        try{call.run();throw new AssertionError("Damaged or stale data accepted");}
        catch(IOException expected){/* fails closed */}
    }
    private static Path path(Path root,RollingShelf.Cursor current,String ext){
        return root.resolve("aetherbox-private-worlds-v1").resolve(current.id+"."+current.side+"."+ext);
    }
    private static void interrupted(String stop) throws Exception{
        Path root=Files.createTempDirectory("private-interrupt");
        RollingShelf shelf=store(root,1);
        byte[] a=base(9181,1,8),b=base(9181,2,40);
        RollingShelf.Cursor first=shelf.publish(null,a,tail(a,0));
        RollingShelf.Cursor second=shelf.publish(first,null,tail(a,3));
        refused(()->shelf.publish(second,b,tail(b,2),point->{
            if(point.equals(stop))throw new IOException("Injected interruption");
        }));
        RollingShelf.Loaded loaded=store(root,1).open(second.id,null);
        require(loaded.cursor.tick==(stop.equals("record-installed")?42:11));
        require(Arrays.equals(loaded.base,stop.equals("record-installed")?b:a));
        require(Arrays.equals(Files.readAllBytes(path(root,second,"base")),a));
    }
    public static void main(String[] args) throws Exception{
        for(String stop:new String[]{"base-staged","base-installed","record-staged","record-installed"})
            interrupted(stop);
        Path root=Files.createTempDirectory("private-pair");
        RollingShelf shelf=store(root,1);
        byte[] a=base(9181,1,8),next=base(9181,2,40);
        require(shelf.list().isEmpty());
        RollingShelf.Cursor s1=shelf.publish(null,a,tail(a,0));
        RollingShelf.Cursor s2=shelf.publish(s1,null,tail(a,1));
        RollingShelf.Cursor s3=shelf.publish(s2,null,tail(a,2),point->{
            if(point.startsWith("base-"))throw new AssertionError("Rewrote immutable base");
        });
        require(s3.tick==10&&s3.sequence==3&&shelf.list().size()==1);
        require(store(root,1).open(s3.id,null).cursor.tick==10);
        require(store(root,1).open(s3.id,s3).cursor.tick==9);
        refused(()->store(root,2).open(s3.id,null));
        refused(()->shelf.open("../"+s3.id,null));
        refused(()->shelf.publish(s1,null,tail(a,3)));
        refused(()->shelf.publish(s3,null,tail(a,0)));
        refused(()->shelf.publish(s3,null,tail(next,2)));
        refused(()->shelf.publish(s3,a,tail(next,2)));
        refused(()->shelf.publish(s3,null,tail(base(92,1,8),4)));
        refused(()->shelf.publish(s3,new byte[48],tail(a,3)));
        refused(()->shelf.publish(s3,null,new byte[RollingShelf.MAX_TAIL+1]));
        require(!WorldSlots.isPortableBackup(a)&&!WorldSlots.isPortableBackup(tail(a,1)));
        RollingShelf.Cursor s4=shelf.publish(s3,next,tail(next,0));
        require(store(root,1).open(s4.id,null).cursor.tick==40);
        Path newest=path(root,s4,"arr"),newestBase=path(root,s4,"base");
        byte[] record=Files.readAllBytes(newest);
        Files.write(newest,Arrays.copyOf(record,14));
        require(store(root,1).open(s4.id,null).cursor.tick==10);
        Files.write(newest,record);
        Files.write(newestBase,a);
        require(store(root,1).open(s4.id,null).cursor.tick==10);
        Files.write(newestBase,next);
        byte[] broken=record.clone();broken[broken.length-1]^=1;Files.write(newest,broken);
        RollingShelf.Loaded recovered=store(root,1).open(s4.id,null);
        require(recovered.cursor.recovered&&recovered.cursor.tick==10);
        RollingShelf.Cursor repaired=shelf.publish(recovered.cursor,null,tail(a,7));
        require(store(root,1).open(repaired.id,null).cursor.tick==15);
        RollingShelf.Cursor other=shelf.publish(null,next,tail(next,3));
        Files.write(path(root,other,"arr"),Files.readAllBytes(path(root,s3,"arr")));
        refused(()->shelf.open(other.id,null));
        require(store(root,1).open(repaired.id,null).cursor.tick==15);
        Files.write(path(root,repaired,"arr"),new byte[1]);
        Files.write(path(root,s3,"arr"),new byte[1]);
        refused(()->shelf.open(repaired.id,null));
        require(shelf.list().size()==2);
        System.out.println("RollingShelfTest PASS: force/rename faults, process reopen, alternate recovery, stale writes, tail-only save, slot and key isolation");
    }
}
