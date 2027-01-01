// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.Arrays;
import javax.crypto.Mac;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;

/** Standalone JVM format/authentication checks with an ephemeral test-only key. */
public final class LocalCheckpointStoreTest {
    private static final String SLOT="01234567-89ab-4def-8123-456789abcdef";
    private static final String OTHER="01234567-89ab-4def-8123-456789abcdee";
    private static final SecretKey KEY=key((byte)3);
    private static final byte[] ABJ=new byte[32];
    static {
        System.arraycopy("ABJ1".getBytes(StandardCharsets.US_ASCII),0,ABJ,0,4);
    }
    private static SecretKey key(byte b) {
        byte[] bytes=new byte[32];
        Arrays.fill(bytes,b);
        return new SecretKeySpec(bytes,"HmacSHA256");
    }
    private static byte[] read(byte[] frame,long size,SecretKey key,String slot,
            byte[] abj,byte[] expected) throws Exception {
        try {
            return LocalCheckpointStore.readFrame(new ByteArrayInputStream(frame),size,key,slot,abj,expected);
        } catch(IOException shortRead) {
            return null;
        }
    }
    private static void expect(boolean condition,String message) {
        if(!condition)throw new AssertionError(message);
    }
    private static void reject(byte[] journal,byte[] body) throws Exception {
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        try{
            LocalCheckpointStore.writeFrame(out,KEY,SLOT,journal,body);
            throw new AssertionError("invalid pair accepted");
        }catch(IOException expected){expect(out.size()==0,"invalid frame emitted");}
    }
    private static byte[] encode(byte[] journal,byte[] body) throws Exception {
        ByteArrayOutputStream out=new ByteArrayOutputStream();
        LocalCheckpointStore.writeFrame(out,KEY,SLOT,journal,body);
        return out.toByteArray();
    }
    private static byte[] referenceTag(byte[] journal,byte[] body,boolean frontier) throws Exception {
        MessageDigest hash=MessageDigest.getInstance("SHA-256");
        Mac hmac=Mac.getInstance("HmacSHA256");
        hmac.init(KEY);
        hmac.update((frontier?"ABC2":"ABC1").getBytes(StandardCharsets.US_ASCII));
        hmac.update(SLOT.getBytes(StandardCharsets.US_ASCII));
        hmac.update(ByteBuffer.allocate(4).putInt(journal.length).array());
        hmac.update(hash.digest(journal));
        hmac.update(ByteBuffer.allocate(4).putInt(body.length).array());
        return hmac.doFinal(frontier?hash.digest(body):body);
    }
    private static void frontier(byte[] legacy) throws Exception {
        byte[] journal=ABJ.clone();
        journal[3]='F';journal[12]=64;journal[14]=6;journal[15]=(byte)129;
        byte[] afp=legacy.clone();afp[1]='F';
        byte[] frame=encode(journal,afp);
        byte[] receipt=referenceTag(journal,afp,true);
        expect(Arrays.equals(afp,read(frame,frame.length,KEY,SLOT,journal,null)),"Frontier round trip");
        expect(Arrays.equals(receipt,read(frame,frame.length,KEY,SLOT,journal,receipt)),"ABC2 digest receipt");
        expect(read(frame,frame.length,key((byte)4),SLOT,journal,null)==null,"different install");
        expect(read(frame,frame.length,KEY,OTHER,journal,null)==null,"copied slot rejected");
        for(int i:new int[]{0,3,4,44,76,80,120,frame.length-33,frame.length-1}){
            byte[] damaged=frame.clone();damaged[i]^=1;
            expect(read(damaged,damaged.length,KEY,SLOT,journal,null)==null,"corrupt ABC2 at "+i);
        }
        byte[] stale=journal.clone();stale[16]=7;
        expect(read(frame,frame.length,KEY,SLOT,stale,null)==null,"older tick refused");
        stale=journal.clone();stale[31]^=1;
        expect(read(frame,frame.length,KEY,SLOT,stale,null)==null,"changed final journal byte");
        // Correctly authenticated but wrong native type still cannot reach JNI.
        byte[] wrong=frame.clone();
        System.arraycopy(legacy,0,wrong,80,legacy.length);
        System.arraycopy(referenceTag(journal,legacy,true),0,wrong,wrong.length-32,32);
        expect(read(wrong,wrong.length,KEY,SLOT,journal,null)==null,"legacy body inside ABC2");
        reject(journal,legacy);reject(ABJ,afp);reject(journal,Arrays.copyOf(afp,11));
        reject(journal,frame);
        byte[] abj2=Arrays.copyOf(ABJ,32+32+228);abj2[3]='2';abj2[24]=1;
        byte[] oldFrame=encode(abj2,legacy);
        expect(Arrays.equals(legacy,read(oldFrame,oldFrame.length,KEY,SLOT,abj2,null)),"ABJ2 remains readable");
        expect(read(oldFrame,oldFrame.length,KEY,SLOT,journal,null)==null,"ABC1 cannot replace ABC2");
        reject(abj2,afp);
        journal[15]=(byte)193;
        expect(read(frame,frame.length,KEY,SLOT,journal,null)==null,"different Frontier rules");
        expect(!WorldSlots.isPortableBackup(frame)&&!WorldSlots.isPortableBackup(afp),"private frame import rejected");
        reject(ABJ,Arrays.copyOf(legacy,LocalCheckpointStore.MAX_LEGACY+1));
        reject(journal,Arrays.copyOf(afp,LocalCheckpointStore.MAX_PAYLOAD+1));
        byte[] large=Arrays.copyOf(afp,LocalCheckpointStore.MAX_PAYLOAD);
        large[large.length-1]=73;
        Path tmp=Files.createTempFile("aether-checkpoint-", ".abc2");
        try{
            byte[] tag;
            try(java.io.OutputStream out=Files.newOutputStream(tmp)){
                tag=LocalCheckpointStore.writeFrame(out,KEY,SLOT,journal,large);
            }
            try(java.io.InputStream in=Files.newInputStream(tmp)){
                expect(Arrays.equals(tag,LocalCheckpointStore.readFrame(in,Files.size(tmp),
                        KEY,SLOT,journal,tag)),"32 MiB streamed readback");
            }
        }finally{Files.deleteIfExists(tmp);}
    }
    public static void main(String[] ignored) throws Exception {
        byte[] payload=new byte[9999];
        for(int i=0;i<payload.length;i++)payload[i]=(byte)(i*13);
        System.arraycopy("ACP1".getBytes(StandardCharsets.US_ASCII),0,payload,0,4);
        ByteArrayOutputStream stream=new ByteArrayOutputStream();
        byte[] tag=LocalCheckpointStore.writeFrame(stream,KEY,SLOT,ABJ,payload);
        byte[] frame=stream.toByteArray();
        expect(Arrays.equals(tag,referenceTag(ABJ,payload,false)),"legacy ABC1 wire compatibility");
        expect(Arrays.equals(payload,read(frame,frame.length,KEY,SLOT,ABJ,null)),"payload round trip");
        expect(Arrays.equals(tag,read(frame,frame.length,KEY,SLOT,ABJ,tag)),"streamed readback");
        expect(read(frame,frame.length,KEY,SLOT,ABJ,new byte[32])==null,"wrong write receipt");
        expect(read(frame,frame.length,key((byte)7),SLOT,ABJ,null)==null,"different local key");
        expect(read(frame,frame.length,KEY,OTHER,ABJ,null)==null,"wrong private slot");
        expect(read(frame,frame.length,KEY,"../"+SLOT,ABJ,null)==null,"untrusted path input");
        expect(read(frame,frame.length,KEY,"legacy",ABJ,null)==null,"legacy slots unchanged");
        byte[] changedAbj=ABJ.clone();
        changedAbj[16]=1;
        expect(read(frame,frame.length,KEY,SLOT,changedAbj,null)==null,"wrong full ABJ digest");
        expect(read(frame,frame.length,KEY,SLOT,Arrays.copyOf(ABJ,33),null)==null,"wrong ABJ length");
        for(int i:new int[]{0,5,42,50,80,frame.length-33,frame.length-1}){
            byte[] changed=frame.clone();
            changed[i]^=1;
            expect(read(changed,changed.length,KEY,SLOT,ABJ,null)==null,"altered cache byte "+i);
        }
        byte[] badLength=frame.clone();
        ByteBuffer.wrap(badLength).putInt(76,Integer.MAX_VALUE);
        expect(read(badLength,badLength.length,KEY,SLOT,ABJ,null)==null,"oversized declared payload");
        expect(read(frame,Long.MAX_VALUE,KEY,SLOT,ABJ,null)==null,"oversized actual file");
        expect(read(Arrays.copyOf(frame,frame.length-1),frame.length,KEY,SLOT,ABJ,null)==null,"short read");
        expect(read(Arrays.copyOf(frame,frame.length+1),frame.length,KEY,SLOT,ABJ,null)==null,"trailing data");
        frontier(payload);
        System.out.println("LocalCheckpointStore JVM framing and platform HMAC tests PASS");
    }
}
