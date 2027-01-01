// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.TreeSet;
import java.util.UUID;
import java.util.zip.CRC32;
import javax.crypto.Mac;
import javax.crypto.SecretKey;

/**
 * Explicit local-only worlds. Each slot has two independently usable sides.
 * An immutable base is installed first. The signed tail is the commit record.
 * Never consult the portable shelf or its disposable caches from this class.
 * All operations run on the storage worker.
 */
final class RollingShelf {
    private static final Object LOCK=new Object();
    static final int MAX_BASE=32*1024*1024, MAX_TAIL=65528;
    private static final int MAGIC=0x41525231, TAG=32, HEAD=4+36+1+8+4+32+4;
    private final File root;
    private final KeySource source;
    interface KeySource { SecretKey get(boolean create) throws IOException,GeneralSecurityException; }
    interface Fault { void at(String point) throws IOException; }

    RollingShelf(File noBackup,KeySource source) throws IOException {
        if(noBackup==null||Files.isSymbolicLink(noBackup.toPath()))throw new IOException("Private storage unavailable");
        this.root=LocalCheckpointStore.child(noBackup.getCanonicalFile(),"aetherbox-private-worlds-v1");
        this.source=source;
        if(!root.isDirectory()&&!root.mkdir()&&!root.isDirectory())throw new IOException("Cannot open private worlds");
    }

    private File file(String id,int side,String extension) throws IOException {
        if(!WorldSlots.validUuid(id)||side<0||side>1)throw new IOException("Invalid private slot");
        return LocalCheckpointStore.child(root,id+"."+side+"."+extension);
    }
    private TreeSet<String> names() throws IOException {
        String[] all=root.list();
        if(all==null)throw new IOException("Private worlds unavailable");
        TreeSet<String> ids=new TreeSet<>();
        for(String name:all){
            if(!name.endsWith(".0.arr")&&!name.endsWith(".1.arr"))continue;
            String id=name.substring(0,name.length()-6);
            if(WorldSlots.validUuid(id))ids.add(id);
        }
        return ids;
    }
    private SecretKey key(boolean create) throws IOException {
        try{
            SecretKey key=source.get(create);
            if(key==null)throw new IOException("Local key unavailable");
            return key;
        }catch(GeneralSecurityException unavailable){throw new IOException("Local key unavailable",unavailable);}
    }
    private static MessageDigest hash() throws IOException {
        try{return MessageDigest.getInstance("SHA-256");}
        catch(GeneralSecurityException e){throw new IOException(e);}
    }
    private static byte[] tag(SecretKey key,byte[] record) throws IOException {
        try{
            Mac mac=Mac.getInstance("HmacSHA256");
            mac.init(key);
            mac.update(record,0,record.length-TAG);
            return mac.doFinal();
        }catch(GeneralSecurityException e){throw new IOException(e);}
    }
    private static byte[] bounded(File file,int low,int high) throws IOException {
        long length=file.length();
        if(!file.isFile()||length<low||length>high)throw new IOException("Private file size");
        byte[] bytes=new byte[(int)length];
        try(DataInputStream in=new DataInputStream(new FileInputStream(file))){
            in.readFully(bytes);
            if(in.read()!=-1)throw new IOException("Private file changed");
        }
        return bytes;
    }

