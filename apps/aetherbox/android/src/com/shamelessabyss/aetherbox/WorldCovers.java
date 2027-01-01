// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.util.AtomicFile;

import java.io.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.text.DateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;

/**
 * A disposable, installation-local cover for a portable save. Never stores
 * rolling saves, never replays a world, never changes a journal. Even a slot
 * whose ID is unchanged must match the exact bytes that produced the cover.
 */
final class WorldCovers {
    private static final int SIDE=96;
    private static final int MAGIC=0x464f4c31;
    private final File cache;

    WorldCovers(File cache){this.cache=cache;}

    static final class Card {
        final WorldSlots.Entry entry;
        long time;
        boolean checked;
        Bitmap cover;
        String name,detail;
        Card(WorldSlots.Entry entry){this.entry=entry;this.name=entry.display();this.detail="";}
        String caption(){
            if(time==0)return detail;
            return detail+"\n"+(cover!=null?"Played ":"Saved ")+
                    DateFormat.getDateTimeInstance(DateFormat.MEDIUM,DateFormat.SHORT).format(new Date(time));
        }
    }

    private File path(String id)throws IOException{
        if(!(WorldSlots.validUuid(id)||WorldSlots.LEGACY.equals(id)))throw new IOException();
        File f=new File(cache,"atlas-"+id+".cover");
        if(Files.isSymbolicLink(f.toPath())||!cache.getCanonicalFile().equals(f.getCanonicalFile().getParentFile()))
            throw new IOException();
        return f;
    }
    private static byte[] identity(byte[] journal){
        try{return MessageDigest.getInstance("SHA-256").digest(journal);}
        catch(NoSuchAlgorithmException impossible){throw new IllegalStateException(impossible);}
    }
    private void read(Card card,byte[] journal)throws IOException{
        File f=path(card.entry.id);
        if(!f.isFile()||f.length()>SIDE*SIDE*4+2048)return;
        try(DataInputStream in=new DataInputStream(new BufferedInputStream(new FileInputStream(f)))){
            if(in.readInt()!=MAGIC)return;
            byte[] digest=new byte[32];
            in.readFully(digest);
            if(!MessageDigest.isEqual(digest,identity(journal)))return;
            String name=in.readUTF();
            long at=in.readLong();
            int[] colors=new int[SIDE*SIDE];
            for(int i=0;i<colors.length;i++)colors[i]=in.readInt();
            if(in.read()!=-1||name.length()>128||at<=0)return;
            card.cover=Bitmap.createBitmap(colors,SIDE,SIDE,Bitmap.Config.ARGB_8888);
            if(!name.isEmpty())card.name=name;
            card.time=at;
        }
    }
    List<Card> list(WorldSlots slots)throws IOException{
        List<Card> cards=new ArrayList<>();
        for(WorldSlots.Entry entry:slots.list()){
            Card card=new Card(entry);
            cards.add(card);
            if(entry.recover)continue;
            try{
                byte[] journal=slots.read(entry.id).bytes;
                if(!WorldSlots.continueEligible(journal)){
                    cards.set(cards.size()-1,new Card(new WorldSlots.Entry(entry.id,entry.label,true)));
                    continue;
                }
                card.checked=true;
                ByteBuffer head=ByteBuffer.wrap(journal).order(ByteOrder.LITTLE_ENDIAN);
                int n=head.getShort(12)&65535;
                String family=WorldSlots.PRESETS[head.get(14)&255];
                card.name=family;
                card.time=slots.path(entry.id).lastModified();
                card.detail=family+"  ·  "+n+" × "+n+"  ·  Tick "+Long.toUnsignedString(head.getLong(16))+
                        "\nSeed "+Long.toUnsignedString(head.getLong(4));
                read(card,journal);
            }catch(IOException|RuntimeException|OutOfMemoryError unavailable){
                // The native loader remains authoritative. A missing cover is harmless.
            }
        }
        cards.sort((a,b)->Long.compare(b.time,a.time));
        return cards;
    }

    /** Only the world owner may supply a successful portable save and its matching map. */
    void remember(WorldSlots.Saved saved,String world,byte[] png,long played){
        if(png==null||png.length==0||png.length>2*1024*1024)return;
        try{
            BitmapFactory.Options options=new BitmapFactory.Options();
            options.inSampleSize=4;
            Bitmap map=BitmapFactory.decodeByteArray(png,0,png.length,options);
            if(map==null)return;
            int[] colors=new int[SIDE*SIDE];
            Bitmap.createScaledBitmap(map,SIDE,SIDE,false).getPixels(colors,0,SIDE,0,0,SIDE,SIDE);
            ByteArrayOutputStream bytes=new ByteArrayOutputStream(SIDE*SIDE*4+256);
            try(DataOutputStream out=new DataOutputStream(bytes)){
                out.writeInt(MAGIC);out.write(identity(saved.bytes));
                out.writeUTF(world==null||world.length()>128?"":world);out.writeLong(played);
                for(int color:colors)out.writeInt(color);
            }
            AtomicFile file=new AtomicFile(path(saved.id));
            FileOutputStream target=file.startWrite();
            try{bytes.writeTo(target);file.finishWrite(target);}
            catch(IOException|RuntimeException failure){file.failWrite(target);}
        }catch(IOException|RuntimeException|OutOfMemoryError unavailable){/* Disposable cover only. */}
    }
}
