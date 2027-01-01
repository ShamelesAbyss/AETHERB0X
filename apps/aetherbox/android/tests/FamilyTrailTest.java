// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;

public final class FamilyTrailTest {
    // 1 welcomed 2 and 3, 2 welcomed 4, 3 welcomed 5. 4 welcomed 6.
    // 2 has since died. A same-named founder (7) has no relation.
    static void row(ByteBuffer b,int id,int parent,int entered,int lost,int home) {
        b.putInt(id).putInt(parent).putShort((short)entered).putShort((short)lost)
         .putShort((short)0).put((byte)1).put((byte)home).put((byte)(parent==0?0:1));
    }
    public static void main(String[] args) {
        ByteBuffer b=ByteBuffer.allocate(512).order(ByteOrder.LITTLE_ENDIAN);
        b.put(new byte[]{65,66,75,49}).putShort((short)60).putShort((short)1)
                .putShort((short)2).putInt(7).put(new byte[]{1,65,1,66,1,67});
        row(b,1,0,1,0,1);row(b,2,1,3,30,0);row(b,3,1,4,0,1);
        row(b,4,2,22,0,2);row(b,5,3,26,0,1);row(b,6,4,44,0,2);row(b,7,0,52,0,1);
        FamilyBook book=FamilyBook.read(Arrays.copyOf(b.array(),b.position()));
        assert book!=null;
        FamilyTrail path=FamilyTrail.from(book,4);
        assert path.founder==1;
        int[] expected={6,1,3,5};
        assert path.living.size()==expected.length;
        for(int i=0;i<expected.length;i++)assert path.living.get(i).person.id==expected[i];
        assert path.living.get(0).role().equals("Adopted child");
        assert path.living.get(1).role().equals("Guardian’s guardian");
        assert path.living.get(2).role().equals("Guardian’s sibling");
        assert path.living.get(3).role().equals("Cousin");
        assert FamilyTrail.from(book,7).living.isEmpty();
        assert FamilyTrail.from(book,2).living.size()==5;
        assert FamilyTrail.from(book,6).living.get(0).person.id==4;
        assert FamilyTrail.from(book,999)==null && FamilyTrail.from(null,1)==null;
        int[] a=HearthMark.draw(1,4,false);
        assert Arrays.equals(a,HearthMark.draw(1,4,false));
        assert !Arrays.equals(a,HearthMark.draw(1,5,false));
        assert !Arrays.equals(a,HearthMark.draw(1,4,true));
        assert a.length==1024 && a[0]==0 && a[16+16*32]!=0;
        System.out.println("Family trail crosses losses, respects household boundaries and draws stable pins.");
    }
}