    private static boolean crc(byte[] bytes){
        CRC32 crc=new CRC32();crc.update(bytes,0,bytes.length-4);
        return (int)crc.getValue()==ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).getInt(bytes.length-4);
    }

    // This transport preflight catches a mixed capture before signing it.
    // The native decoder still validates the complete world and action tail.
    private static boolean paired(byte[] base,byte[] tail){
        ByteBuffer b=ByteBuffer.wrap(base).order(ByteOrder.LITTLE_ENDIAN);
        ByteBuffer t=ByteBuffer.wrap(tail).order(ByteOrder.LITTLE_ENDIAN);
        return b.getInt(4)==32&&b.getInt(8)==0x31424641&&b.getLong(12)==t.getLong(4)
                &&b.getInt(20)==t.getInt(12)&&b.getLong(24)==t.getLong(tail.length-16)
                &&b.getLong(32)==t.getLong(tail.length-24)
                &&b.getInt(base.length-4)==t.getInt(tail.length-8)&&crc(base);
    }

    private static boolean sameAnchor(byte[] a,byte[] b){
        ByteBuffer x=ByteBuffer.wrap(a),y=ByteBuffer.wrap(b);
        return x.getLong(4)==y.getLong(4)&&x.getInt(12)==y.getInt(12)
                &&x.getLong(a.length-16)==y.getLong(b.length-16)
                &&x.getInt(a.length-8)==y.getInt(b.length-8);
    }

    private static final class Record {
        final int side,length;
        final long sequence,generation,tick;
        final byte[] digest,tail,tag;
        Record(int side,long sequence,int length,byte[] digest,byte[] tail,byte[] tag) throws IOException {
            this.side=side;this.sequence=sequence;this.length=length;
            this.digest=digest;this.tail=tail;this.tag=tag;
            if(sequence<1||length<44||length>MAX_BASE||tail.length<52||tail.length>MAX_TAIL
                    ||ByteBuffer.wrap(tail).getInt()!=0x41465431||!crc(tail))throw new IOException("Bad private record");
            ByteBuffer b=ByteBuffer.wrap(tail).order(ByteOrder.LITTLE_ENDIAN);
            generation=b.getLong(tail.length-24);
            long base=b.getLong(tail.length-16),elapsed=b.getLong(16);
            if(base<0||elapsed<0||elapsed>32||generation<1||elapsed>Long.MAX_VALUE-base
                    ||b.getInt(24)<0||b.getInt(24)>256)throw new IOException("Bad clock");
            tick=base+elapsed;
        }
    }
    static final class Cursor {
        final String id;
        final int side;
        final long sequence,generation,tick;
        final boolean recovered;
        private final byte[][] receipts;
        Cursor(String id,Record chosen,Record[] records,boolean recovered){
            this.id=id;side=chosen.side;sequence=chosen.sequence;generation=chosen.generation;
            tick=chosen.tick;this.recovered=recovered;
            receipts=new byte[][]{receipt(records[0]),receipt(records[1])};
        }
        private static byte[] receipt(Record r){return r==null?null:r.tag;}
        private boolean unchanged(Record[] records){
            return Arrays.equals(receipts[0],receipt(records[0]))&&Arrays.equals(receipts[1],receipt(records[1]));
        }
    }
    static final class Loaded {
        final Cursor cursor;
        final byte[] base,tail;
        Loaded(Cursor cursor,byte[] base,byte[] tail){this.cursor=cursor;this.base=base;this.tail=tail;}
    }
    private Record record(String id,int side,SecretKey key) throws IOException {
        File path=file(id,side,"arr");
        if(!path.isFile())return null;
        try{
            byte[] bytes=bounded(path,HEAD+52+TAG,HEAD+MAX_TAIL+TAG);
            byte[] receipt=Arrays.copyOfRange(bytes,bytes.length-TAG,bytes.length);
            if(!MessageDigest.isEqual(tag(key,bytes),receipt))return null;
            ByteBuffer b=ByteBuffer.wrap(bytes);
            if(b.getInt()!=MAGIC)return null;
            byte[] owner=new byte[36];b.get(owner);
            if(!id.equals(new String(owner,StandardCharsets.US_ASCII))||b.get()!=side)return null;
            long sequence=b.getLong();
            int length=b.getInt();
            byte[] digest=new byte[32];b.get(digest);
            if(b.getInt()!=bytes.length-HEAD-TAG)return null;
            return new Record(side,sequence,length,digest,Arrays.copyOfRange(bytes,HEAD,bytes.length-TAG),receipt);
        }catch(EOFException truncated){return null;}
    }
    private Record[] records(String id,SecretKey key) throws IOException {
        Record[] records=new Record[2];
        for(int i=0;i<2;i++){
            File path=file(id,i,"arr");
            if(path.length()>=HEAD+52+TAG&&path.length()<=HEAD+MAX_TAIL+TAG)
                records[i]=record(id,i,key);
        }
        if(records[0]!=null&&records[1]!=null&&records[0].sequence==records[1].sequence)
            throw new IOException("Ambiguous private sequence");
        return records;
    }
    private static int newest(Record[] records){
        return records[0]==null||records[1]!=null&&records[1].sequence>records[0].sequence?1:0;
    }

    List<WorldSlots.Entry> list() throws IOException {
        synchronized(LOCK){
            List<WorldSlots.Entry> result=new ArrayList<>();
            TreeSet<String> names=names();
            if(names.isEmpty())return result;
            SecretKey key=key(false);
            for(String id:names){
                if(result.size()>=WorldSlots.MAX_SLOTS)break;
                String label="Private "+id.substring(0,8);
                try{
                    Record[] records=records(id,key);
                    Record r=records[newest(records)];
                    if(r!=null){
                        long seed=ByteBuffer.wrap(r.tail).order(ByteOrder.LITTLE_ENDIAN).getLong(4);
                        result.add(new WorldSlots.Entry(id,label+" · Seed "+Long.toUnsignedString(seed)+" · Tick "+r.tick,false));
                        continue;
                    }
                }catch(IOException unreadable){/* retain unrelated worlds */}
                result.add(new WorldSlots.Entry(id,label,true));
            }
            return result;
        }
    }

    /** Exclude an authenticated side that the native validator just declined. */
    Loaded open(String id,Cursor rejected) throws IOException {
        synchronized(LOCK){
            Record[] records=records(id,key(false));
            if(rejected!=null&&(!id.equals(rejected.id)||!rejected.unchanged(records)))
                throw new IOException("Private slot changed");
            int start=newest(records);
            for(int i=0;i<2;i++){
                Record r=records[start^i];
                if(r==null||rejected!=null&&r.side==rejected.side)continue;
                File path=file(id,r.side,"base");
                if(!path.isFile()||path.length()!=r.length)continue;
                byte[] body=bounded(path,r.length,r.length);
                if(!MessageDigest.isEqual(hash().digest(body),r.digest))continue;
                boolean recovery=i!=0||rejected!=null||file(id,r.side^1,"arr").exists()&&records[r.side^1]==null;
                return new Loaded(new Cursor(id,r,records,recovery),body,r.tail);
            }
            throw new IOException("No intact private version");
        }
    }

    private static boolean matches(File file,int length,byte[] digest) throws IOException {
        if(!file.isFile()||file.length()!=length)return false;
        MessageDigest sha=hash();
        try(FileInputStream in=new FileInputStream(file)){
            byte[] chunk=new byte[32768];
            for(int n;(n=in.read(chunk))!=-1;)sha.update(chunk,0,n);
        }
        return MessageDigest.isEqual(sha.digest(),digest);
    }

    // The temporary name is never a candidate. A process stopping on either
    // side of a rename leaves the previous active side untouched.
    private void install(File target,InputStream data,int length,byte[] digest,Fault fault,String kind)
            throws IOException {
        Path stage=Files.createTempFile(root.toPath(),".write-",".pending");
        try{
            try(FileOutputStream out=new FileOutputStream(stage.toFile())){
                byte[] buffer=new byte[32768];
                for(int left=length;left>0;){
                    int count=data.read(buffer,0,Math.min(left,buffer.length));
                    if(count<=0)throw new IOException("Short private write");
                    out.write(buffer,0,count);left-=count;
                }
                if(data.read()!=-1)throw new IOException("Extra private bytes");
                out.getFD().sync();
            }
            if(!matches(stage.toFile(),length,digest))throw new IOException("Private staging mismatch");
            fault.at(kind+"-staged");
            Files.move(stage,target.toPath(),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
            fault.at(kind+"-installed");
        }finally{Files.deleteIfExists(stage);}
    }

    Cursor publish(Cursor prior,byte[] base,byte[] tail) throws IOException {
        return publish(prior,base,tail,point->{});
    }
    Cursor publish(Cursor prior,byte[] base,byte[] tail,Fault fault) throws IOException {
        if(tail==null||tail.length<52||tail.length>MAX_TAIL||base==null&&prior==null
                ||base!=null&&(base.length<44||base.length>MAX_BASE||ByteBuffer.wrap(base).getInt()!=0x41465031
                ||!paired(base,tail)))
            throw new IOException("Invalid private capture");
        synchronized(LOCK){
            if(prior==null&&names().size()>=WorldSlots.MAX_SLOTS)throw new IOException("Private shelf full");
            String id=prior==null?UUID.randomUUID().toString():prior.id;
            SecretKey key=key(prior==null&&names().isEmpty());
            Record[] records=records(id,key);
            int side=prior==null?0:prior.side^1;
            Record current=records[side^1];
            if(prior==null){
                for(int i=0;i<2;i++)if(file(id,i,"arr").exists()||file(id,i,"base").exists())
                    throw new IOException("Private slot collision");
            }else if(current==null||!prior.unchanged(records)
                    ||!matches(file(id,current.side,"base"),current.length,current.digest)){
                throw new IOException("Previous private save changed");
            }
            Record last=records[newest(records)];
            long sequence=last==null?1:last.sequence+1;
            int length=base==null?current.length:base.length;
            byte[] digest=base==null?current.digest:hash().digest(base);
            Record next=new Record(side,sequence,length,digest,tail,null);
            if(current!=null&&(next.tick<current.tick||next.generation<current.generation
                    ||base==null&&(next.generation!=current.generation||!sameAnchor(tail,current.tail))
                    ||next.generation==current.generation&&!MessageDigest.isEqual(digest,current.digest)))
                throw new IOException("Inconsistent private capture");
            File target=file(id,side,"base");
            if(!matches(target,length,digest)){
                try(InputStream data=base==null?new FileInputStream(file(id,current.side,"base")):new ByteArrayInputStream(base)){
                    install(target,data,length,digest,fault,"base");
                }
            }
            byte[] bytes=ByteBuffer.allocate(HEAD+tail.length+TAG).putInt(MAGIC)
                    .put(id.getBytes(StandardCharsets.US_ASCII)).put((byte)side).putLong(sequence)
                    .putInt(length).put(digest).putInt(tail.length).put(tail).array();
            byte[] receipt=tag(key,bytes);
            System.arraycopy(receipt,0,bytes,bytes.length-TAG,TAG);
            install(file(id,side,"arr"),new ByteArrayInputStream(bytes),bytes.length,hash().digest(bytes),fault,"record");
            records[side]=record(id,side,key);
            if(records[side]==null||!MessageDigest.isEqual(receipt,records[side].tag)||!matches(target,length,digest))
                throw new IOException("Unverified private save");
            return new Cursor(id,records[side],records,false);
        }
    }
}
