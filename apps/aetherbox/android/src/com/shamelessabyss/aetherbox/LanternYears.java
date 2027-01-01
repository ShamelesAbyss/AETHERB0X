// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.FamilyBook.Memory;
import com.shamelessabyss.aetherbox.FamilyBook.Person;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

/** Work backwards from known homes. Only continuous recorded changes can
 * move the clock. A vacancy says nothing about whether the old leader died. */
final class LanternYears {
    final List<PatternAtlas.Town> towns = new ArrayList<>();
    final List<Memory> changes = new ArrayList<>();
    final int[] present = new int[256];
    final boolean truncated;
    final Person root;
    private final int[] now = new int[256];
    private int step;

    LanternYears(FamilyBook book, PatternAtlas atlas) {
        root=atlas.root;
        truncated=book.omitted>0;
        towns.addAll(atlas.stops);
        Collections.sort(towns,(a,b)->Integer.compare(a.id,b.id));
        for(PatternAtlas.Town t:towns) now[t.id]=t.living.size();
        for(Memory e:book.history)
            if(e.kind!=Memory.LEADER && e.subject!=null && e.subject.root==root)
                changes.add(e);
        Collections.reverse(changes);
        // Reject a partial or inconsistent reconstruction, even if the
        // register itself can still be read. Never show a negative count.
        int[] counts=now.clone();
        for(int n=changes.size()-1;n>=0;n--) {
            Memory e=changes.get(n);
            undo(e,counts);
            if(counts[e.townId]<0){changes.clear();break;}
        }
        seek(changes.size());
    }

    private static void undo(Memory e,int[] counts) {
        counts[e.townId]+=e.kind==Memory.LOSS ? 1 : -1;
        if(e.fromId!=0)counts[e.fromId]++;
    }

    // Reconstruct at most 8192 changes across twelve stops. A frame does
    // not require copying or rebuilding the family tree.
    void seek(int requested) {
        step=Math.max(0,Math.min(changes.size(),requested));
        System.arraycopy(now,0,present,0,now.length);
        for(int n=changes.size()-1;n>=step;n--)undo(changes.get(n),present);
    }
    int position() { return step; }
    Memory event() { return step==0?null:changes.get(step-1); }
    int carriers() { return Arrays.stream(present).sum(); }
    String when() {
        if(step==0)return truncated ? "Before the retained events" : "Before the first family change";
        return event().date();
    }
    String account() {
        if(step==0)return truncated ? "Earlier events have left the town record." :
                "Each lit house marks a town with at least one living member of this line.";
        return event().account();
    }
    String key() {
        StringBuilder text=new StringBuilder();
        for(PatternAtlas.Town t:towns) {
            if(text.length()>0)text.append("     ");
            text.append(present[t.id]==0?"◇\u00a0":"◆\u00a0")
                    .append(t.name.replace(' ','\u00a0')).append("\u00a0·\u00a0").append(present[t.id]);
        }
        return text.toString();
    }
}
