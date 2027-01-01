// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.BufferUnderflowException;
import java.nio.charset.StandardCharsets;
import java.nio.charset.CharacterCodingException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** ABT1 is a bounded read-only exchange register. Forecasts are local to
 * this object. Removing a contact cannot spend a resource or advance time. */
final class TradeBook {
    static final class Link {
        final int a,b,count,from,to,tick;
        final String goods;
        final int[] path,other;
        Link(TradeBook book,ByteBuffer in) throws CharacterCodingException {
            a=book.id(in); b=book.id(in);
            count=word(in);
            from=book.id(in); to=book.id(in);
            tick=in.getInt();
            require(a<b && count>0 && ((from==a&&to==b)||(from==b&&to==a))
                    && tick>=book.since && tick<=book.through);
            goods=text(in);
            int type=u8(in);
            require(type==1 || type==2);
            path=book.ids(in,false);
            other=type==1?book.ids(in,false):null;
        }
    }
    final int since,through,total,former;
    final String[] names=new String[13];
    final int[] towns,hubs;
    final Link[] links;
    final boolean[] removed;

    private static void require(boolean ok){if(!ok)throw new IllegalArgumentException();}
    private static int u8(ByteBuffer in){return in.get()&255;}
    private static int word(ByteBuffer in){return in.getShort()&65535;}
    private static String text(ByteBuffer in) throws CharacterCodingException {
        int length=u8(in);
        require(length>0);
        byte[] bytes=new byte[length];
        in.get(bytes);
        String value=StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
        for(int i=0;i<value.length();i++)require(!Character.isISOControl(value.charAt(i)));
        return value;
    }
    private int id(ByteBuffer in){
        int id=u8(in);
        require(id>0 && id<names.length && names[id]!=null);
        return id;
    }
    private int[] ids(ByteBuffer in,boolean sorted){
        int n=u8(in),mask=0;
        require(n>0 && n<=towns.length);
        int[] ids=new int[n];
        for(int i=0;i<n;i++){
            int x=id(in);
            require((mask&(1<<x))==0 && (!sorted||i==0||x>ids[i-1]));
            mask|=1<<x;
            ids[i]=x;
        }
        return ids;
    }
    static TradeBook read(byte[] bytes){
        if(bytes==null||bytes.length<19||bytes.length>32768)return null;
        try{return new TradeBook(ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN));}
        catch(IllegalArgumentException|BufferUnderflowException|CharacterCodingException invalid){return null;}
    }

    private TradeBook(ByteBuffer in) throws CharacterCodingException {
        require(in.get()=='A' && in.get()=='B' && in.get()=='T' && in.get()=='1');
        since=in.getInt();through=in.getInt();
        int n=u8(in),m=u8(in),h=u8(in);
        total=word(in);former=word(in);
        require(since>=0 && since<=through && through<=65536 && n<=12 && h<=n && m<=n*(n-1)/2);
        towns=new int[n];
        for(int i=0;i<n;i++){
            int id=u8(in);
            require(id>0 && id<=12 && (i==0||id>towns[i-1]));
            names[id]=text(in);
            towns[i]=id;
        }
        hubs=new int[h];
        for(int i=0;i<h;i++){
            hubs[i]=id(in);
            require(i==0||hubs[i]>hubs[i-1]);
        }
        links=new Link[m];removed=new boolean[m];
        int receipts=0,last=0;
        for(int i=0;i<m;i++){
            Link l=links[i]=new Link(this,in);
            int pair=l.a*16+l.b;
            require(pair>last);
            last=pair;
            receipts+=l.count;
        }
        require(!in.hasRemaining() && total==receipts);
        // Verify the native single-edge and hub predictions against the
        // interactive model before displaying any player choices.
        for(int i=0;i<m;i++){
            Link l=links[i];
            removed[i]=true;
            if(l.other==null){
                int[] alt=route(l.a,l.b);
                require(alt.length>=3 && alt.length==l.path.length && l.path[0]==l.a
                        && l.path[l.path.length-1]==l.b);
                for(int k=1;k<l.path.length;k++)require(adjacent(l.path[k-1],l.path[k]));
            }else{
                require(Arrays.equals(l.path,group(l.a,0))&&Arrays.equals(l.other,group(l.b,0))
                        && route(l.a,l.b).length==0);
            }
            removed[i]=false;
        }
        int clusters=groups(0).size();
        for(int x:towns)require((groups(x).size()>clusters)==(Arrays.binarySearch(hubs,x)>=0));
    }

    private boolean adjacent(int a,int b){
        for(int i=0;i<links.length;i++){
            Link l=links[i];
            if(!removed[i]&&((l.a==a&&l.b==b)||(l.b==a&&l.a==b)))return true;
        }
        return false;
    }

    private int[] reach(int root,int skip){
        int[] parent=new int[13],queue=new int[13];
        parent[root]=root;queue[0]=root;
        int tail=1;
        for(int k=0;k<tail;k++){
            int x=queue[k];
            for(int t:towns)if(t!=skip&&parent[t]==0&&adjacent(x,t)){
                parent[t]=x;
                queue[tail++]=t;
            }
        }
        return parent;
    }
    int[] route(int a,int b){
        int[] p=reach(a,0);
        if(p[b]==0)return new int[0];
        int count=1;
        for(int t=b;t!=a;t=p[t])count++;
        int[] via=new int[count];
        for(int i=count-1;i>=0;i--){via[i]=b;b=p[b];}
        return via;
    }
    private int[] group(int x,int skip){
        int[] p=reach(x,skip),g=new int[towns.length];
        int i=0;
        for(int t:towns)if(p[t]!=0)g[i++]=t;
        return Arrays.copyOf(g,i);
    }
    List<int[]> groups(int skip){
        boolean[] seen=new boolean[13];
        List<int[]> result=new ArrayList<>();
        for(int x:towns)if(x!=skip&&!seen[x]){
            int[] g=group(x,skip);
            result.add(g);
            for(int y:g)seen[y]=true;
        }
        return result;
    }

    String town(int id){
        for(int t:towns)if(t!=id && names[t].equals(names[id]))return names[id]+" #"+id;
        return names[id];
    }
    String describe(int[] ids,String join){
        StringBuilder label=new StringBuilder();
        for(int id:ids){
            if(label.length()>0)label.append(join);
            label.append(town(id));
        }
        return label.toString();
    }
}
