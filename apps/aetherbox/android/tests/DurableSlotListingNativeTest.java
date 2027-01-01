// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.*;
import java.nio.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.TimeUnit;
import javax.crypto.*;
import static com.shamelessabyss.aetherbox.DurableCheckpointPair.*;

/** JVM integration probe using the actual app pair and the feature-only Rust decoder. */
final class DurableSlotListingNativeTest {
    private static final UUID SLOT=UUID.fromString("3d642809-12fd-4c7a-a9e4-002c11d210c0");
    private static final byte[] PROFILE="ABX-V020-ALS-001".getBytes(StandardCharsets.US_ASCII);
    private static final String TEST=
        "journal::local_segment::closed_file_fixture::authenticated_slot_listing_witness";

    private record Listing(UUID slot,long generation,long tick) {}
    private static void demand(boolean ok) { if(!ok) throw new AssertionError(); }
    private static byte[] readFixture(Path path) throws IOException {
        try(InputStream in=Files.newInputStream(path,LinkOption.NOFOLLOW_LINKS)) {
            byte[] bytes=in.readNBytes(MAX+1);
            if(bytes.length<48 || bytes.length>MAX) throw new IOException("fixture size");
            return bytes;
        }
    }

    private static Optional<Listing> preview(Path binary,Path dir,long gen,byte[] payload)
            throws IOException {
        if(gen!=0 && gen!=1 || payload.length<48 || payload.length>MAX)
            return Optional.empty();
        long tick=gen==0?4099:4102;
        Path in=Files.createTempFile(dir,".listing-",".in");
        Path out=null;
        Process child=null;
        try {
            out=Files.createTempFile(dir,".listing-",".out");
            byte[] binding=ByteBuffer.allocate(32).putLong(SLOT.getMostSignificantBits())
                    .putLong(SLOT.getLeastSignificantBits()).put(PROFILE).array();
            try(OutputStream bytes=Files.newOutputStream(in)) {
                bytes.write(binding); bytes.write(payload);
            }
            ProcessBuilder proc=new ProcessBuilder(binary.toString(),"--exact",TEST,"--ignored","--nocapture");
            proc.environment().put("AETHER_M6_LIST_GENERATION",Long.toString(gen));
            proc.redirectInput(in.toFile()).redirectOutput(out.toFile())
                    .redirectError(ProcessBuilder.Redirect.DISCARD);
            child=proc.start();
            if(!child.waitFor(30,TimeUnit.SECONDS) || child.exitValue()!=0 || Files.size(out)>8192)
                return Optional.empty();
            String token="AETHER_M6_LISTED_"+gen+"_"+tick;
            return Files.readString(out).lines().anyMatch(token::equals)
                    ? Optional.of(new Listing(SLOT,gen,tick)) : Optional.empty();
        } catch(InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new IOException("listing interrupted",interrupted);
        } finally {
            if(child!=null && child.isAlive())child.destroyForcibly();
            Files.deleteIfExists(in);
            if(out!=null)Files.deleteIfExists(out);
        }
    }

    private static void writeAuthenticated(Pair pair, byte[] body) throws IOException {
        byte[] head=pair.header(1,body.length);
        try(OutputStream out=Files.newOutputStream(pair.slot(1))) {
            out.write(head); out.write(body); out.write(pair.tag(head,body));
        }
    }

    public static void main(String[] args) throws Exception {
        if(args.length!=2)throw new IllegalArgumentException("RUST_LIB_TEST FIXTURE_DIRECTORY");
        Path binary=Path.of(args[0]).toRealPath();
        if(!Files.isRegularFile(binary)||!Files.isExecutable(binary))throw new IOException("test binary");
        Path fixture=Path.of(args[1]), dir=Files.createTempDirectory("aether-m6-list-");
        try {
            byte[] zero=readFixture(fixture.resolve("generation0.als"));
            byte[] one=readFixture(fixture.resolve("generation1.als"));
            byte[] realm=ByteBuffer.allocate(32).putLong(4507).putShort((short)128)
                    .put((byte)3).put((byte)2).array(); // trusted test BoxWorld/V020 binding
            Binding binding=new Binding(SLOT,realm,Arrays.copyOf(PROFILE,32));
            KeyGenerator kg=KeyGenerator.getInstance("HmacSHA256");
            kg.init(256);
            SecretKey key=kg.generateKey();

            // Seed only independently exported, pinned test fixtures. Never
            // call a native witness before the pair has authenticated a read.
            Pair seed=new Pair(dir,binding,key,(gen,body)->
                    gen==0 && Arrays.equals(body,zero) || gen==1 && Arrays.equals(body,one));
            seed.publish(0,zero); seed.publish(1,one);
            Map<Long,Listing> accepted=new HashMap<>();
            List<Long> attempts=new ArrayList<>();
            Pair reader=new Pair(dir,binding,key,(gen,body)->{
                attempts.add(gen);
                Optional<Listing> result=preview(binary,dir,gen,body);
                result.ifPresent(listing->accepted.put(gen,listing));
                return result.isPresent();
            });

            demand(reader.newest().orElseThrow().generation()==1);
            demand(new Listing(SLOT,1,4102).equals(accepted.get(1L)));

            // Authentic storage binding, but unrelated native history.
            // Both input frames stay intact; native must refuse the selected scope.
            writeAuthenticated(seed,zero);
            accepted.clear();
            demand(reader.newest().orElseThrow().generation()==0);
            demand(new Listing(SLOT,0,4099).equals(accepted.get(0L)));
            demand(!accepted.containsKey(1L));

            writeAuthenticated(seed,one);
            byte[] damaged=Files.readAllBytes(seed.slot(1));
            damaged[damaged.length-1]^=1;
            Files.write(seed.slot(1),damaged);
            accepted.clear();
            attempts.clear();
            demand(reader.newest().orElseThrow().generation()==0);
            demand(accepted.keySet().equals(Set.of(0L)));
            demand(attempts.equals(List.of(0L)));
            System.out.println("PASS app pair / detached Rust listing 4102; wrong native history and unauthenticated newest fall back to 4099");
        } finally {
            try(var paths=Files.list(dir)){
                for(Path path:paths.toList())Files.delete(path);
            }
            Files.delete(dir);
        }
    }
}
