// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.FamilyBook.Person;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;

/** Living destinations in the selected resident's recorded adoptive tree. */
final class FamilyTrail {
    static final class Stop {
        final Person person;
        final int up, down;
        Stop(Person person, int up, int down) {
            this.person = person;
            this.up = up;
            this.down = down;
        }
        String role() {
            if (down == 0) return up == 1 ? "Guardian" : up == 2 ? "Guardian’s guardian" : "Ancestor";
            if (up == 0) return down == 1 ? "Adopted child" : down == 2 ? "Grandchild" : "Descendant";
            if (up == 1 && down == 1) return "Adoptive sibling";
            if (up == 2 && down == 1) return "Guardian’s sibling";
            if (up == 1 && down == 2) return "Sibling’s child";
            if (up == 2 && down == 2) return "Cousin";
            return "Relative";
        }
        String destination() {
            return role() + " · " + (person.leader ? "Leads " : "") + person.home;
        }
    }

    final Person subject;
    final int founder;
    final List<Stop> living = new ArrayList<>();
    private FamilyTrail(Person subject) {
        this.subject = subject;
        ArrayList<Person> ancestors = new ArrayList<>();
        Person root = subject;
        while (root.guardian != null) {
            ancestors.add(root);
            root = root.guardian;
        }
        founder = root.id;
        // Families are trees. Traverse the shortest paths first, carrying only
        // the edge we came from. A loss must not cut off surviving relatives.
        ArrayDeque<Stop> queue = new ArrayDeque<>();
        queue.add(new Stop(subject, 0, 0));
        while (!queue.isEmpty()) {
            Stop here = queue.removeFirst();
            Person p = here.person;
            if (p != subject && p.lost == 0) living.add(here);
            if (here.down == 0 && p.guardian != null)
                queue.add(new Stop(p.guardian, here.up + 1, 0));
            for (Person child : p.children) {
                if (here.down == 0 && here.up != 0 && child == ancestors.get(here.up - 1))
                    continue;
                queue.add(new Stop(child, here.up, here.down + 1));
            }
        }
    }
    static FamilyTrail from(FamilyBook book, int id) {
        if (book != null) for (Person p : book.people)
            if (p.id == id) return new FamilyTrail(p);
        return null;
    }
}
