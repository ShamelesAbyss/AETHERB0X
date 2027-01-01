// SPDX-License-Identifier: Apache-2.0
// Standalone JDK 21 fault-injection probe, never linked into the Android app.
import java.io.*;
import java.nio.*;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import javax.crypto.*;
import javax.crypto.spec.SecretKeySpec;

public final class DurableCheckpointPairProbe {
    static final int MAX = 8 * 1024 * 1024, TAG = 32, HEAD = 4 + 16 + 32 + 32 + 8 + 4;
    static final int MAGIC = 0x41425431; // test-only, not an app format
    record Binding(UUID slot, byte[] realm, byte[] profile) {
        Binding {
            Objects.requireNonNull(slot);
            if(realm.length != 32 || profile.length != 32) throw new IllegalArgumentException();
            realm = realm.clone(); profile = profile.clone();
        }
        public byte[] realm() { return realm.clone(); }
        public byte[] profile() { return profile.clone(); }
    }
    record Verified(int side, long generation, byte[] bytes) {}
    interface Witness { boolean reopens(long generation, byte[] bytes) throws IOException; }
    interface Fault { void at(String stage) throws IOException; }
    static final Fault NONE = _stage -> {};
    static final class Pair {
        private final Path dir;
        private final Binding bind;
        private final SecretKey key;
        private final Witness witness;
        Pair(Path directory, Binding bind, SecretKey key, Witness witness) throws IOException {
            if(!Files.isDirectory(directory, LinkOption.NOFOLLOW_LINKS)) throw new IOException("not private directory");
            this.dir = directory.toRealPath(); this.bind = bind; this.key = Objects.requireNonNull(key);
            this.witness = Objects.requireNonNull(witness);
        }
        Path slot(int side) { return dir.resolve(bind.slot().toString() + (side == 0 ? ".a" : ".b")); }
        byte[] header(long gen, int len) {
            return ByteBuffer.allocate(HEAD).putInt(MAGIC).putLong(bind.slot().getMostSignificantBits())
                    .putLong(bind.slot().getLeastSignificantBits()).put(bind.realm()).put(bind.profile())
                    .putLong(gen).putInt(len).array();
        }
        byte[] tag(byte[] header, byte[] bytes) throws IOException {
            try {
                Mac mac=Mac.getInstance("HmacSHA256"); mac.init(key); mac.update(header); return mac.doFinal(bytes);
            } catch (GeneralSecurityException ex) { throw new IOException("authentication unavailable",ex); }
        }
        Optional<Verified> verify(int side) throws IOException {
            Path p=slot(side);
            if (!Files.exists(p,LinkOption.NOFOLLOW_LINKS)) return Optional.empty();
            if (!Files.isRegularFile(p,LinkOption.NOFOLLOW_LINKS)) throw new IOException("not regular");
            try(FileChannel ch=FileChannel.open(p,StandardOpenOption.READ,LinkOption.NOFOLLOW_LINKS);
                    DataInputStream in=new DataInputStream(java.nio.channels.Channels.newInputStream(ch))) {
                long size=ch.size();
                if(size <= HEAD+TAG || size > (long)HEAD+MAX+TAG) return Optional.empty();
                byte[] head=new byte[HEAD]; in.readFully(head);
                ByteBuffer meta=ByteBuffer.wrap(head);
                long gen=meta.getLong(HEAD-12); int len=meta.getInt(HEAD-4);
                if(gen<0 || len<=0 || len>MAX || size != (long)HEAD+len+TAG
                        || !MessageDigest.isEqual(head,header(gen,len))) return Optional.empty();
                byte[] body=new byte[len]; in.readFully(body);
                byte[] expected=new byte[TAG]; in.readFully(expected);
                if(in.read()!=-1 || !MessageDigest.isEqual(expected,tag(head,body))
                        || !witness.reopens(gen,body.clone())) return Optional.empty();
                return Optional.of(new Verified(side,gen,body));
            } catch(EOFException torn) { return Optional.empty(); }
        }
        synchronized Optional<Verified> newest() throws IOException {
            Optional<Verified> a=verify(0), b=verify(1);
            if(a.isEmpty()) return b;
            if(b.isEmpty()) return a;
            Verified x=a.get(), y=b.get();
            if(x.generation()==y.generation() && !Arrays.equals(x.bytes(),y.bytes()))
                throw new IOException("ambiguous checkpoint generation");
            return x.generation()>=y.generation()?a:b;
        }
        // One caller-owned serialized store per binding; no cross-process locking is claimed.
        synchronized void publish(long generation, byte[] input, Fault fault) throws IOException {
            if(input==null || input.length==0 || input.length>MAX || generation<0)
                throw new IOException("invalid candidate");
            byte[] body=input.clone();
            Optional<Verified> current=newest();
            if(current.isEmpty() && (Files.exists(slot(0),LinkOption.NOFOLLOW_LINKS)
                    || Files.exists(slot(1),LinkOption.NOFOLLOW_LINKS))) throw new IOException("no valid existing generation");
            if (current.isPresent() && generation<=current.get().generation())
                throw new IOException("generation not advanced");
            if (!witness.reopens(generation,body.clone())) throw new IOException("reopen refused");
            int target=current.map(v->1-v.side()).orElse(0);
            Path tmp=Files.createTempFile(dir,"."+bind.slot()+"-",".pending");
            try {
                byte[] head=header(generation,body.length);
                try(FileChannel out=FileChannel.open(tmp,StandardOpenOption.WRITE,LinkOption.NOFOLLOW_LINKS)) {
                    write(out,head); write(out,body); write(out,tag(head,body));
                    fault.at("before-force");
                    out.force(true);
                }
                fault.at("before-move");
                Files.move(tmp,slot(target),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
                fault.at("before-reread");
                Verified returned=verify(target).orElseThrow(()->new IOException("published candidate invalid"));
                if(returned.generation()!=generation || !Arrays.equals(body,returned.bytes()))
                    throw new IOException("published bytes changed");
            } finally { Files.deleteIfExists(tmp); }
        }
        static void write(FileChannel c, byte[] bytes) throws IOException {
            ByteBuffer b=ByteBuffer.wrap(bytes);
            while(b.hasRemaining()) if(c.write(b)<=0) throw new IOException("short write");
        }
    }

