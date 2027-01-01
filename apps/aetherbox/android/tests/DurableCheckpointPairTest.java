// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.*;
import java.util.*;
import java.util.stream.Stream;
import javax.crypto.SecretKey;
import javax.crypto.spec.SecretKeySpec;
import static com.shamelessabyss.aetherbox.DurableCheckpointPair.*;

final class DurableCheckpointPairTest {
    static void demand(boolean ok) { if(!ok) throw new AssertionError(); }
    static byte[] payload(long generation) { return ByteBuffer.allocate(8).putLong(generation).array(); }
    static void expectFailure(Throwing fn) throws IOException {
        try { fn.run(); throw new AssertionError("failure path returned success"); }
        catch(IOException expected) {}
    }
    interface Throwing { void run() throws IOException; }
    public static void main(String[] args) throws Exception {
        Path dir=Files.createTempDirectory("aether-m6-test-");
        try {
            byte[] realm=new byte[32], profile=new byte[32];
            UUID slot=UUID.randomUUID();
            SecretKey key=new SecretKeySpec(new byte[32],"HmacSHA256");
            Witness reopen=(n,v)->Arrays.equals(v,payload(n));
            Pair pair=new Pair(dir,new Binding(slot,realm,profile),key,reopen);
            pair.publish(1,payload(1),NONE); pair.publish(2,payload(2),NONE);
            demand(pair.newest().get().generation()==2);

            // Simulated interruption during newest write, after prior generation verified.
            Files.write(pair.slot(1),new byte[]{1,2,3},StandardOpenOption.TRUNCATE_EXISTING);
            demand(pair.newest().get().generation()==1);
            for(String stage:Arrays.asList("before-force","before-move")) {
                expectFailure(()->pair.publish(2,payload(2),at->{if(at.equals(stage))throw new IOException(stage);}));
                demand(pair.newest().get().generation()==1);
            }
            expectFailure(()->pair.publish(2,payload(2),at->{
                if(at.equals("before-reread"))
                    Files.write(pair.slot(1),new byte[]{0},StandardOpenOption.TRUNCATE_EXISTING);
            }));
            demand(pair.newest().get().generation()==1);
            expectFailure(()->pair.publish(2,payload(3),NONE)); // native-shaped verifier refusal
            demand(pair.newest().get().generation()==1);
            pair.publish(2,payload(2),NONE);
            byte[] wrongRealm=new byte[32]; wrongRealm[0]=1;
            Pair wrong=new Pair(dir,new Binding(slot,wrongRealm,profile),key,reopen);
            demand(wrong.newest().isPresent() == false);
            expectFailure(()->wrong.publish(3,payload(3),NONE));
            byte[] wrongProfile=new byte[32]; wrongProfile[0]=1;
            demand(new Pair(dir,new Binding(slot,realm,wrongProfile),key,reopen).newest().isPresent() == false);
            UUID other=UUID.randomUUID();
            Pair swapped=new Pair(dir,new Binding(other,realm,profile),key,reopen);
            Files.copy(pair.slot(1),swapped.slot(1));
            demand(swapped.newest().isPresent() == false);
            byte[] wrongKey=new byte[32]; wrongKey[0]=1;
            demand(new Pair(dir,new Binding(slot,realm,profile),new SecretKeySpec(wrongKey,"HmacSHA256"),
                    reopen).newest().isPresent() == false);

            demand(pair.newest().get().generation()==2);
            Pair refusal=new Pair(dir,new Binding(slot,realm,profile),key,
                    (n,v)->n==1 && reopen.reopens(n,v));
            demand(refusal.newest().get().generation()==1);
            demand(Arrays.equals(refusal.newest().get().copyBytes(),payload(1)));
            System.out.println("PASS A/B forced file + atomic move + exact reread; torn newest / failed force, move, reread / wrong binding, key and reopen preserve previous");
        } finally {
            try(Stream<Path> list=Files.list(dir)) {
                for(Iterator<Path> it=list.iterator();it.hasNext();) Files.delete(it.next());
            }
            Files.delete(dir);
        }
    }
}
