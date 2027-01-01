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
    public static void main(String[] args) throws Exception {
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
