// SPDX-License-Identifier: Apache-2.0
use super::World;
use aetherbox::civilizations::Relation;
use std::collections::BTreeSet;

pub(super) fn summary(world:&World)->String {
    let civ=world.civilizations();
    let live:Vec<_>=civ.towns().iter().filter(|t|t.residents>0).collect();
    let capitals:BTreeSet<_>=live.iter().map(|t|world.capital_of(t.id)).collect();
    let (births,losses,_,trades,declarations)=world.civic_totals();
    let contacts=civ.known_pairs();
    let mut wars=0;
    for (i,a) in live.iter().enumerate(){
        for b in &live[i+1..]{
            wars+=usize::from(civ.relation(a.id,b.id)==Some(Relation::War));
        }
    }
    let food:u64=live.iter().map(|t|u64::from(t.food)).sum();
    let sites=civ.buildings().iter().filter(|b|b.stage.is_some()).count();
    let homes=if world.is_frontier(){civ.buildings().len()-sites}
        else {live.iter().map(|t|t.houses as usize).sum()};
    format!("tick={} people={} homes={} sites={} towns={} realms={} food={} fields={} roads={} caravans={} ships={} wars={} births={} losses={} contacts={} trades={} declarations={} armies={} orders={} returns={}",
            world.tick(),civ.workers().iter().filter(|w|w.hp>0).count(),homes,sites,live.len(),capitals.len(),
            food,civ.fields().len(),civ.lanes().len(),civ.caravans().len(),civ.voyages().len(),wars,
            births,losses,contacts,trades,declarations,civ.campaigns().len(),civ.campaign_counts().0,civ.campaign_counts().1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{ab_android_create_sized,ab_android_destroy,own,Journal};
    use std::{fs,io::Write,path::PathBuf,time::Instant};

    // Android game code, no renderer and no wall-clock pacing. Keep failed
    // starts in the table. Only the ordinary world picker issues commands.
    #[test]
    #[ignore="set AETHERBOX_CENSUS to a fresh directory on a build volume"]
    fn ordinary_worlds(){
        let dir=PathBuf::from(std::env::var_os("AETHERBOX_CENSUS").unwrap());
        fs::create_dir(&dir).unwrap();
        let limit=std::env::var("AETHERBOX_OBSERVE_TICKS").ok().and_then(|s|s.parse().ok()).unwrap_or(384u64);
        let worlds=[(9181,9),(7433,0),(241,1),(4507,3),(1729,9),(13,2),(97,0),(2027,4),(713,1),(31415,9),(31,3),(6103,0)];
        let mut report=fs::File::create_new(dir.join("census.txt")).unwrap();
        for &(seed,preset) in &worlds{
            let p=ab_android_create_sized(seed,0x700|preset,false,64);
            if p.is_null(){
                writeln!(report,"seed={seed} terrain={preset} rejected").unwrap();
                continue;
            }
            // SAFETY: created on this thread, single exclusive reader.
            let host=unsafe{own(p).unwrap()};
            let mut first=[0u64;6];
            let mut peak=[0usize;3];
            let initial=host.world.civilizations().towns().len();
            let mut micros=Vec::new();
            let mut probe=0;
            for tick in 0..=limit{
                if tick!=0{
                    let clock=Instant::now();
                    host.journal.advance(&mut host.world).unwrap();
                    micros.push(clock.elapsed().as_micros());
                }
                let w=&host.world;
                let c=w.civilizations();
                let (_,_,_,_,wars)=w.civic_totals();
                let contacts=c.known_pairs();
                let strikes=c.events().any(|e|e.kind==aetherbox::civilizations::EventKind::Strike);
                let counts=[c.towns().iter().filter(|t|t.residents>0).count(),c.workers().len(),c.voyages().len()];
                for (a,b) in peak.iter_mut().zip(counts){*a=(*a).max(b);}
                let house=c.towns().iter().any(|t|t.houses>1);
                for (a,b) in first.iter_mut().zip([house,c.towns().len()>initial,contacts>0,wars>0,strikes,w.migration_status().is_some()]){
                    if b && *a==0 && tick!=0{*a=tick;}
                }
                if tick%64==0 || tick==limit || c.campaigns().iter().any(|a|a.ordered==tick || a.first_contact==Some(tick)){
                    writeln!(report,"seed={seed} terrain={preset} {}",summary(w)).unwrap();
                }
                if seed==9181 {
                    for a in c.campaigns(){
                        let positions:Vec<_>=c.workers().iter().filter(|v|a.roster.contains(&v.id)).map(|v|(v.id,v.x,v.y,v.hp)).collect();
                        writeln!(report,"column tick={tick} {}->{} ruler={} cause={:?} {:?} food={} citizens={positions:?} strike={:?}",a.origin,a.target,a.ruler,a.cause,a.phase,a.food,a.first_contact).unwrap();
                    }
                }
                if seed==9181 && tick==0 {fs::write(dir.join("baseline.abj"),host.journal.encode()).unwrap();}
                if tick>0 && probe==0 && (strikes||w.migration_status().is_some()||tick==limit) && seed==9181{
                    probe=tick;
                    let saved=host.journal.encode();
                    fs::write(dir.join("reopen.abj"),&saved).unwrap();
                    let (restored,copy)=Journal::reopen(&saved).unwrap();
                    assert_eq!(restored.encode(),saved);
                    assert_eq!(copy.canonical_bytes().unwrap(),w.canonical_bytes().unwrap());
                }
            }
            micros.sort_unstable();
            writeln!(report,"seed={seed} first_home_colony_contact_war_strike_migration={first:?} peaks_town_people_ships={peak:?} host_step_us_p50_p95_p99={:?} replay_at={probe}",
                [50,95,99].map(|q|micros[(micros.len()-1)*q/100])).unwrap();
            unsafe{ab_android_destroy(p);}
        }
    }
}
