// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import com.shamelessabyss.aetherbox.FamilyBook.Person;

/** Run on the host JVM with -ea, no Android framework needed. */
public final class FamilyBookTest {
    private static void string(ByteBuffer b, String s) {
        byte[] data = s.getBytes(StandardCharsets.UTF_8);
        b.put((byte) data.length).put(data);
    }

    private static void row(ByteBuffer b, int id, int guardian, int entered, int lost,
                            int name, int home, int flags) {
        b.putInt(id).putInt(guardian).putShort((short) entered).putShort((short) lost)
                .putShort((short) name).put((byte) 1).put((byte) home).put((byte) flags);
    }

    public static void main(String[] args) {
        ByteBuffer b = ByteBuffer.allocate(512).order(ByteOrder.LITTLE_ENDIAN);
        b.put("ABK1".getBytes(StandardCharsets.UTF_8));
        b.putShort((short) 52).putShort((short) 2).putShort((short) 2).putInt(6);
        string(b, "Alden Sunward");
        string(b, "Elise Bright");
        string(b, "Sunhold");
        string(b, "Cairnwick");
        int first = b.position();
        row(b, 1, 0, 1, 45, 0, 0, 0);
        row(b, 2, 0, 1, 0, 0, 1, 0); // Same name, no relation.
        row(b, 4, 1, 2, 46, 1, 0, 1);
        row(b, 5, 1, 3, 0, 0, 1, 1);
        row(b, 6, 4, 20, 0, 1, 2, 3); // Migrated and now a leader.
        row(b, 7, 6, 39, 0, 1, 2, 1);
        byte[] data = Arrays.copyOf(b.array(), b.position());
        FamilyBook book = FamilyBook.read(data);
        assert book != null && book.year == 52 && book.people.size() == 6;
        Person elder = book.people.get(0), child = book.people.get(2);
        Person grandchild = book.people.get(4), youngest = book.people.get(5);
        assert elder.lost == 45 && elder.descendants == 4 && elder.livingDescendants == 3;
        assert elder.relatives().equals(Arrays.asList(child, book.people.get(3), grandchild, youngest));
        assert child.relatives().equals(Arrays.asList(elder, grandchild, youngest));
        assert elder.relation(youngest).contains("3 generations");
        assert child.relation(elder).equals("Guardian");
        assert elder.relation(grandchild).equals("Grandchild via #4");
        assert grandchild.leader && grandchild.origin.equals("Sunhold") && grandchild.home.equals("Cairnwick");
        assert youngest.guardian == grandchild && youngest.relatives().size() == 1;
        assert book.people.get(1).relatives().isEmpty();
        for (int i = 0; i < data.length; i++) assert FamilyBook.read(Arrays.copyOf(data, i)) == null;
        assert FamilyBook.read(Arrays.copyOf(data, data.length + 1)) == null;
        ByteBuffer bad = ByteBuffer.wrap(data.clone()).order(ByteOrder.LITTLE_ENDIAN);
        bad.putInt(first + 2 * 17 + 4, 4); // self-reference
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(first + 2 * 17 + 4, 1).putInt(first + 17, 1); // duplicate ID
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(first + 17, 2).putShort(first + 10, (short) 1); // lost before adoption
        assert FamilyBook.read(bad.array()) == null;
        System.out.println("Family snapshot, relationships and rejection cases passed.");
    }
}
