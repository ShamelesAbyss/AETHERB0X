// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import com.shamelessabyss.aetherbox.FamilyBook.Person;
import com.shamelessabyss.aetherbox.FamilyBook.Memory;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;

/** Geography of one stitch. The source is one immutable ABK2 register.
 * Neither a town name nor two visually identical stitches imply a link. */
final class PatternAtlas {
    static final class Town {
        final int id;
        final String name;
        final List<Person> living = new ArrayList<>();
        int taught, local;
        Memory departure, arrival;
        Person origin;

        Town(int id, String name) { this.id=id; this.name=name; }

        String title() {
            return name+"  ·  "+(living.isEmpty()?"No living carriers":
                    living.size()==1?"1 carrier":living.size()+" carriers");
        }
        String detail() {
            String line=taught==0?"No local adoptions in this line":
                    "Adopted here · "+taught+"   /   Still here · "+local;
            if (living.isEmpty()) {
                if (departure==null) return line+"\nNo departure survives in the record.";
                return line+"\nTick "+departure.tick+" · "+departure.account();
            }
            if (arrival!=null) line+="\nTick "+arrival.tick+" · "+arrival.account();
            return line;
        }
        Person witness() {
            if(!living.isEmpty())return living.get(0);
            return departure!=null ? departure.subject : origin;
        }
    }

    final Person root;
    final List<Town> stops;
    final int omitted;
    int reach, depth, similar;
    private final TreeMap<Integer,Town> byId = new TreeMap<>();

    private Town town(int id, String name) {
        Town t=byId.get(id);
        if(t==null){t=new Town(id,name);byId.put(id,t);}
        return t;
    }

    PatternAtlas(FamilyBook book, Person person) {
        root=person.root;
        omitted=book.omitted;
        String motif=WovenBand.name(root);
        boolean[] anywhere=new boolean[256];
        for(Person p:book.people) {
            if(p.lost==0 && !anywhere[p.homeId] && WovenBand.name(p.root).equals(motif)){
                anywhere[p.homeId]=true;
                similar++;
            }
            if(p.root!=root)continue;
            Town birthplace=town(p.originId,p.origin);
            if(birthplace.origin==null)birthplace.origin=p;
            if(p.guardian!=null)birthplace.taught++;
            if(p.lost!=0)continue;
            Town home=town(p.homeId,p.home);
            if(home.living.isEmpty())reach++;
            home.living.add(p);
            if(p.guardian!=null&&home==birthplace)home.local++;
            depth=Math.max(depth,p.generation+1);
        }
        // FamilyBook history has already been reversed to newest first.
        for(Memory event:book.history) {
            if(event.subject==null||event.subject.root!=root)continue;
            if(event.kind==Memory.FOUNDED||event.kind==Memory.LANDED){
                Town from=town(event.fromId,event.from);
                if(from.departure==null)from.departure=event;
                Town to=town(event.townId,event.town);
                if(to.arrival==null)to.arrival=event;
                if(to.origin==null)to.origin=event.subject;
            } else if(event.kind==Memory.LOSS) {
                Town place=town(event.townId,event.town);
                if(place.departure==null)place.departure=event;
            }
        }
        stops=new ArrayList<>(byId.size());
        for(Town t:byId.values())if(!t.living.isEmpty())stops.add(t);
        for(Town t:byId.values())if(t.living.isEmpty())stops.add(t);
    }

    String heading() {
        String label=WovenBand.name(root)+" · "+root.title()+"\n";
        label+=reach==0?"No living branch remains.":"Towns carrying this line · "+reach+
                "\nDeepest living generation · "+depth;
        if(similar>reach)label+="\nSame pattern, other lines only · "+(similar-reach)+
                (similar-reach==1?" town":" towns");
        if(omitted>0)label+="\nEarlier journeys may be missing.";
        return label;
    }
}
