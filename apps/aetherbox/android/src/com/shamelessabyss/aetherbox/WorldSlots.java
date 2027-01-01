// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.TreeSet;
import java.util.UUID;

/** Private slot inventory. Paths are generated locally and never supplied by an Intent. */
final class WorldSlots {
    static final int MAX_JOURNAL = 28 + 8192 * 32 + 4;
    static final int MAX_SLOTS = 32;
    static final String LEGACY = "legacy";
    static final String[] PRESETS = {"Continents", "Archipelago", "Ring", "Box World", "Wasteland", "Custom", "Watershed",
        "Shattered Seas", "Drowned Crown", "Wandering Continents", "River Kingdoms", "Rift Coast", "Emberlands", "Blank canvas"};
    private static final String SHELF = "aetherbox-realms";
    private static final String OLD = "aetherbox-world.abj1";
    private static final String SUFFIX = ".abj1";
    private static final Object PUBLICATION = new Object();
    private final File dir;

    WorldSlots(File dir) throws IOException {
        this.dir = dir.getCanonicalFile();
        if (!this.dir.isDirectory()) throw new IOException("Private files directory unavailable");
    }

    static boolean validUuid(String id) {
        if(id==null||id.length()!=36)return false;
        try {
            UUID parsed=UUID.fromString(id);
            return parsed.version()==4&&parsed.variant()==2&&parsed.toString().equals(id);
        }catch(IllegalArgumentException ignored){return false;}
    }

    enum CheckpointStatus { READY, RECOVERY, NEWER_FORMAT }

    // Cheap header/shape preflight only: the Rust journal decoder still owns
    // checksum, command versions/opcodes, replay authorization and world state.
    static CheckpointStatus checkpointStatus(byte[] head,long length) {
        if(head==null||head.length<28||length<32||length>MAX_JOURNAL||
                head[0]!='A'||head[1]!='B'||head[2]!='J')return CheckpointStatus.RECOVERY;
        final int version=head[3]&255;
        if(version=='A')return CheckpointStatus.NEWER_FORMAT;
        if(version=='8'||version=='9'||version=='F'){
            boolean frontier=version=='F';
            int side=(head[12]&255)|((head[13]&255)<<8);
            if(frontier && side!=64 && side!=96 && side!=128 && side!=256)return CheckpointStatus.RECOVERY;
            int rules=head[15]&255;
            if((head[14]&255)>=7&&(!frontier||(rules&32)==0))return CheckpointStatus.RECOVERY;
            if((head[14]&255)>=PRESETS.length||(frontier?(rules!=129&&rules!=193&&rules!=161&&rules!=225&&rules!=177&&rules!=241):rules!=1))return CheckpointStatus.RECOVERY;
            long count=0;
            for(int i=0;i<4;i++)count|=((long)head[24+i]&255)<<(8*i);
            final long extra=length-32-count*32;
            if(count>8192||(version=='9'&&count==0)||extra<0||extra%228!=0||extra/228>count)
                return CheckpointStatus.RECOVERY;
            return CheckpointStatus.READY;
        }
        if(version!='1'&&version!='2'&&version!='3'&&version!='4'&&version!='5'&&version!='6'&&version!='7')return CheckpointStatus.RECOVERY;
        if((head[14]&255)>=7||head[15]!=0)return CheckpointStatus.RECOVERY;
        long count=0;
        for(int i=0;i<4;i++)count|=((long)head[24+i]&255)<<(8*i);
        final long extra=length-32-count*32;
        if(count>8192||extra<0)return CheckpointStatus.RECOVERY;
        if((version=='1'&&extra!=0)||(version=='2'&&extra==0)||
                ((version=='3'||version=='4'||version=='5'||version=='6'||version=='7')&&count==0)||extra%228!=0||extra/228>count)
            return CheckpointStatus.RECOVERY;
        return CheckpointStatus.READY;
    }

    /** A bounded shell check for exact bytes just captured by the native
     * owner. Not an importer or an authority to accept external saves. */
    static boolean isPortableBackup(byte[] journal) {
        return checkpointStatus(journal,journal==null?0:journal.length)==CheckpointStatus.READY;
    }

