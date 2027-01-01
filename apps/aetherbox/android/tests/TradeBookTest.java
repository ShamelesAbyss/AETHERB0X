// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;

public final class TradeBookTest {
    private static void check(String dir,String name,boolean sent) throws Exception {
        byte[] data=Files.readAllBytes(Paths.get(dir,name+".abt"));
        TradeBook b=TradeBook.read(data);
        assert b!=null:name;
        assert b.links.length==(sent?3:2)&&b.total==(sent?5:3);
        assert b.through==(name.startsWith("decision")?128:144);
        assert b.towns.length==3 && b.groups(0).size()==1 && b.former==0;
        assert b.hubs.length==(sent?0:1);
        if(!sent)assert b.town(b.hubs[0]).equals("Ashreach");
        for(int i=0;i<b.links.length;i++){
            TradeBook.Link l=b.links[i];
            assert b.route(l.a,l.b).length==2;
            b.removed[i]=true;
            assert b.route(l.a,l.b).length==(sent?3:0);
            assert b.groups(0).size()==(sent?1:2);
            b.removed[i]=false;
        }
        if(sent) {
            b.removed[0]=b.removed[1]=true;
            assert b.groups(0).size()==2;
        }
        Arrays.fill(b.removed,true);
        assert b.groups(0).size()==3;
        for(int i=0;i<data.length;i++)assert TradeBook.read(Arrays.copyOf(data,i))==null;
        assert TradeBook.read(Arrays.copyOf(data,data.length+1))==null;
        // A fabricated endpoint, count, identity, marker or invalid UTF-8 must fail closed.
        for(int i:new int[]{0,12,13,14,15,19,20,21}) {
            byte[] invalid=data.clone();invalid[i]=(byte)255;
            assert TradeBook.read(invalid)==null;
        }
        System.out.println(name+" / "+b.total+" deliveries / "+b.hubs.length+" hubs");
    }
    public static void main(String[] args) throws Exception {
        assert TradeBook.read(null)==null;
        byte[] empty=new byte[19];
        empty[0]='A';empty[1]='B';empty[2]='T';empty[3]='1';
        assert TradeBook.read(empty).groups(0).isEmpty();
        // Two different towns named A, one confirmed shipment. Removing
        // their link in the model must leave the packet intact.
        byte[] simple={'A','B','T','1',0,0,0,0,5,0,0,0,2,1,0,1,0,0,0,
                1,1,'A',2,1,'A',1,2,1,0,1,2,5,0,0,0,1,'X',1,1,1,1,2};
        TradeBook pair=TradeBook.read(simple);
        assert pair!=null && !pair.town(1).equals(pair.town(2));
        assert pair.groups(0).size()==1;
        pair.removed[0]=true;
        assert pair.groups(0).size()==2 && TradeBook.read(simple).groups(0).size()==1;
        simple[simple.length-1]=1;
        assert TradeBook.read(simple)==null;
        if(args.length==1){
            check(args[0],"decision-128",false);
            check(args[0],"wait-144",false);
            check(args[0],"send-144",true);
        }
    }
}
