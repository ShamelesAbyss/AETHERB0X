// SPDX-License-Identifier: Apache-2.0
//! Arrival is a normal sequence of recorded player actions. Only the initial
//! sites are chosen here. Food, movement, alliances and survival are simulated.
use super::{Command, Host, InspectionSubject, Journal, Receipt, World};
use aetherbox::{bestiary::Kind, civilizations::{worker_name, Culture}};
use std::fmt::Write;

pub(super) fn settle(world: &mut World, journal: &mut Journal) -> bool {
    let side = world.side();
    let mut sites = Vec::new();
    for y in 2..side-2 {
        for x in 2..side-2 {
            let Some(c) = world.cell(x,y) else {continue};
            if c.water_mu != 0 || c.ice_mu > 0 || c.vegetation_mu < 60 || c.temp_d10 > 400
                || c.burning || c.lava_mu > 0 || !c.material.is_solid() {continue;}
            let mut food = 0;
            let mut coast = 0;
            let mut rock = 0;
            for j in y-2..=y+2 { for i in x-2..=x+2 {
                let Some(n) = world.cell(i,j) else {continue};
                if n.water_mu > 32 { coast+=1; }
                else if n.material.is_foundation() { rock+=1; }
                else if n.vegetation_mu > 80 { food+=1; }
            }}
            let d = i32::from(x.abs_diff(side/2) + y.abs_diff(side/2));
            let score = food*3 + coast.min(4)*5 + rock.min(3)*4 - d;
            sites.push((score,x,y));
        }
    }
    sites.sort_unstable_by(|a,b| b.cmp(a));
    let mut homes: Vec<(u16,u16)> = Vec::new();
    let peoples = [Culture::Verdant, Culture::Stonekin, Culture::Emberborn, Culture::Dawnfolk];
    let sovereign = world.civilizations().dominion_law().is_some();
    for &culture in peoples.iter().take(if world.is_frontier(){4}else{3}) {
        let best = sites.iter().filter(|&&(_,x,y)| homes.iter()
            .all(|&(i,j)| x.abs_diff(i)+y.abs_diff(j)>=6))
            .max_by_key(|&&(s,x,y)| {
                if sovereign {
                    // Prefer separate river basins. Keep food and access to
                    // water relevant even on fragmented or arid maps.
                    let near = side / 4;
                    let far = side - near;
                    let (u,v) = [(near,near),(far,far),(far,near),(near,far)][homes.len()];
                    let walk = x.abs_diff(u)+y.abs_diff(v);
                    let crowd = homes.iter().map(|&(i,j)| (side/3).saturating_sub(
                        x.abs_diff(i)+y.abs_diff(j))).max().unwrap_or(0);
                    return s - 7*i32::from(walk) - 10*i32::from(crowd);
                }
                let spacing = homes.iter().map(|&(i,j)| (x.abs_diff(i)+y.abs_diff(j)).abs_diff(7))
                    .min().unwrap_or(0);
                s - 14*i32::from(spacing)
            });
        let Some(&(_,x,y)) = best else { break };
        if !matches!(journal.commit(world, Command::Found{x,y,culture}),Ok(Receipt::Found(_))) {
            return false;
        }
        homes.push((x,y));
    }
    if homes.len()<2 || (!world.civic_expansion()
        && journal.commit(world,Command::SetCivicExpansion(true)).is_err()) {return false;}
    let mut occupied = homes.clone();
    let area = u32::from(side).pow(2);
    for (k,kind) in Kind::ALL.into_iter().enumerate() {
        for n in 0..[5,3,8,3,3,2][k] {
            let start = (world.seed() as u32).wrapping_add(863*k as u32+677*n) % area;
            // Odd stride visits every tile on these power-of-two maps.
            for off in 0..area {
                let index = (start+off*103) % area;
                let (x,y) = ((index%u32::from(side)) as u16,(index/u32::from(side)) as u16);
                if occupied.contains(&(x,y)) || !world.cell(x,y).is_some_and(|c|kind.suitable(c)) {continue;}
                if matches!(journal.commit(world, Command::Spawn{x,y,kind}),Ok(Receipt::Spawn(_))) {
                    occupied.push((x,y));
                }
                break;
            }
        }
    }
    true
}

impl Host {
    pub(super) fn follow_position(&self, subject: InspectionSubject) -> Option<[u16; 2]> {
        use InspectionSubject::*;
        let w = &self.world;
        match subject {
            Bestiary(id) => w.bestiary().get(id).filter(|c| c.health>0).map(|c|[c.x,c.y]),
            Worker(id) => w.civilizations().workers().iter().find(|a|a.id==id && a.hp>0).map(|a|[a.x,a.y]),
            Field(id) => w.field()?.get(id).filter(|a|a.health()>0).map(|a|a.tile().into()),
            Exotic(id) => w.exotics()?.get(id).filter(|a|a.health>0).map(|a|[a.x,a.y]),
        }
    }

    pub(super) fn directory(&self) -> String {
        let civ = self.world.civilizations();
        let mut out = String::new();
        for t in civ.towns() {
            // Vacant sites keep their navigation key, even after the last resident leaves.
            let name = self.world.town_name(t.id).unwrap_or_default();
            let people = civ.population(t.id);
            if people == 0 {
                let _ = writeln!(out, "{}|{name}  ·  Vacant town site  ·  {}", t.id, t.culture.name());
            } else {
                let _ = writeln!(out, "{}|{name}  ·  {}  ·  {people} residents  ·  {} homes",
                    t.id, t.culture.name(), civ.house_count(t.id));
            }
        }
        // Stable IDs only. A dead worker must never transfer a watch to a replacement.
        let migrants:std::collections::BTreeMap<_,_>=civ.expeditions().map(|m|(m.worker_id,m)).collect();
        for a in civ.workers().iter().filter(|a| a.hp > 0) {
            let Some(t) = civ.towns().get(a.town as usize-1) else {continue};
            let crown = if civ.leader(t.id).is_some_and(|l| l.worker_id==a.id) {"  ·  Leader"} else {""};
            let duty=if let Some((to,commander))=civ.campaign_role(a.id) {
                format!("{} → #{to}",if commander{"Standard"}else{"Soldier"})
            }else if let Some(m)=migrants.get(&a.id){
                format!("Settler → {}, {}",m.destination.0,m.destination.1)
            }else if civ.is_hauling(a.id) {
                "Hauling".to_owned()
            }else{format!("{:?}",a.job)};
            let lineage=self.world.lineage(a.id).map_or(String::new(),|k|format!("  ·  {}",k.name()));
            let _=writeln!(out,"-{}|{}{lineage}  ·  {} {}  ·  {}{}",a.id,worker_name(a.id,t.culture),t.culture.name(),t.id,duty,crown);
            if out.len()>=30*1024 {break;}
        }
        out
    }

    pub(super) fn navigate(&mut self, pane: [u16; 2], key: i32) -> bool {
        let side=self.world.side();
        if key>0 {
            let Some(t) = self.world.civilizations().towns().iter().find(|t| t.id==key as u32) else {return false;};
            let tile=[t.x,t.y];
            self.following=None;
            self.camera(pane).focus(side,pane,tile,Some(14.));
        } else {
            let subject = if key==0 {
                self.selected_creature.map(InspectionSubject::Bestiary).or(self.auxiliary_watch)
            } else { Some(InspectionSubject::Worker(key.unsigned_abs())) };
            let Some(subject)=subject else {return false};
            let Some(tile)=self.follow_position(subject) else {return false;};
            self.following=Some(subject);
            self.camera(pane).focus(side,pane,tile,Some(8.));
        }
        true
    }
}
