// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.*;
import java.nio.*;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import javax.crypto.*;

/**
 * Optional A/B storage primitive. No live app entry points or key provider.
 * Call only with an app-owned private directory and caller-authenticated binding.
 * Witness must validate against the same trusted scope with no live-owner mutation;
 * false refuses the individual slot, IOException aborts the operation.
 * File sync and atomic rename do not assert directory durability on Android.
 */
final class DurableCheckpointPair {
    static final int MAX = 8 * 1024 * 1024, TAG = 32, HEAD = 4 + 16 + 32 + 32 + 8 + 4;
    static final int MAGIC = 0x41425431; // private experimental frame, not a shelf or portable format
    static final class Binding {
        private final UUID slot;
        private final byte[] realm, profile;
        Binding(UUID slot, byte[] realm, byte[] profile) {
            this.slot=Objects.requireNonNull(slot);
            if(realm.length!=32 || profile.length!=32) throw new IllegalArgumentException("binding");
            this.realm=realm.clone();
            this.profile=profile.clone();
        }
    }
    static final class Verified {
        private final int side;
        private final long generation;
        private final byte[] bytes;
        private Verified(int side, long generation, byte[] bytes) {
            this.side=side; this.generation=generation; this.bytes=bytes;
        }
        long generation() { return generation; }
        byte[] copyBytes() { return bytes.clone(); }
    }
    interface Witness { boolean reopens(long generation, byte[] bytes) throws IOException; }
    interface Fault { void at(String stage) throws IOException; }
    static final Fault NONE = _stage -> {};
    private static final Object LOCK=new Object();
    static final class Pair {
        private final Path dir;
        private final Binding bind;
        private final SecretKey key;
        private final Witness witness;
        Pair(Path directory, Binding bind, SecretKey key, Witness witness) throws IOException {
            if(!Files.isDirectory(directory, LinkOption.NOFOLLOW_LINKS)) throw new IOException("not private directory");
            this.dir = directory.toRealPath(); this.bind = Objects.requireNonNull(bind); this.key = Objects.requireNonNull(key);
            this.witness = Objects.requireNonNull(witness);
        }
        Path slot(int side) { return dir.resolve(bind.slot.toString() + (side == 0 ? ".a" : ".b")); }
        byte[] header(long gen, int len) {
            return ByteBuffer.allocate(HEAD).putInt(MAGIC).putLong(bind.slot.getMostSignificantBits())
                    .putLong(bind.slot.getLeastSignificantBits()).put(bind.realm).put(bind.profile)
                    .putLong(gen).putInt(len).array();
        }
        byte[] tag(byte[] header, byte[] bytes) throws IOException {
            try {
                Mac mac=Mac.getInstance("HmacSHA256"); mac.init(key); mac.update(header); return mac.doFinal(bytes);
            } catch (GeneralSecurityException ex) { throw new IOException("authentication unavailable",ex); }
        }
        private Optional<Verified> verify(int side) throws IOException {
            Path p=slot(side);
            if (!Files.exists(p,LinkOption.NOFOLLOW_LINKS)) return Optional.empty();
            if (!Files.isRegularFile(p,LinkOption.NOFOLLOW_LINKS)) return Optional.empty();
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
        Optional<Verified> newest() throws IOException {
            synchronized(LOCK) { return newestLocked(); }
        }
        private Optional<Verified> newestLocked() throws IOException {
            Optional<Verified> a=verify(0), b=verify(1);
            if(!a.isPresent()) return b;
            if(!b.isPresent()) return a;
            Verified x=a.get(), y=b.get();
            if(x.generation()==y.generation() && !Arrays.equals(x.bytes,y.bytes))
                throw new IOException("ambiguous checkpoint generation");
            return x.generation()>=y.generation()?a:b;
        }
        // Serializes same-process operations; callers must exclude cross-process writers.
        void publish(long generation, byte[] input) throws IOException { publish(generation,input,NONE); }
        void publish(long generation, byte[] input, Fault fault) throws IOException {
            synchronized(LOCK) { publishLocked(generation,input,fault); }
        }
        private void publishLocked(long generation, byte[] input, Fault fault) throws IOException {
            if(input==null || input.length==0 || input.length>MAX || generation<0)
                throw new IOException("invalid candidate");
            byte[] body=input.clone();
            Optional<Verified> current=newestLocked();
            if(!current.isPresent() && (Files.exists(slot(0),LinkOption.NOFOLLOW_LINKS)
                    || Files.exists(slot(1),LinkOption.NOFOLLOW_LINKS))) throw new IOException("no valid existing generation");
            if (current.isPresent() && generation<=current.get().generation())
                throw new IOException("generation not advanced");
            if (!witness.reopens(generation,body.clone())) throw new IOException("reopen refused");
            int target=current.map(v->1-v.side).orElse(0);
            if (Files.exists(slot(target),LinkOption.NOFOLLOW_LINKS)
                    && !Files.isRegularFile(slot(target),LinkOption.NOFOLLOW_LINKS))
                throw new IOException("inactive slot is not a regular file");
            Path tmp=Files.createTempFile(dir,"."+bind.slot+"-",".pending");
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
                if(returned.generation()!=generation || !Arrays.equals(body,returned.bytes))
                    throw new IOException("published bytes changed");
            } finally { Files.deleteIfExists(tmp); }
        }
        static void write(FileChannel c, byte[] bytes) throws IOException {
            ByteBuffer b=ByteBuffer.wrap(bytes);
            while(b.hasRemaining()) if(c.write(b)<=0) throw new IOException("short write");
        }
    }

}
