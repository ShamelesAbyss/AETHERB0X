// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import com.shamelessabyss.aetherbox.FamilyBook.Person;
import com.shamelessabyss.aetherbox.FamilyBook.Memory;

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

    private static void event(ByteBuffer b, int tick, int kind, int town, int who, int link) {
        b.putInt(tick).put((byte) kind).put((byte) town).putInt(who).putInt(link);
    }

    private static void memories(byte[] previous) {
        ByteBuffer b = ByteBuffer.allocate(1024).order(ByteOrder.LITTLE_ENDIAN);
        b.put(previous).put(3, (byte) '2');
        b.putInt(1632).putInt(0).putShort((short) 10);
        int offset = b.position();
        event(b, 0, Memory.LEADER, 1, 1, 0);
        event(b, 32, Memory.BIRTH, 1, 4, 1);
        event(b, 64, Memory.BIRTH, 1, 5, 1);
        event(b, 608, Memory.BIRTH, 1, 6, 4);
        event(b, 685, Memory.FOUNDED, 2, 6, 1);
        event(b, 685, Memory.LEADER, 2, 6, 0);
        event(b, 1408, Memory.LOSS, 1, 1, 0);
        event(b, 1409, Memory.LEADER, 1, 4, 1);
        event(b, 1440, Memory.LOSS, 1, 4, 0);
        event(b, 1440, Memory.LEADER, 1, 0, 4);
        byte[] bytes = Arrays.copyOf(b.array(), b.position());
        FamilyBook book = FamilyBook.read(bytes);
        assert book != null && book.omitted == 0 && book.story(null).size() == 10;
        Person first = book.people.get(0), heir = book.people.get(2), founder = book.people.get(4);
        assert book.story(book.people.get(1)).isEmpty(); // Same name, no relationship.
        Memory vacancy = book.history.get(0), successor = book.history.get(2);
        assert vacancy.opens(null) == heir && vacancy.account().contains("fell vacant");
        assert successor.date().contains("Year 45") && successor.date().contains("Tick 1409");
        assert successor.account().contains("succeeded") && successor.opens(heir) == first;
        assert successor.opens(first) == heir && book.story(first).contains(successor);
        Memory founding = book.history.get(5), adoption = book.history.get(6);
        assert founding.subject == founder && founding.opens(heir) == founder;
        assert founding.account().contains("left Sunhold and founded Cairnwick");
        assert adoption.opens(founder) == heir && adoption.opens(heir) == founder;
        assert book.story(heir).contains(founding) && !book.story(first).contains(founding);
        assert book.story(first).contains(vacancy);
        assert book.story(heir).contains(vacancy);
        for (int i = previous.length; i < bytes.length; i++)
            assert FamilyBook.read(Arrays.copyOf(bytes, i)) == null;
        assert FamilyBook.read(Arrays.copyOf(bytes, bytes.length + 1)) == null;
        ByteBuffer bad = ByteBuffer.wrap(bytes.clone()).order(ByteOrder.LITTLE_ENDIAN);
        bad.put(offset + 4, (byte) 42); // unknown event
        assert FamilyBook.read(bad.array()) == null;
        bad.put(offset + 4, (byte) 1).putInt(offset + 6, 999); // unknown resident
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(offset + 6, 1).putInt(offset + 14 + 10, 2); // invented guardian
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(offset + 14 + 10, 1).putInt(offset + 9 * 14, 1633); // future
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(offset + 9 * 14, 1439); // events out of order
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(offset + 9 * 14, 1440).put(offset + 4 * 14 + 4, (byte) Memory.LANDED);
        assert FamilyBook.read(bad.array()).history.get(5).account().contains("sailed from Sunhold");
        bad.putInt(offset + 4 * 14 + 10, 2); // journey to same town
        assert FamilyBook.read(bad.array()) == null;
        bad.putInt(offset + 4 * 14 + 10, 1).putInt(offset - 6, 1); // false truncation
        assert FamilyBook.read(bad.array()) == null;
    }

    private static void nativeReplay(String path) throws java.io.IOException {
        byte[] wire = java.nio.file.Files.readAllBytes(java.nio.file.Paths.get(path));
        FamilyBook book = FamilyBook.read(wire);
        assert book != null && book.year == 22 && book.people.size() == 22;
        Memory adoption = null;
        for (Memory e : book.history)
            if (e.kind == Memory.BIRTH && e.subject.id == 22) adoption = e;
        assert adoption != null;
        assert adoption.tick == 680 && adoption.kind == Memory.BIRTH;
        Person guardian = adoption.related, child = adoption.subject;
        assert child.id == 22 && child.name.equals("Thorn Slate") && guardian.id == 18;
        Person elder = guardian.guardian;
        assert elder.id == 6 && elder.relation(child).equals("Grandchild via #18");
        assert book.story(guardian).contains(adoption) && adoption.opens(child) == guardian;
        boolean founded = false, appointed = false, lost = false;
        for (Memory e : book.history) {
            if (e.kind == Memory.FOUNDED && e.subject == elder) {
                assert e.from.equals("Cairnwick") && e.town.equals("Cairnford");
                founded = true;
            }
            if (e.kind == Memory.LEADER && e.subject == elder && e.town.equals("Cairnford"))
                appointed = e.related == null;
            if (e.kind == Memory.LOSS && e.subject.id == 12) lost = true;
            System.out.println(e.date() + "  " + e.account());
        }
        assert founded && appointed && lost;
        System.out.println("Rust to JVM replay passed with " + book.history.size() + " events");
    }

    private static void wideKingdoms() {
        ByteBuffer b = ByteBuffer.allocate(13000).order(ByteOrder.LITTLE_ENDIAN);
        b.put("ABK3".getBytes(StandardCharsets.UTF_8));
        b.putShort((short) 2050).putShort((short) 864).putShort((short) 256).putInt(1);
        for (int i = 0; i < 864; i++) string(b, "Worker" + i);
        for (int i = 0; i < 256; i++) string(b, "Town" + (i+1));
        b.putInt(1).putInt(0).putShort((short) 1).putShort((short) 0)
            .putShort((short) 863).putShort((short) 1).putShort((short) 256).put((byte) 2);
        b.putInt(65568).putInt(0).putShort((short) 1);
        b.putInt(65568).put((byte) Memory.FOUNDED).putShort((short) 256).putInt(1).putInt(1);
        byte[] packet = Arrays.copyOf(b.array(), b.position());
        FamilyBook book = FamilyBook.read(packet);
        assert book != null && book.people.size() == 1 && book.year == 2050;
        assert book.history.get(0).account().contains("Town256");
        assert FamilyBook.read(Arrays.copyOf(packet, packet.length - 1)) == null;
        packet[3] = '2';
        assert FamilyBook.read(packet) == null;
    }

    public static void main(String[] args) throws java.io.IOException {
        wideKingdoms();
        if (args.length == 1) nativeReplay(args[0]);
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
        memories(data);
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
