// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.FamilyBook.Person;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Each adoption passes on the guardian's patterns and adds one new stitch.
 * Collect the whole surviving weave by following its carriers on the map.
 * Only the player remembers visits. No journal events are written.
 */
final class HouseholdCloth {
    /** Owner thread only. Worker numbers are stable within a single world.
     * Remember numbers rather than retaining old family snapshots. */
    static final class Visits {
        private long revision;
        private final Set<Integer> ids = new HashSet<>();

        void visit(long world, int resident) {
            if (revision != world) {
                ids.clear();
                revision = world;
            }
            ids.add(resident);
        }

        HouseholdCloth open(long world, FamilyTrail trail) {
            if (trail.subject.lost == 0) visit(world, trail.subject.id);
            return new HouseholdCloth(trail, world == revision ? ids : java.util.Collections.emptySet());
        }
    }

    final FamilyTrail trail;
    final List<Person> stitches = new ArrayList<>();
    final int woven, towns, focus;
    private final HashMap<Person, Integer> gains = new HashMap<>();

    private HouseholdCloth(FamilyTrail trail, Set<Integer> visits) {
        this.trail = trail;
        Person root = trail.subject;
        while (root.guardian != null) root = root.guardian;
        if (root.lost == 0 || root.livingDescendants > 0) stitches.add(root);
        Set<Integer> homes = new HashSet<>();
        int position = 0;
        // Group the cloth by generation. Keep lost guardians whenever a living
        // branch can still pass their stitch on, even after the event log rolls.
        for (int i = 0; i < stitches.size(); i++) {
            Person p = stitches.get(i);
            if (p == trail.subject) position = i;
            if (p.lost == 0) homes.add(p.homeId);
            for (Person child : p.children)
                if (child.lost == 0 || child.livingDescendants > 0) stitches.add(child);
        }
        towns = homes.size();
        focus = position;

        // Two linear passes avoid a fresh ancestor walk for every row. A visit
        // reveals that person's lineage, never a sibling's private pattern.
        for (int i = stitches.size() - 1; i >= 0; i--) {
            Person p = stitches.get(i);
            if (visits.contains(p.id) || gains.containsKey(p)) {
                gains.put(p, 0);
                if (p.guardian != null) gains.put(p.guardian, 0);
            }
        }
        woven = gains.size();
        for (Person p : stitches)
            if (!gains.containsKey(p))
                gains.put(p, p.guardian == null ? 1 : 1 + gains.get(p.guardian));
    }

    int gain(Person p) { return gains.get(p); }
    boolean complete() { return woven > 0 && woven == stitches.size(); }

    String progress() {
        if (stitches.isEmpty()) return "No living carriers";
        String where = towns + (towns == 1 ? " town" : " towns");
        return (complete() ? "Cloth complete" : "Family loom") + " · " + woven + " / "
                + stitches.size() + " · " + where;
    }

    String story(int index) {
        Person p = stitches.get(index);
        String place = p.lost != 0 ? "Lost in year " + p.lost
                : p.originId == p.homeId ? "In " + p.home : p.origin + " → " + p.home;
        String inherited = p.guardian == null ? "First stitch in " + p.origin
                : "Passed down by " + p.guardian.title();
        return p.title() + " · " + (gain(p) == 0 ? WovenBand.name(p) : "Unwoven")
                + "\n" + inherited + "\nGeneration " + (p.generation + 1) + " · " + place;
    }
}