    static void demand(boolean ok) { if(!ok) throw new AssertionError(); }
    static byte[] payload(long generation) { return ByteBuffer.allocate(8).putLong(generation).array(); }
    static void expectFailure(Throwing fn) throws IOException {
        try { fn.run(); throw new AssertionError("failure path returned success"); }
        catch(IOException expected) {}
    }
    interface Throwing { void run() throws IOException; }
    static final String NATIVE_TEST =
            "journal::local_segment::closed_file_fixture::native_als_checkpoint_witness";
    static boolean nativeReopen(Path binary, Path scratch, long generation, byte[] body) throws IOException {
        if ((generation != 0 && generation != 1) || body.length <= 0 || body.length > MAX)
            return false;
        Path in=Files.createTempFile(scratch,".native-",".in");
        Path out=null;
        Process child=null;
        try {
            out=Files.createTempFile(scratch,".native-",".out");
            Files.write(in,body,StandardOpenOption.TRUNCATE_EXISTING);
            ProcessBuilder pb=new ProcessBuilder(binary.toString(),"--exact",NATIVE_TEST,"--ignored","--nocapture");
            pb.environment().remove("AETHER_M6_WITNESS_EXPORT");
            pb.environment().put("AETHER_M6_NATIVE_WITNESS",Long.toString(generation));
            pb.redirectInput(in.toFile()).redirectOutput(out.toFile())
                    .redirectError(ProcessBuilder.Redirect.DISCARD);
            child=pb.start();
            if(!child.waitFor(30,java.util.concurrent.TimeUnit.SECONDS) || child.exitValue()!=0)
                return false;
            if(Files.size(out)>8192)return false;
            String marker="AETHER_M6_NATIVE_ACCEPTED_"+generation;
            return Files.readString(out).lines().anyMatch(marker::equals);
        } catch(InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return false;
        } finally {
            if(child!=null&&child.isAlive())child.destroyForcibly();
            Files.deleteIfExists(in);
            if(out!=null)Files.deleteIfExists(out);
        }
    }

