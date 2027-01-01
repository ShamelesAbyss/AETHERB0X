// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;

/** A single native snapshot of living households. Never read from a file. */
final class FamilyBook {
    static final class Person {
        final int id, entered, lost, generation, originId, homeId;
        final String name, origin, home;
        final boolean born, leader;
        final Person guardian, root;
        final List<Person> children = new ArrayList<>();
        int descendants, livingDescendants;

        Person(int id, Person guardian, String name, int originId, String origin, int homeId, String home,
               int entered, int lost, boolean born, boolean leader) {
            this.id = id;
            this.guardian = guardian;
            root = guardian == null ? this : guardian.root;
            this.name = name;
            this.originId = originId;
            this.origin = origin;
            this.homeId = homeId;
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

    /** A single confirmed event. Someone leaving office can be lost or alive.
     * Naming a new leader never implies that their predecessor died. */
    static final class Memory {
        static final int LEADER = 1, FOUNDED = 2, LANDED = 3, BIRTH = 4, LOSS = 5;
        final int tick, kind, townId, fromId;
        final String town, from;
        final Person subject, related;

        Memory(int tick, int kind, int townId, int fromId, String town, String from, Person subject, Person related) {
            this.townId = townId;
            this.fromId = fromId;
            this.tick = tick;
            this.kind = kind;
            this.town = town;
            this.from = from;
            this.subject = subject;
            this.related = related;
        }

        // Tell the whole story of a person's immediate household, even
        // when a child or guardian has founded a town on another shore.
        boolean concerns(Person person) {
            return immediate(person, subject) || immediate(person, related);
        }

        private static boolean immediate(Person focus, Person other) {
            return other != null && (focus == other || other.guardian == focus || focus.guardian == other);
        }

        Person opens(Person focus) {
            if (subject != null && subject != focus) return subject;
            return related == focus ? null : related;
        }

        String date() {
            return "Year " + (tick / 32 + 1) + " · Tick " + tick + " · " + town;
        }

        String account() {
            switch (kind) {
                case LEADER:
                    if (subject == null) return "The office fell vacant after " + related.title() + ".";
                    if (related == null) return subject.title() + " became leader.";
                    return subject.title() + " succeeded " + related.title() + " as leader.";
                case FOUNDED:
                    return subject.title() + " left " + from + " and founded " + town + ".";
                case LANDED:
                    return subject.title() + " sailed from " + from + " to settle in " + town + ".";
                case BIRTH:
                    if (related == null) return subject.title() + " was born without a recorded guardian.";
                    return related.title() + " adopted " + subject.title() + " at birth.";
                case LOSS:
                    return town + " lost " + subject.title() + ".";
                default: throw new AssertionError();
            }
        }
    }

    final int year, omitted;
    final List<Person> people;
    final List<Memory> history;

    private FamilyBook(int year, List<Person> people, int omitted, List<Memory> history) {
        this.year = year;
        this.people = people;
        this.omitted = omitted;
        this.history = history;
    }

    List<Memory> story(Person person) {
        if (person == null) return history;
        List<Memory> story = new ArrayList<>();
        for (Memory e : history) if (e.concerns(person)) story.add(e);
        return story;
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
            if (b.get() != 'A' || b.get() != 'B' || b.get() != 'K') return null;
            int schema = octet(b);
            boolean wide = schema == '3';
            if (schema != '1' && schema != '2' && !wide) return null;
            int year = word(b), nameCount = word(b), townCount = word(b), count = b.getInt();
            if (year == 0 || nameCount > 6 * 12 * 12 || wide != (townCount > 255) || count < 0 || count > 98340)
                return null;
            String[] names = new String[nameCount], towns = new String[townCount + 1];
            for (int i = 0; i < nameCount; i++) names[i] = string(b);
            for (int i = 1; i <= townCount; i++) towns[i] = string(b);
            if (schema == '1' ? b.remaining() != count * 17 : b.remaining() < count * (wide ? 19 : 17) + 10)
                return null;
            ArrayList<Person> people = new ArrayList<>(count);
            HashMap<Integer, Person> byId = new HashMap<>();
            int previous = 0;
            for (int i = 0; i < count; i++) {
                int id = b.getInt(), parent = b.getInt(), entered = word(b), lost = word(b);
                int name = word(b), origin = wide ? word(b) : octet(b);
                int home = wide ? word(b) : octet(b), flags = octet(b);
                boolean born = (flags & 1) != 0, leader = (flags & 2) != 0;
                if (id <= previous || flags > 3 || entered == 0 || entered > year || lost > year
                        || name >= nameCount || origin == 0 || origin > townCount || home > townCount
                        || (lost == 0) != (home != 0) || (lost != 0 && (lost < entered || leader)))
                    return null;
                Person guardian = byId.get(parent);
                if (parent != 0 && (!born || guardian == null || guardian.entered > entered
                        || (guardian.lost != 0 && guardian.lost < entered))) return null;
                Person p = new Person(id, guardian, names[name], origin, towns[origin], home, towns[home],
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
            if (schema == '1') return new FamilyBook(year, people, 0, Collections.emptyList());
            int now = b.getInt(), omitted = b.getInt(), size = word(b);
            if (now < 0 || now / 32 + 1 != year || omitted < 0 ||
                    (omitted > 0 && size != 8192) || size > 8192 || b.remaining() != size * (wide ? 15 : 14))
                return null;
            List<Memory> history = new ArrayList<>(size);
            int last = 0;
            for (int i = 0; i < size; i++) {
                int tick = b.getInt(), kind = octet(b), town = wide ? word(b) : octet(b);
                int who = b.getInt(), link = b.getInt();
                if (tick < last || tick > now || town == 0 || town > townCount) return null;
                last = tick;
                int when = tick / 32 + 1;
                Person actor = byId.get(who), related = null;
                if (who != 0 && (actor == null || actor.entered > when ||
                        (actor.lost != 0 && actor.lost < when))) return null;
                if (who == 0 && kind != Memory.LEADER) return null;
                String from = null;
                switch (kind) {
                    case Memory.LEADER:
                        related = byId.get(link);
                        if (who == link || (link != 0 && (related == null || related.entered > when)))
                            return null;
                        break;
                    case Memory.FOUNDED:
                    case Memory.LANDED:
                        if (link <= 0 || link > townCount || link == town) return null;
                        from = towns[link];
                        break;
                    case Memory.BIRTH:
                        related = byId.get(link);
                        if ((link != 0 && related == null) || actor.guardian != related ||
                                !actor.born || actor.entered != when || actor.originId != town)
                            return null;
                        break;
                    case Memory.LOSS:
                        if (link != 0 || actor.lost != when) return null;
                        break;
                    default: return null;
                }
                history.add(new Memory(tick, kind, town, from == null ? 0 : link,
                        towns[town], from, actor, related));
            }
            Collections.reverse(history);
            return new FamilyBook(year, people, omitted, history);
        } catch (BufferUnderflowException | IllegalArgumentException invalid) {
            return null;
        }
    }
}
