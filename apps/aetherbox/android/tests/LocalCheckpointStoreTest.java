// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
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
    public static void main(String[] ignored) throws Exception {
        byte[] payload=new byte[9999];
        for(int i=0;i<payload.length;i++)payload[i]=(byte)(i*13);
        ByteArrayOutputStream stream=new ByteArrayOutputStream();
        byte[] tag=LocalCheckpointStore.writeFrame(stream,KEY,SLOT,ABJ,payload);
        byte[] frame=stream.toByteArray();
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
        byte[] chunk=new byte[LocalCheckpointStore.MAX_PAYLOAD];
        expect(chunk.length>8*1024*1024,"bounded witness room");
        System.out.println("LocalCheckpointStore JVM framing and platform HMAC tests PASS");
    }
}
