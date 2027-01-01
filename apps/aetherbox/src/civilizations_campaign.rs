// SPDX-License-Identifier: Apache-2.0
//! Frontier councils share reports of reachable territory. Orders commit
//! living workers and food. The renderer only reads the resulting roster.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

type Pair=(u32,u32);
fn pair(a:u32,b:u32)->Pair{(a.min(b),a.max(b))}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CampaignPhase { Muster, March, Hold, Return }

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Campaign {
    pub origin:u32,
    pub target:u32,
    pub ruler:u32,
    pub objective:Tile,
    pub cause:DisputeCause,
    pub ordered:u64,
    pub phase:CampaignPhase,
    pub roster:Vec<u32>,
    pub food:u16,
    pub first_contact:Option<u64>,
    pub mustered:usize,
    route:Vec<Tile>,
    cursor:usize,
    stalled:u8,
}

#[derive(Default)]
pub(super) struct Councils {
    pub(super) peaceful:bool,
    contacts:BTreeSet<Pair>,
    claims:BTreeMap<Pair,u16>,
    pub(super) armies:Vec<Campaign>,
    roles:BTreeMap<u32,(u32,bool)>,
    cooldown:BTreeMap<Pair,u64>,
    orders:u64,
    finishes:u64,
}

impl Civilizations {
    pub fn campaign_role(&self,id:u32)->Option<(u32,bool)>{
        self.councils.roles.get(&id).copied()
    }
    pub fn campaigns(&self)->&[Campaign]{&self.councils.armies}
    pub fn campaign_counts(&self)->(u64,u64){(self.councils.orders,self.councils.finishes)}
    pub fn knows(&self,a:u32,b:u32)->bool{self.councils.contacts.contains(&pair(a,b))}
    pub fn peaceful(&self)->bool{self.councils.peaceful}
    pub(crate) fn founding_peace(&mut self){self.councils.peaceful=true;}
}

// Breadth-first search supplies a deterministic route certificate. No
// diagonal movement and no crossing fire, deep water or a lava bed.
fn route(side:u16,start:Tile,end:Tile,traits:Traits,terrain:&impl Fn(u16,u16)->Option<EntropyCell>)->Option<Vec<Tile>>{
    let mut parent=BTreeMap::from([(start,start)]);
    let mut open=VecDeque::from([start]);
    while let Some(p)=open.pop_front(){
        if p==end{
            let mut back=vec![p];
            let mut at=p;
            while at!=start{at=parent[&at];back.push(at);}
            back.reverse();
            return Some(back)
        }
        if parent.len()>=1024{break;}
        for (dx,dy) in [(1i16,0i16),(0,1),(-1,0),(0,-1)]{
            let (Some(x),Some(y))=(p.0.checked_add_signed(dx),p.1.checked_add_signed(dy)) else{continue};
            if x>=side||y>=side||parent.contains_key(&(x,y))||!terrain(x,y).is_some_and(|c|safe(&c,traits)){continue;}
            parent.insert((x,y),p);
            open.push_back((x,y));
        }
    }
    None
}

impl Councils {
    pub(super) fn hash(&self,mut mix:impl FnMut(u64)){
        mix(self.peaceful as u64);mix(self.orders);mix(self.finishes);
        for &(a,b) in &self.contacts{mix(a.into());mix(b.into());}
        for (&(a,b),&n) in &self.claims{mix(a.into());mix(b.into());mix(n.into());}
        for (&(a,b),&tick) in &self.cooldown{mix(a.into());mix(b.into());mix(tick);}
        for army in &self.armies{
            mix(army.origin.into());mix(army.target.into());mix(army.ruler.into());mix(army.ordered);
            mix(army.cause as u64);mix(army.phase as u64);mix(army.food.into());mix(army.cursor as u64);
            mix(army.first_contact.unwrap_or(0));mix(army.mustered as u64);mix(army.stalled.into());
            for &member in &army.roster{mix(member.into());}
            for &(x,y) in &army.route{mix((u64::from(x)<<16)|u64::from(y));}
        }
    }
}