    /** Avoid offering an obviously broken journal on the Continue button.
     * The native loader still owns command validation and transactional replay. */
    static boolean continueEligible(byte[] journal){
        if(!isPortableBackup(journal))return false;
        int end=journal.length-4;
        java.util.zip.CRC32 crc=new java.util.zip.CRC32();
        crc.update(journal,0,end);
        int stored=java.nio.ByteBuffer.wrap(journal).order(java.nio.ByteOrder.LITTLE_ENDIAN).getInt(end);
        return (int)crc.getValue()==stored;
    }

    static byte[] freezePortableBackup(byte[] journal) {
        return isPortableBackup(journal)?journal.clone():null;
    }

    interface BackupDestination { OutputStream open() throws IOException; }

    /** Do not report success until the chosen provider stream closes. */
    static void writePortableBackup(byte[] journal, BackupDestination destination) throws IOException {
        if(!isPortableBackup(journal))throw new IOException("Backup shape rejected");
        try(OutputStream out=destination.open()){
            if(out==null)throw new IOException("No document writer");
            out.write(journal);
        }
    }

    interface BackupSource { InputStream open() throws IOException; }

    /** Read at most one byte past the public envelope. Provider metadata is
     * not trusted; even a bounded document still needs native validation. */
    static byte[] readPortableBackup(BackupSource source) throws IOException {
        final byte[] buffer=new byte[MAX_JOURNAL+1];
        int size=0;
        try(InputStream in=source.open()){
            if(in==null)throw new IOException("No document reader");
            while(size<buffer.length){
                int available=buffer.length-size;
                int count=in.read(buffer,size,available);
                if(count==-1)break;
                if(count<=0||count>available)throw new IOException("Invalid document read");
                size+=count;
            }
            if(size>MAX_JOURNAL)throw new IOException("World backup too large");
        }
        return Arrays.copyOf(buffer,size);
    }

    static boolean canUseLocalCache(byte[] journal) {
        // Format eligibility only. The private UUID, complete journal digest
        // and authenticated payload must also match before native validation.
        return isPortableBackup(journal)
                &&(journal[3]=='1'||journal[3]=='2'||journal[3]=='F');
    }

    static final class Entry {
        final String id, label;
        final boolean recover;
        final CheckpointStatus status;
        Entry(String id,String label,boolean recover){
            this(id,label,recover?CheckpointStatus.RECOVERY:CheckpointStatus.READY);
        }
        Entry(String id,String label,CheckpointStatus status){
            this.id=id;this.label=label;this.status=status;this.recover=status!=CheckpointStatus.READY;
        }
        String display() {
            if(status==CheckpointStatus.NEWER_FORMAT)return label+" · Newer save format";
            return recover?label+" · Needs recovery":label;
        }
    }

    private static File child(File parent,String leaf) throws IOException {
        File file=new File(parent,leaf);
        if(Files.isSymbolicLink(file.toPath())||!parent.equals(file.getCanonicalFile().getParentFile()))
            throw new IOException("Checkpoint path escaped private storage");
        return file;
    }

    private File shelf() throws IOException {
        File shelf=child(dir,SHELF);
        if(shelf.exists()&&!shelf.isDirectory())throw new IOException("Realm Shelf unavailable");
        return shelf;
    }

    File path(String id) throws IOException {
        if(LEGACY.equals(id))return child(dir,OLD);
        if(!validUuid(id))throw new IOException("Invalid world slot");
        return child(shelf(),id+SUFFIX);
    }

    boolean recovery(File file) throws IOException {
        return child(file.getParentFile(),file.getName()+".bak").exists()
                ||child(file.getParentFile(),file.getName()+".new").exists();
    }

    /** A specific private shelf version. Bytes are immutable after handoff. */
    static final class Saved {
        final String id;
        final byte[] bytes;
        private Saved(String id,byte[] bytes){this.id=id;this.bytes=bytes;}
    }

    private static byte[] readBounded(File file) throws IOException {
        long length=file.length();
        if(!file.isFile()||length<32||length>MAX_JOURNAL)throw new IOException("Checkpoint unavailable");
        byte[] bytes=new byte[(int)length];
        try(DataInputStream in=new DataInputStream(new FileInputStream(file))){
            in.readFully(bytes);
            if(in.read()!=-1)throw new IOException("Checkpoint changed size");
        }
        return bytes;
    }

    Saved read(String id) throws IOException {
        File file=path(id);
        // AtomicFile.openRead may consume a recovery sidecar. Never adopt or
        // discard a .new/.bak from a historical save while inspecting a slot.
        if(recovery(file))throw new IOException("Checkpoint needs recovery");
        return new Saved(id,readBounded(file));
    }