    // Existing ALS CRC is incidental framing, not authenticity. Mutating it
    // here lets native reject bad command evidence behind a valid JVM MAC.
    static void fixNativeCrc(byte[] bytes) {
        java.util.zip.CRC32 crc=new java.util.zip.CRC32();
        crc.update(bytes,0,bytes.length-4);
        ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
                .putInt(bytes.length-4,(int)crc.getValue());
    }
    static byte[] nativeInput(Path path) throws IOException {
        try(InputStream in=Files.newInputStream(path,LinkOption.NOFOLLOW_LINKS)) {
            byte[] data=in.readNBytes(MAX+1);
            if(data.length<48 || data.length>MAX)throw new IOException("native fixture bounds");
            return data;
        }
    }
    static void nativePair(Path binaryArg, Path exported) throws Exception {
        Path binary=binaryArg.toRealPath();
        if(!Files.isRegularFile(binary)||!Files.isExecutable(binary))throw new IOException("test binary unavailable");
        byte[] zero=nativeInput(exported.resolve("generation0.als"));
        byte[] one=nativeInput(exported.resolve("generation1.als"));
        Path dir=Files.createTempDirectory("aether-m6-native-test-");
        try {
            byte[] realm=new byte[32], profile=new byte[32];
            realm[0]=7; profile[0]=2;
            // Ephemeral test-run key never leaves this JVM or enters the fixture.
            KeyGenerator generator=KeyGenerator.getInstance("HmacSHA256");
            generator.init(256);
            SecretKey ephemeral=generator.generateKey();
            Pair p=new Pair(dir,new Binding(UUID.randomUUID(),realm,profile),ephemeral,
                    (gen,body)->nativeReopen(binary,dir,gen,body));

            byte[] badActor=zero.clone();
            ByteBuffer als=ByteBuffer.wrap(badActor).order(ByteOrder.LITTLE_ENDIAN);
            int actorIdAt=43+als.getInt(35)+32+1; // first fixed ALS1 row is actual Spawn receipt
            if(actorIdAt<43 || actorIdAt+8L>badActor.length-4
                    || badActor[3]!='1' || badActor[actorIdAt-1]!=2)
                throw new IOException("native Spawn receipt absent");
            als.putLong(actorIdAt,Math.addExact(als.getLong(actorIdAt),1));
            fixNativeCrc(badActor);
            expectFailure(()->p.publish(0,badActor,NONE));
            demand(p.newest().isEmpty());
            p.publish(0,zero,NONE);
            p.publish(1,one,NONE);
            demand(Arrays.equals(p.newest().orElseThrow().bytes(),one));

            byte[] wrongPreset=one.clone();
            wrongPreset[14]=1; // Archipelago disagrees with the trusted native BoxWorld descriptor
            fixNativeCrc(wrongPreset);
            byte[] header=p.header(1,wrongPreset.length);
            try(OutputStream out=Files.newOutputStream(p.slot(1),StandardOpenOption.TRUNCATE_EXISTING)) {
                out.write(header); out.write(wrongPreset); out.write(p.tag(header,wrongPreset));
            }
            demand(p.verify(1).isEmpty()); // valid HMAC, native witness refuses
            demand(Arrays.equals(p.newest().orElseThrow().bytes(),zero));

            p.publish(1,one,NONE);
            Files.write(p.slot(1),new byte[]{1,2,3},StandardOpenOption.TRUNCATE_EXISTING);
            demand(Arrays.equals(p.newest().orElseThrow().bytes(),zero));
            System.out.println("PASS native 4099/4102 witness; exact A/B publish, authentic native refusal, and torn-newest fallback");
        } finally {
            try(var list=Files.list(dir)) { for(Path p:list.toList())Files.delete(p); }
            Files.delete(dir);
        }
    }

