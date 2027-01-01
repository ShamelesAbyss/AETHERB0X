// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

/** A single native snapshot of First Light households. Never read from a file. */
final class FamilyBook {
    static final class Person {
        final int id, entered, lost, generation;
        final String name, origin, home;
        final boolean born, leader;
        final Person guardian;
        final List<Person> children = new ArrayList<>();
        int descendants, livingDescendants;

        Person(int id, Person guardian, String name, String origin, String home,
               int entered, int lost, boolean born, boolean leader) {
            this.id = id;
            this.guardian = guardian;
            this.name = name;
            this.origin = origin;
            this.home = home;
            this.entered = entered;
            this.lost = lost;
            this.born = born;
            this.leader = leader;
            generation = guardian == null ? 0 : guardian.generation + 1;
        }

        String title() {
            return name + "  #" + id;
        }

        String lifetime() {
            String start = (born ? "Born" : "Founder") + " in " + origin + " · Year " + entered;
            if (lost != 0) return start + "\nLost in year " + lost;
            return start + "\n" + (leader ? "Leader of " : "Lives in ") + home;
        }

        String counts() {
            if (descendants == 0) return "No adopted children";
            return descendants + (descendants == 1 ? " descendant" : " descendants")
                    + " · " + livingDescendants + " living";
        }

        // Walk iteratively even for the longest replay. Every person has at
        // most one earlier guardian, so paths can never converge or cycle.
        List<Person> relatives() {
            ArrayList<Person> rows = new ArrayList<>(descendants + 1);
            if (guardian != null) rows.add(guardian);
            int first = rows.size();
            rows.addAll(children);
            for (int i = first; i < rows.size(); i++) rows.addAll(rows.get(i).children);
            return rows;
        }

        String relation(Person other) {
            if (other == guardian) return "Guardian";
            if (other.guardian == this) return "Adopted child";
            int gap = other.generation - generation;
            String relation = gap == 2 ? "Grandchild" : "Descendant · " + gap + " generations";
            return relation + " via #" + other.guardian.id;
        }
    }

    final int year;
    final List<Person> people;

    private FamilyBook(int year, List<Person> people) {
        this.year = year;
        this.people = people;
    }

    private static int word(ByteBuffer b) { return b.getShort() & 65535; }
    private static int octet(ByteBuffer b) { return b.get() & 255; }

    private static String string(ByteBuffer b) {
        byte[] bytes = new byte[octet(b)];
        b.get(bytes);
        if (bytes.length == 0) throw new IllegalArgumentException();
        return new String(bytes, StandardCharsets.UTF_8);
    }

    /** Reject any broken relationship or stale schema as a whole. */
    static FamilyBook read(byte[] data) {
        if (data == null || data.length < 14 || data.length > 2 * 1024 * 1024) return null;
        ByteBuffer b = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        try {
            if (b.get() != 'A' || b.get() != 'B' || b.get() != 'K' || b.get() != '1') return null;
            int year = word(b), nameCount = word(b), townCount = word(b), count = b.getInt();
            if (year == 0 || nameCount > 720 || townCount > 12 || count < 0 || count > 98340)
                return null;
            String[] names = new String[nameCount], towns = new String[townCount + 1];
            for (int i = 0; i < nameCount; i++) names[i] = string(b);
            for (int i = 1; i <= townCount; i++) towns[i] = string(b);
            if (b.remaining() != count * 17) return null;
            ArrayList<Person> people = new ArrayList<>(count);
            HashMap<Integer, Person> byId = new HashMap<>();
            int previous = 0;
            for (int i = 0; i < count; i++) {
                int id = b.getInt(), parent = b.getInt(), entered = word(b), lost = word(b);
                int name = word(b), origin = octet(b), home = octet(b), flags = octet(b);
                boolean born = (flags & 1) != 0, leader = (flags & 2) != 0;
                if (id <= previous || flags > 3 || entered == 0 || entered > year || lost > year
                        || name >= nameCount || origin == 0 || origin > townCount || home > townCount
                        || (lost == 0) != (home != 0) || (lost != 0 && (lost < entered || leader)))
                    return null;
                Person guardian = byId.get(parent);
                if (parent != 0 && (!born || guardian == null || guardian.entered > entered
                        || (guardian.lost != 0 && guardian.lost < entered))) return null;
                Person p = new Person(id, guardian, names[name], towns[origin], towns[home],
                        entered, lost, born, leader);
                people.add(p);
                byId.put(id, p);
                if (guardian != null) guardian.children.add(p);
                previous = id;
            }
            for (int i = people.size() - 1; i >= 0; i--) {
                Person p = people.get(i);
                if (p.guardian == null) continue;
                p.guardian.descendants += 1 + p.descendants;
                p.guardian.livingDescendants += (p.lost == 0 ? 1 : 0) + p.livingDescendants;
            }
            return new FamilyBook(year, people);
        } catch (BufferUnderflowException | IllegalArgumentException invalid) {
            return null;
        }
    }
}
