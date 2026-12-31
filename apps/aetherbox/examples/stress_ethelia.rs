//! ETHELIA reference ecology stress qualification on the host, not a Vulkan
//! or live-game 10k-actor benchmark. Run: cargo run --release --example stress_ethelia
use eidolith::aegis_governor::AegisProfile;
use eidolith_ethelia::{
    blueprint::DietKind,
    ecosystem_sim::{ActiveEcoEntity, EcosystemRegime, EtheliaEcosystemWorld, SimLodLevel},
    taxonomy::mix64,
};
use std::{collections::BTreeMap, time::{Duration,Instant}};

const TARGET: u32 = 10_000;
const MATRIX_TICKS: u64 = 256;
const ACTIVE_REGIONS: usize = 4;
const ROTATE_EVERY: u64 = 16;
const ROOT_SEED: u64 = 0x00ae_7202_6001;
const MAX_REGIONS: usize = 256;
const MAX_ALLOWED_ACTIVE: usize = 256;

type Check<T> = Result<T, Box<dyn std::error::Error>>;

fn require(yes: bool, problem: &'static str) -> Check<()> {
    if yes {Ok(())} else {Err(problem.into())}
}

fn new_region(index: usize) -> EtheliaEcosystemWorld {
    EtheliaEcosystemWorld::with_config(mix64(ROOT_SEED ^ index as u64),AegisProfile::Balanced,
        EcosystemRegime::Normal,false)
}

fn anchors(region:&EtheliaEcosystemWorld)->BTreeMap<u64,ActiveEcoEntity> {
    region.active_entities.iter().filter(|v|v.is_named_or_rare)
        .chain(region.identity_vault.values()).map(|v|(v.id,v.clone())).collect()
}

// This witness adds timestamps, IDs, exact positions, and LOD records to the
// upstream scalar digest. It is a replay check, not a complete save codec or
// a claim of bitwise reproducibility across arbitrary compiler/platforms.
fn witness(rolling:u64,region:&EtheliaEcosystemWorld)->u64 {
    let mut h=mix64(rolling^region.seed^region.state_digest());
    let fields=[region.tick,region.lod as u64,u64::from(region.total_tracked_individuals()),
        region.extinctions.len() as u64,region.migrations.len() as u64];
    for word in fields {h=mix64(h^word);}
    for entity in region.active_entities.iter().chain(region.identity_vault.values()) {
        for word in [entity.id,entity.species_idx as u64,u64::from(entity.x.to_bits()),
            u64::from(entity.y.to_bits()),u64::from(entity.energy.to_bits()),
            u64::from(entity.trust_visitor.to_bits()),entity.rarity as u64] {h=mix64(h^word);}
    }
    for (&species,&units) in &region.aggregate_counts {h=mix64(h^((species as u64)<<32)^u64::from(units));}
    h
}

struct MatrixResult {
    digest:u64,
    regions:usize,
    roster:u32,
    named:usize,
    peak_active:usize,
    profile_steps_per_region:usize,
    per_tick:Vec<Duration>,
}

fn matrix()->Check<MatrixResult> {
    let per_region=new_region(0).total_tracked_individuals();
    require(per_region>0,"upstream normal model has no founding roster")?;
    let region_total=((TARGET-1)/per_region+1) as usize;
    require(region_total<=MAX_REGIONS,"actual engine roster cannot reach 10k inside the region cap")?;
    let mut regions:Vec<_>=(0..region_total).map(new_region).collect();
    let named=regions.iter().map(|r|anchors(r).len()).sum();
    let named_keys:Vec<_>=regions.iter().map(|r|anchors(r).into_keys().collect::<Vec<_>>()).collect();
    require(named>0,"upstream did not provide named/rare residents")?;
    for r in &mut regions {
        let snapshot=anchors(r);
        r.transition_lod(SimLodLevel::Level0Dormant);
        require(snapshot==anchors(r),"initial fold altered a preserved identity or its data")?;
    }
    let roster=per_region * region_total as u32;
    let profile_steps_per_region=AegisProfile::Balanced.ceilings().max_particles.min(256) as usize;
    require(per_region as usize<=profile_steps_per_region,
        "upstream per-region governor would skip an active individual's motion")?;
    let mut peak_active=0;
    let mut per_tick=Vec::with_capacity(MATRIX_TICKS as usize);
    let mut active_regions=Vec::<usize>::new();
    let mut h=0xa370_8ea6_1000_cafe;
    for tick in 0..MATRIX_TICKS {
        let t=Instant::now();
        if tick%ROTATE_EVERY==0 {
            for index in active_regions.drain(..) {
                let r=&mut regions[index];
                let last=anchors(r);
                r.transition_lod(SimLodLevel::Level0Dormant);
                require(last==anchors(r),"LOD fold changed the contents of a named/rare record")?;
            }
            let window=(tick/ROTATE_EVERY) as usize;
            let start=(window*17)%region_total;
            for offset in 0..ACTIVE_REGIONS {
                let index=(start+offset)%region_total;
                let r=&mut regions[index];
                let stored=anchors(r);
                r.transition_lod(if window%2==0 {
                    SimLodLevel::Level2ActiveIndividuals
                } else {SimLodLevel::Level3FullArtistic});
                require(stored==anchors(r),"LOD unfold changed the contents of a named/rare record")?;
                active_regions.push(index);
            }
        }
        let mut live=0;
        let mut active=0;
        for (index,r) in regions.iter_mut().enumerate() {
            r.step_tick();
            live+=r.total_tracked_individuals();
            active+=r.active_entities.len();
            require(r.extinctions.is_empty(),"normal reference guild unexpectedly became extinct")?;
            require(named_keys[index]==anchors(r).into_keys().collect::<Vec<_>>(),
                "a named/rare identity was lost among the subregions")?;
            require(r.total_tracked_individuals()==per_region,"individual roster count did not survive regional LOD")?;
            h=witness(h,r);
        }
        require(live==roster&&live>=TARGET,"tracked roster count fell below qualification")?;
        require(active<=MAX_ALLOWED_ACTIVE,"active entity cap exceeded")?;
        peak_active=peak_active.max(active);
        per_tick.push(t.elapsed());
    }
    Ok(MatrixResult {digest:h,regions:region_total,roster,named,peak_active,profile_steps_per_region,per_tick})
}