    public static void main(String[] args) throws Exception {
        if(args.length==3 && args[0].equals("--native")){
            nativePair(Path.of(args[1]),Path.of(args[2]));
            return;
        }
        if(args.length!=0)throw new IllegalArgumentException("usage: [--native RUST_LIB_TEST FIXTURE_DIRECTORY]");
        Path dir=Files.createTempDirectory("aether-m6-test-");
        try {
            byte[] realm=new byte[32], profile=new byte[32];
            UUID slot=UUID.randomUUID();
            SecretKey key=new SecretKeySpec(new byte[32],"HmacSHA256");
            Witness reopen=(n,v)->Arrays.equals(v,payload(n));
            Pair pair=new Pair(dir,new Binding(slot,realm,profile),key,reopen);
            pair.publish(1,payload(1),NONE); pair.publish(2,payload(2),NONE);
            demand(pair.newest().orElseThrow().generation()==2);
            demand(pair.verify(0).orElseThrow().generation()==1);
            // Simulated interruption during newest write, after prior generation verified.
            Files.write(pair.slot(1),new byte[]{1,2,3},StandardOpenOption.TRUNCATE_EXISTING);
            demand(pair.newest().orElseThrow().generation()==1);
            for(String stage:List.of("before-force","before-move")) {
                expectFailure(()->pair.publish(2,payload(2),at->{if(at.equals(stage))throw new IOException(stage);}));
                demand(pair.newest().orElseThrow().generation()==1);
            }
            expectFailure(()->pair.publish(2,payload(2),at->{
                if(at.equals("before-reread"))
                    Files.write(pair.slot(1),new byte[]{0},StandardOpenOption.TRUNCATE_EXISTING);
            }));
            demand(pair.newest().orElseThrow().generation()==1);
            expectFailure(()->pair.publish(2,payload(3),NONE)); // native-shaped verifier refusal
            demand(pair.newest().orElseThrow().generation()==1);
            pair.publish(2,payload(2),NONE);
            byte[] wrongRealm=new byte[32]; wrongRealm[0]=1;
            Pair wrong=new Pair(dir,new Binding(slot,wrongRealm,profile),key,reopen);
            demand(wrong.newest().isEmpty());
            expectFailure(()->wrong.publish(3,payload(3),NONE));
            byte[] wrongProfile=new byte[32]; wrongProfile[0]=1;
            demand(new Pair(dir,new Binding(slot,realm,wrongProfile),key,reopen).newest().isEmpty());
            UUID other=UUID.randomUUID();
            Pair swapped=new Pair(dir,new Binding(other,realm,profile),key,reopen);
            Files.copy(pair.slot(1),swapped.slot(1));
            demand(swapped.newest().isEmpty());
            byte[] wrongKey=new byte[32]; wrongKey[0]=1;
            demand(new Pair(dir,new Binding(slot,realm,profile),new SecretKeySpec(wrongKey,"HmacSHA256"),
                    reopen).newest().isEmpty());
            demand(pair.verify(0).orElseThrow().generation()==1);
            demand(pair.newest().orElseThrow().generation()==2);
            System.out.println("PASS A/B forced file + atomic move + exact reread; torn newest / failed force, move, reread / wrong binding, key and reopen preserve previous");
        } finally {
            try(var list=Files.list(dir)) {
                for(Path p:list.toList()) Files.delete(p);
            }
            Files.delete(dir);
        }
    }
}