    /** Publish only a complete native snapshot. An interrupted staging write
     * leaves the prior shelf file readable. Across activity recreation a late
     * writer must also prove it still has the exact version it opened. */
    Saved publish(Saved previous,byte[] journal) throws IOException {
        if(!isPortableBackup(journal)||previous!=null&&!isPortableBackup(previous.bytes))
            throw new IOException("Invalid or protected journal");
        synchronized(PUBLICATION){
            String id=previous==null?newId():previous.id;
            File file=path(id);
            Path pending=Files.createTempFile(file.getParentFile().toPath(),".realm-",".pending");
            try{
                try(FileOutputStream out=new FileOutputStream(pending.toFile())){
                    out.write(journal);
                    out.getFD().sync();
                }
                if(!Arrays.equals(journal,readBounded(pending.toFile())))
                    throw new IOException("Staged save differs");
                if(previous==null?present(id):!Arrays.equals(previous.bytes,read(id).bytes))
                    throw new IOException("Saved world changed");
                Files.move(pending,file.toPath(),StandardCopyOption.ATOMIC_MOVE,
                        StandardCopyOption.REPLACE_EXISTING);
                Saved result=read(id);
                if(!Arrays.equals(result.bytes,journal))throw new IOException("Save readback differs");
                return result;
            }finally{
                Files.deleteIfExists(pending);
            }
        }
    }

    private boolean present(String id) throws IOException {
        File file=path(id);
        return file.exists()||recovery(file);
    }

    private TreeSet<String> names() throws IOException {
        TreeSet<String> ids=new TreeSet<>();
        File shelf=shelf();
        if(!shelf.exists())return ids;
        String[] list=shelf.list();
        if(list==null)throw new IOException("Realm Shelf unreadable");
        for(String name:list){
            if(name.endsWith(".bak")||name.endsWith(".new"))name=name.substring(0,name.length()-4);
            if(name.endsWith(SUFFIX)){
                String id=name.substring(0,name.length()-SUFFIX.length());
                if(validUuid(id))ids.add(id);
            }
        }
        return ids;
    }

    String newId() throws IOException {
        if(names().size()>=MAX_SLOTS)throw new IOException("Realm Shelf is full");
        File shelf=shelf();
        if(!shelf.exists()&&!shelf.mkdir()&&!shelf.isDirectory())throw new IOException("Cannot create Realm Shelf");
        for(int i=0;i<8;i++){
            String id=UUID.randomUUID().toString();
            if(!present(id))return id;
        }
        throw new IOException("Could not allocate world slot");
    }

    private Entry entry(String id) {
        String label=LEGACY.equals(id)?"Existing world (legacy)":"Realm "+id.substring(0,8);
        try {
            File file=path(id);
            if(recovery(file)||!file.isFile()||file.length()<32||file.length()>MAX_JOURNAL)
                return new Entry(id,label,true);
            byte[] head=new byte[28];
            try(FileInputStream in=new FileInputStream(file)){
                for(int pos=0;pos<head.length;){
                    int n=in.read(head,pos,head.length-pos);
                    if(n<=0)return new Entry(id,label,true);
                    pos+=n;
                }
            }
            final CheckpointStatus status=checkpointStatus(head,file.length());
            if(status!=CheckpointStatus.READY)return new Entry(id,label,status);
            long seed=0;
            for(int i=0;i<8;i++)seed|=((long)head[4+i]&255)<<(8*i);
            return new Entry(id,label+" · "+PRESETS[head[14]&255]+" · "+Long.toUnsignedString(seed),false);
        }catch(IOException failure){return new Entry(id,label,true);}
    }

    List<Entry> list() throws IOException {
        List<Entry> out=new ArrayList<>();
        try {if(present(LEGACY))out.add(entry(LEGACY));}
        catch(IOException invalidLegacy){out.add(new Entry(LEGACY,"Existing world (legacy)",true));}
        int n=0;
        for(String id:names()){
            if(n++>=MAX_SLOTS)break;
            out.add(entry(id));
        }
        return out;
    }

    static long parseSeed(String text) {
        String value=text.trim();
        if(value.isEmpty()||value.length()>20||!value.matches("[0-9]+"))throw new NumberFormatException("Unsigned seed required");
        return Long.parseUnsignedLong(value);
    }
}