fn verify_closure_and_recolonization()->Check<()> {
    // Separately verify a closed reference ecosystem. This deliberately does
    // not claim that migration automatically removes an upstream region's
    // creatures or that the aggregate guild population is the 10k roster.
    let mut model=EtheliaEcosystemWorld::with_config(ROOT_SEED,AegisProfile::Balanced,
        EcosystemRegime::CatastrophicCollapse{start_tick:1},false);
    for _ in 0..1200 {model.step_tick();}
    let guilds=|r:&EtheliaEcosystemWorld| [r.pollinator_pop,r.herbivore_pop,r.myco_pop,
        r.lithovore_pop,r.scavenger_pop,r.predator_pop];
    require(guilds(&model)==[0.0;6],"catastrophic source closure did not extinguish all guilds")?;
    model.regime=EcosystemRegime::Normal;
    for _ in 0..128 {model.step_tick();}
    require(guilds(&model)==[0.0;6],"closed ecology revived without a donor")?;
    let mut declared_external_donor=5u32;
    let dispatched=3;
    let credited=model.recolonize_from_neighbor(DietKind::Herbivore,dispatched as f32,(-1,0))?;
    require(credited==dispatched&&model.herbivore_pop==3.0,"the acknowledged donor transfer disagrees")?;
    declared_external_donor=declared_external_donor.checked_sub(credited).ok_or("unfunded donor")?;
    require(declared_external_donor==2 && model.migrations.len()==1
        && model.migrations[0].source_region==(-1,0),"missing conserved donor acknowledgement")?;
    Ok(())
}

fn peak_rss_kib()->Option<u64> {
    // Linux optional metric; allocator bytes/render/GPU telemetry are not claimed.
    std::fs::read_to_string("/proc/self/status").ok()?.lines().find_map(|line|
        line.strip_prefix("VmHWM:")?.split_whitespace().next()?.parse().ok())
}

fn main()->Check<()> {
    let mut first=matrix()?;
    let replay=matrix()?;
    require(first.digest==replay.digest,"independent seeded stress runs differ")?;
    require(first.roster==replay.roster&&first.named==replay.named&&first.peak_active==replay.peak_active,
        "independent stress runs differ in population/LOD counters")?;
    verify_closure_and_recolonization()?;
    first.per_tick.sort_unstable();
    let n=first.per_tick.len();
    let us=|i:usize|first.per_tick[i].as_secs_f64()*1_000_000.0;
    let rss=peak_rss_kib().map_or("null".to_owned(),|v|v.to_string());
    println!(concat!(
        "{{\"gate\":\"ETHELIA_REFERENCE_10K\",\"regions\":{},\"roster\":{},",
        "\"named_keys_region_scoped\":{},\"max_active_individuals\":{},\"active_hard_limit\":{},",
        "\"profile_per_region_motion_budget\":{},\"matrix_ticks\":{},",
        "\"same_host_replay\":true,\"witness_hex\":\"{:016x}\",\"closed_guild_no_respawn\":true,",
        "\"explicit_donor_before\":5,\"explicit_donor_after\":2,",
        "\"observed_host_qualification_tick_us\":{{\"p50\":{:.1},\"p95\":{:.1},\"max\":{:.1}}},",
        "\"linux_process_peak_rss_kib\":{},\"build\":\"{}\",",
        "\"vulkan_or_device_measurement\":false}}"),
        first.regions,first.roster,first.named,first.peak_active,MAX_ALLOWED_ACTIVE,
        first.profile_steps_per_region,MATRIX_TICKS,first.digest,us((n-1)/2),us((n-1)*95/100),us(n-1),
        rss,if cfg!(debug_assertions) {"debug-example"} else {"optimized-example"});
    Ok(())
}
