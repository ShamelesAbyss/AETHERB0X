//! Illuminated Natural History specimen cards, bone overlays, swatch bars,
//! and the self-contained offline interactive HTML5/Canvas/WebAudio Discovery
//! Observatory generator (Demonstration G).

use crate::behavior::PersonalityVector;
use crate::blueprint::ExpressedOrganism;
use crate::chroma_bio::CustomBioPalette;
use crate::locomotion::PosedCreature;
use eidolith_prometheus::math::{Mat3, Quat, Vec3};
use eidolith_prometheus::png::ImageRgba;

/// Render an orthographic skeletal + joint overlay matching `bake_creature_ortho`.
pub fn draw_skeleton_overlay(
    pose: &PosedCreature,
    eye: Vec3,
    target: Vec3,
    world_span: f32,
    yaw_rad: f32,
    size: usize,
    bg: [u8; 4],
) -> ImageRgba {
    let mut img = ImageRgba::new(size, size, bg);
    let basis = Mat3::look_at(eye, target, Vec3::Y);
    let rot = Quat::from_axis_angle(Vec3::Y, yaw_rad);
    let proj = |wp: Vec3| -> (i32, i32) {
        let p = rot.rotate_vec(Vec3::new(wp.x - pose.root_world_x, wp.y, wp.z));
        let rel = p - target;
        let x = ((rel.dot(basis.right) / world_span + 0.5) * size as f32).round() as i32;
        let y = ((0.5 - rel.dot(basis.up) / world_span) * size as f32).round() as i32;
        (x, y)
    };
    // Subtle ground line
    let g0 = proj(Vec3::new(pose.root_world_x - 0.8, 0.0, 0.0));
    let g1 = proj(Vec3::new(pose.root_world_x + 0.8, 0.0, 0.0));
    img.draw_line(g0.0, g0.1, g1.0, g1.1, [82, 74, 58, 255]);
    for &(a, b) in &pose.bone_segments {
        let (x0, y0) = proj(a);
        let (x1, y1) = proj(b);
        img.draw_line(x0, y0, x1, y1, [92, 236, 224, 255]);
        img.fill_circle(x0, y0, 1, [252, 218, 120, 255]);
        img.fill_circle(x1, y1, 1, [252, 218, 120, 255]);
    }
    img
}

/// Render an illuminated archival natural-history specimen card (`340 x 216`).
pub fn render_specimen_card(
    org: &ExpressedOrganism,
    sprite: &ImageRgba,
    skel: &ImageRgba,
    pal: &CustomBioPalette,
) -> ImageRgba {
    let w = 340usize;
    let h = 216usize;
    let mut card = ImageRgba::new(w, h, [16, 18, 28, 255]);
    card.stroke_rect(0, 0, w, h, [96, 114, 146, 255]);
    card.stroke_rect(2, 2, w - 4, h - 4, [52, 62, 84, 255]);

    // Header bar
    card.fill_rect(4, 4, w - 8, 24, [24, 28, 44, 255]);
    let title = org.blueprint.names.common_name.to_ascii_uppercase();
    let title_cut = &title[..title.len().min(22)];
    card.draw_text(10, 9, title_cut, 1, [244, 230, 184, 255]);
    let rarity = org.blueprint.rarity.name().to_ascii_uppercase();
    card.draw_text(w - rarity.len() * 6 - 10, 9, &rarity, 1, [118, 242, 228, 255]);
    let bin = org.blueprint.names.binomial_name.to_ascii_uppercase();
    card.draw_text(10, 19, &bin[..bin.len().min(36)], 1, [152, 178, 206, 255]);

    // Portrait frame (left column, max 108x108)
    let p_sc = 2usize;
    let pf_size = (sprite.width * p_sc).min(112) + 6;
    card.fill_rect(10, 34, pf_size, pf_size, [22, 24, 38, 255]);
    card.stroke_rect(10, 34, pf_size, pf_size, [84, 102, 132, 255]);
    card.blit_scaled(13, 37, sprite, p_sc);

    // Skeleton mini-box directly under portrait
    let sk_y = 38 + pf_size;
    let sk_w = 56usize;
    let sk_h = 46usize;
    card.fill_rect(10, sk_y, sk_w, sk_h, [14, 18, 28, 255]);
    card.stroke_rect(10, sk_y, sk_w, sk_h, [70, 94, 118, 255]);
    for y in 0..sk_h.saturating_sub(4) {
        for x in 0..sk_w.saturating_sub(4) {
            let sx = x * skel.width / sk_w.saturating_sub(4).max(1);
            let sy = y * skel.height / sk_h.saturating_sub(4).max(1);
            card.set(12 + x, sk_y + 2 + y, skel.get(sx.min(skel.width - 1), sy.min(skel.height - 1)));
        }
    }
    // Compact OKLab palette swatches right next to skeleton box (staying strictly inside left column!)
    let sw_x = 70usize;
    card.draw_text(sw_x, sk_y + 2, "PALETTE", 1, [176, 198, 218, 255]);
    for i in 0..12 {
        let c = pal.colors[(i * 2) % pal.colors.len()];
        let sx = sw_x + (i % 4) * 10;
        let sy = sk_y + 13 + (i / 4) * 10;
        card.fill_rect(sx, sy, 8, 8, [c[0], c[1], c[2], 255]);
    }

    // Telemetry & personality bars strictly in right column (zero overlap!)
    let rx = 136usize;
    let lines = [
        format!("CLADE: {}", org.blueprint.plan.short_label()),
        format!("KING:  {}", org.blueprint.kingdom.short_label()),
        format!("STAGE: {}", org.blueprint.stage.short_label()),
        format!("DIET:  {}", org.diet.name().to_ascii_uppercase()),
        format!("LOCO:  {}", org.locomotion.name().to_ascii_uppercase()),
        format!("MASS:  {:.1} KG", org.mass_kg),
        format!("GAIT:  {:.2} HZ", org.stride_freq_hz),
    ];
    for (i, line) in lines.iter().enumerate() {
        let cut = &line[..line.len().min(32)];
        card.draw_text(rx, 36 + i * 10, cut, 1, [212, 226, 238, 255]);
    }

    let pers = PersonalityVector::from_organism(org);
    let bars = [
        ("CUR", pers.curiosity, [92u8, 232, 220]),
        ("CAU", pers.caution, [242, 198, 102]),
        ("SOC", pers.sociability, [132, 196, 252]),
        ("AGG", pers.aggression, [242, 108, 118]),
        ("PLY", pers.playfulness, [176, 236, 128]),
        ("INT", pers.intelligence, [202, 138, 252]),
    ];
    let by0 = 114usize;
    for (i, (lbl, val, col)) in bars.iter().enumerate() {
        let y = by0 + i * 13;
        card.draw_text(rx, y + 1, lbl, 1, [178, 196, 214, 255]);
        card.fill_rect(rx + 24, y, 134, 8, [26, 32, 48, 255]);
        let fw = (val.clamp(0.0, 1.0) * 132.0).round() as usize;
        card.fill_rect(rx + 25, y + 1, fw, 6, [col[0], col[1], col[2], 255]);
        let pct = format!("{:3}%", (val * 100.0).round() as u32);
        card.draw_text(rx + 164, y + 1, &pct, 1, [218, 228, 240, 255]);
    }
    card.draw_text(
        10,
        h - 11,
        &format!("ID: {} | SEED: {}", org.blueprint.names.species_code, org.blueprint.key.world_seed),
        1,
        [136, 158, 184, 255],
    );
    card
}

/// Build the self-contained offline interactive HTML5/Canvas/WebAudio Discovery Observatory.
pub fn build_interactive_observatory_html(sample_catalog_json: &str) -> String {
    let mut html = String::with_capacity(28_000);
    html.push_str(
r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>EIDOLITH — Operation Ethelia Discovery Observatory</title>
<style>
  :root {
    --bg: #0c0e17; --panel: #141827; --border: #2c3756;
    --gold: #f2d98d; --cyan: #63f0dc; --violet: #b785f8; --text: #dde7f5; --muted: #8ea3c2;
  }
  * { box-sizing: border-box; font-family: 'Segoe UI', system-ui, monospace; }
  body { margin: 0; background: radial-gradient(circle at top, #181d33, var(--bg)); color: var(--text); }
  header { padding: 18px 28px; border-bottom: 1px solid var(--border); display: flex; justify-content: space-between; align-items: center; }
  h1 { margin: 0; font-size: 20px; letter-spacing: 0.14em; color: var(--gold); }
  .tag { font-size: 12px; color: var(--cyan); border: 1px solid #2b6f6a; padding: 4px 10px; border-radius: 999px; }
  main { display: grid; grid-template-columns: 320px 1fr 300px; gap: 16px; padding: 18px 24px; max-width: 1500px; margin: 0 auto; }
  @media (max-width: 1050px) { main { grid-template-columns: 1fr; } }
  .card { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px; }
  .card h2 { margin: 0 0 12px; font-size: 13px; letter-spacing: 0.1em; color: var(--gold); text-transform: uppercase; }
  canvas { width: 100%; height: 420px; background: #0a0d16; border: 1px solid var(--border); border-radius: 8px; display: block; }
  label { display: flex; justify-content: space-between; font-size: 12px; color: var(--muted); margin: 8px 0 2px; }
  input[type=range], input[type=number], select { width: 100%; background: #0e1220; color: var(--text); border: 1px solid var(--border); border-radius: 6px; padding: 6px; }
  button { background: #1e2d48; color: var(--cyan); border: 1px solid #35677a; border-radius: 6px; padding: 8px 12px; cursor: pointer; font-weight: 600; }
  button:hover { background: #263f61; }
  .btn-row { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 10px; }
  .stat { display: flex; justify-content: space-between; font-size: 12px; padding: 4px 0; border-bottom: 1px dashed #222b44; }
  .swatch-row { display: flex; gap: 4px; margin-top: 8px; flex-wrap: wrap; }
  .sw { width: 22px; height: 22px; border-radius: 4px; border: 1px solid rgba(255,255,255,0.2); }
  pre { background: #0a0d16; border: 1px solid var(--border); border-radius: 6px; padding: 10px; font-size: 11px; overflow: auto; max-height: 220px; color: #b7d7f4; }
</style>
</head>
<body>
<header>
  <div>
    <h1>EIDOLITH // OPERATION ETHELIA — THE INFINITE BESTIARY</h1>
    <div style="font-size:12px;color:var(--muted);margin-top:4px;">Interactive Natural History Observatory · Zero external runtime dependencies · Deterministic procedural synthesis</div>
  </div>
  <span class="tag">ethelia-0.8.0-rc1</span>
</header>
<main>
  <section class="card">
    <h2>Discovery Controls</h2>
    <label>World Seed <span id="seedLabel">20261230</span></label>
    <input id="seedInput" type="number" value="20261230" />
    <label>Species Ordinal <span id="spLabel">0</span></label>
    <input id="spInput" type="number" value="0" min="0" />
    <label>Kingdom</label>
    <select id="kingdomSel"></select>
    <label>Bauplan (16 Anatomies)</label>
    <select id="planSel"></select>
    <label>Developmental Stage</label>
    <select id="stageSel"></select>
    <label>Primary Hue <span id="hueVal">276°</span></label>
    <input id="hueSlider" type="range" min="0" max="360" value="276" />
    <label>Accent Hue <span id="accVal">174°</span></label>
    <input id="accSlider" type="range" min="0" max="360" value="174" />
    <label>Bioluminescence <span id="glowVal">0.85</span></label>
    <input id="glowSlider" type="range" min="0" max="1" step="0.01" value="0.85" />
    <label>Body Scale <span id="scaleVal">1.00</span></label>
    <input id="scaleSlider" type="range" min="0.5" max="1.8" step="0.05" value="1.0" />
    <label>Curiosity / Gait Bounce <span id="curVal">0.72</span></label>
    <input id="curSlider" type="range" min="0" max="1" step="0.01" value="0.72" />
    <div class="btn-row">
      <button id="randBtn">Discover Random</button>
      <button id="voiceBtn">Play Voice (WebAudio)</button>
      <button id="mutBtn">Mutate Offspring</button>
      <button id="expBtn">Export Blueprint</button>
    </div>
    <h2 style="margin-top:16px;">Curated Species Library</h2>
    <select id="presetSel"></select>
  </section>

  <section class="card">
    <h2 id="specimenTitle">Live Articulated Anatomy & CPG Locomotion Stage</h2>
    <canvas id="stage" width="760" height="420"></canvas>
    <div style="display:flex;gap:14px;font-size:12px;color:var(--muted);margin-top:8px;">
      <label style="gap:6px;"><input id="showSkel" type="checkbox" checked /> Skeleton &amp; IK</label>
      <label style="gap:6px;"><input id="showGlow" type="checkbox" checked /> Bioluminescence</label>
      <label style="gap:6px;"><input id="playAnim" type="checkbox" checked /> Animate CPG Gait</label>
    </div>
    <div class="swatch-row" id="swatches"></div>
  </section>

  <section class="card">
    <h2>Taxonomy &amp; Behavioral Profile</h2>
    <div id="stats"></div>
    <h2 style="margin-top:14px;">Blueprint JSON</h2>
    <pre id="bpJson"></pre>
  </section>
</main>
<script>
const CATALOG = "##,
    );
    html.push_str(sample_catalog_json);
    html.push_str(
r##";
const KINGDOMS = ["Verdant Woodlands","Bioluminescent Fungal","Crystalline Caverns","Subterranean Civilizations","Oceanic Abyssal","Celestial Floating","Volcanic Extreme","Corrupted Afflicted","Microfauna Tiny Life","Colossal Legendary","Xenomorphic Unknown"];
const PLANS = ["Myceloid Biped","Cervid Quadruped","Hexapod Arthropod","Octopod Arachnid","Serpentine Segmented","Avian Winged","Aerostat Medusa","Armored Carapace","Troglodyte Humanoid","Aquatic Pelagic","Gelatinous Amoeboid","Botanical Ambulatory","Crystalline Construct","Burrowing Vermiform","Colossal Behemoth","Astral Xenomorph"];
const STAGES = ["Dormant Form","Hatchling","Juvenile","Young Adult","Mature Adult","Elder","Ancient Extraordinary"];
const BASE_HUES = [[124,44],[276,174],[202,168],[28,48],[212,182],[232,52],[14,38],[294,336],[88,192],[164,42],[256,162]];

function mix64(x) {
  let z = (BigInt(x) + 0x9e3779b97f4a7c15n) & 0xffffffffffffffffn;
  z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & 0xffffffffffffffffn;
  z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & 0xffffffffffffffffn;
  return z ^ (z >> 31n);
}

const el = id => document.getElementById(id);
KINGDOMS.forEach((k,i)=>{ const o=document.createElement("option"); o.value=i; o.textContent=k; el("kingdomSel").appendChild(o); });
PLANS.forEach((p,i)=>{ const o=document.createElement("option"); o.value=i; o.textContent=p; el("planSel").appendChild(o); });
STAGES.forEach((s,i)=>{ const o=document.createElement("option"); o.value=i; o.textContent=s; el("stageSel").appendChild(o); });
el("stageSel").value = 4; el("kingdomSel").value = 1; el("planSel").value = 0;

if (Array.isArray(CATALOG)) {
  CATALOG.forEach((item, i) => {
    const o = document.createElement("option");
    o.value = i;
    o.textContent = `${item.common_name} (${item.bauplan})`;
    el("presetSel").appendChild(o);
  });
  el("presetSel").addEventListener("change", () => {
    const it = CATALOG[Number(el("presetSel").value)];
    if (!it) return;
    el("seedInput").value = it.world_seed;
    el("spInput").value = it.species_ordinal;
    el("kingdomSel").value = KINGDOMS.indexOf(it.kingdom);
    el("planSel").value = PLANS.indexOf(it.bauplan);
    el("hueSlider").value = Math.round(it.hue_primary_deg || 240);
    el("accSlider").value = Math.round(it.hue_accent_deg || 170);
    el("glowSlider").value = (it.bioluminescence || 0.7).toFixed(2);
    syncUI();
  });
}

function state() {
  return {
    seed: Number(el("seedInput").value) || 0,
    sp: Number(el("spInput").value) || 0,
    k: Number(el("kingdomSel").value) || 0,
    p: Number(el("planSel").value) || 0,
    st: Number(el("stageSel").value) || 4,
    hue: Number(el("hueSlider").value),
    acc: Number(el("accSlider").value),
    glow: Number(el("glowSlider").value),
    scale: Number(el("scaleSlider").value),
    cur: Number(el("curSlider").value),
  };
}

function syncUI() {
  const s = state();
  el("seedLabel").textContent = s.seed;
  el("spLabel").textContent = s.sp;
  el("hueVal").textContent = s.hue + "°";
  el("accVal").textContent = s.acc + "°";
  el("glowVal").textContent = s.glow.toFixed(2);
  el("scaleVal").textContent = s.scale.toFixed(2);
  el("curVal").textContent = s.cur.toFixed(2);
  el("specimenTitle").textContent = `${KINGDOMS[s.k]} · ${PLANS[s.p]} (${STAGES[s.st]})`;
  const h = mix64(BigInt(s.seed) ^ (BigInt(s.sp) * 0x9e3779b9n));
  const code = "ETH-SP-" + (Number(h & 0xffffffffn) >>> 0).toString(16).toUpperCase().padStart(8,"0");
  const sw = el("swatches"); sw.innerHTML = "";
  [22,36,52,68,82].forEach(l=>{ const d=document.createElement("div"); d.className="sw"; d.style.background=`hsl(${s.hue},65%,${l}%)`; sw.appendChild(d); });
  [48,66,80].forEach(l=>{ const d=document.createElement("div"); d.className="sw"; d.style.background=`hsl(${s.acc},85%,${l}%)`; sw.appendChild(d); });
  el("stats").innerHTML = [
    ["Species Code", code],
    ["Kingdom", KINGDOMS[s.k]],
    ["Bauplan", PLANS[s.p]],
    ["Life Stage", STAGES[s.st]],
    ["Legs", [2,4,6,8,0,2,0,4,2,0,0,4,0,0,4,0][s.p]],
    ["Gait Style", ["Biped","Quadruped Trot","Hexapod Tripod","Octopod Wave","Slither","Flight","Jet Pulse","Pelagic Swim","Hop","Mag Hover","Burrow","Colossal Stride","Gyro Resonance"][Math.min(12,s.p)]],
    ["Est. Mass", (14 * Math.pow(s.scale,3)).toFixed(1) + " kg"],
  ].map(([k,v])=>`<div class="stat"><span style="color:var(--muted)">${k}</span><span>${v}</span></div>`).join("");
  el("bpJson").textContent = JSON.stringify({ schema:"ethelia.blueprint.v1", species_code:code, world_seed:s.seed, species_ordinal:s.sp, kingdom:KINGDOMS[s.k], bauplan:PLANS[s.p], stage:STAGES[s.st], hue_primary_deg:s.hue, hue_accent_deg:s.acc, bioluminescence:s.glow, body_scale:s.scale, curiosity:s.cur }, null, 2);
}

["seedInput","spInput","kingdomSel","planSel","stageSel","hueSlider","accSlider","glowSlider","scaleSlider","curSlider"].forEach(id=>el(id).addEventListener("input", syncUI));
el("randBtn").addEventListener("click", () => {
  const s = state();
  const h = mix64(BigInt(s.seed) + BigInt(Date.now()));
  el("spInput").value = Number(h & 0xffffn);
  const k = Number((h >> 16n) % 11n);
  el("kingdomSel").value = k;
  el("planSel").value = Number((h >> 24n) % 16n);
  el("stageSel").value = Number((h >> 32n) % 7n);
  el("hueSlider").value = (BASE_HUES[k][0] + Number((h >> 40n) % 60n) - 30 + 360) % 360;
  el("accSlider").value = (BASE_HUES[k][1] + Number((h >> 48n) % 60n) - 30 + 360) % 360;
  syncUI();
});
el("mutBtn").addEventListener("click", () => {
  el("hueSlider").value = (Number(el("hueSlider").value) + Math.floor(Math.random()*50-25) + 360) % 360;
  el("accSlider").value = (Number(el("accSlider").value) + Math.floor(Math.random()*60-30) + 360) % 360;
  el("glowSlider").value = Math.min(1, Math.max(0.1, Number(el("glowSlider").value) + (Math.random()*0.25-0.125))).toFixed(2);
  syncUI();
});
el("expBtn").addEventListener("click", () => {
  const blob = new Blob([el("bpJson").textContent], {type:"application/json"});
  const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = "ethelia_blueprint.json"; a.click();
});
el("voiceBtn").addEventListener("click", () => {
  const s = state();
  const ctx = new (window.AudioContext || window.webkitAudioContext)();
  const now = ctx.currentTime;
  const f0 = (s.p === 14 ? 75 : s.p === 15 ? 392 : s.p === 2 ? 580 : 280) / Math.pow(s.scale, 0.45);
  const osc = ctx.createOscillator(), osc2 = ctx.createOscillator(), gain = ctx.createGain();
  osc.type = s.k === 2 || s.p === 15 ? "sine" : "triangle";
  osc2.type = "sine";
  osc.frequency.setValueAtTime(f0, now);
  osc.frequency.exponentialRampToValueAtTime(f0 * (1.25 + s.cur * 0.4), now + 0.18);
  osc2.frequency.setValueAtTime(f0 * 1.502, now);
  gain.gain.setValueAtTime(0.001, now);
  gain.gain.exponentialRampToValueAtTime(0.22, now + 0.04);
  gain.gain.exponentialRampToValueAtTime(0.001, now + 0.55);
  osc.connect(gain); osc2.connect(gain); gain.connect(ctx.destination);
  osc.start(now); osc2.start(now); osc.stop(now + 0.6); osc2.stop(now + 0.6);
});

const ctx2 = el("stage").getContext("2d");
let t = 0;
function draw() {
  if (el("playAnim").checked) t += 0.035;
  const s = state(), W = 760, H = 420;
  ctx2.fillStyle = "#0a0d16"; ctx2.fillRect(0, 0, W, H);
  // Subtle blueprint grid
  ctx2.strokeStyle = "#161f33"; ctx2.lineWidth = 1;
  for (let x = 0; x < W; x += 38) { ctx2.beginPath(); ctx2.moveTo(x,0); ctx2.lineTo(x,H); ctx2.stroke(); }
  for (let y = 0; y < H; y += 38) { ctx2.beginPath(); ctx2.moveTo(0,y); ctx2.lineTo(W,y); ctx2.stroke(); }
  const floorY = 330, cx = W/2, sc = 92 * s.scale;
  ctx2.strokeStyle = "#4d4637"; ctx2.lineWidth = 2;
  ctx2.beginPath(); ctx2.moveTo(80,floorY); ctx2.lineTo(W-80,floorY); ctx2.stroke();
  const primary = `hsl(${s.hue},65%,48%)`, accent = `hsl(${s.acc},88%,65%)`;
  const glowOn = el("showGlow").checked, skelOn = el("showSkel").checked;
  const bob = Math.sin(t*2) * 8 * (0.4 + s.cur * 0.6);
  const legCount = [2,4,6,8,0,2,0,4,2,0,0,4,0,0,4,0][s.p];
  ctx2.save();
  if (glowOn) { ctx2.shadowColor = accent; ctx2.shadowBlur = 22 * s.glow; }
  // Draw articulated legs with CPG phases
  const phases = legCount===2?[0,0.5]:legCount===4?[0,0.5,0.5,0]:legCount===6?[0,0.5,0.5,0,0,0.5]:[0,0.5,0.25,0.75,0.5,0,0.75,0.25];
  for (let i=0;i<legCount;i++) {
    const spread = (i - (legCount-1)/2) * (sc * (legCount>4?0.26:0.42));
    const lp = ((t/(Math.PI*2)*2.2) + phases[i]) % 1;
    const lift = lp > 0.55 ? Math.sin((lp-0.55)/0.45*Math.PI) * 28 : 0;
    const stride = lp > 0.55 ? (lp-0.77)*48 : (0.275-lp)*30;
    const hipX = cx + spread*0.65, hipY = floorY - sc*0.95 + bob;
    const footX = cx + spread + stride, footY = floorY - lift;
    const kneeX = (hipX+footX)/2 + (legCount>=6?spread*0.25:12), kneeY = (hipY+footY)/2 - (legCount>=6?28:0);
    ctx2.strokeStyle = primary; ctx2.lineWidth = Math.max(4, sc*0.1); ctx2.lineCap = "round";
    ctx2.beginPath(); ctx2.moveTo(hipX,hipY); ctx2.lineTo(kneeX,kneeY); ctx2.lineTo(footX,footY); ctx2.stroke();
    if (skelOn) { ctx2.strokeStyle="#63f0dc"; ctx2.lineWidth=1.5; ctx2.beginPath(); ctx2.moveTo(hipX,hipY); ctx2.lineTo(kneeX,kneeY); ctx2.lineTo(footX,footY); ctx2.stroke(); }
  }
  const cy = floorY - sc*(legCount>0?1.15:1.5) + bob;
  if (s.p === 15) {
    // Astral Xenomorph Chladni gyro-rings
    for (let r=0; r<2; r++) {
      ctx2.save(); ctx2.translate(cx, cy); ctx2.rotate(t*(r===0?0.6:-0.45)+r*0.7);
      ctx2.strokeStyle = r===0?accent:primary; ctx2.lineWidth = 7;
      ctx2.beginPath(); ctx2.ellipse(0,0,sc*(0.85+r*0.28),sc*(0.38+r*0.12),0,0,Math.PI*2); ctx2.stroke();
      ctx2.restore();
    }
    ctx2.fillStyle = primary; ctx2.beginPath(); ctx2.arc(cx,cy,sc*0.45,0,Math.PI*2); ctx2.fill();
  } else if (s.p === 4) {
    for (let i=0;i<10;i++) {
      const x = cx + (i-4.5)*sc*0.26, y = cy + Math.sin(t*2.4+i*0.75)*34;
      ctx2.fillStyle = i%2===0?primary:accent; ctx2.beginPath(); ctx2.arc(x,y,sc*(0.30-i*0.018),0,Math.PI*2); ctx2.fill();
    }
  } else if (s.p === 0) {
    // Myceloid cap
    ctx2.fillStyle = "#dfd2c0"; ctx2.beginPath(); ctx2.ellipse(cx,cy+sc*0.22,sc*0.36,sc*0.44,0,0,Math.PI*2); ctx2.fill();
    ctx2.fillStyle = primary; ctx2.beginPath(); ctx2.ellipse(cx,cy-sc*0.18,sc*0.86,sc*0.48,0,Math.PI,0); ctx2.fill();
    ctx2.fillStyle = accent; ctx2.beginPath(); ctx2.ellipse(cx,cy-sc*0.15,sc*0.64,sc*0.14,0,0,Math.PI*2); ctx2.fill();
  } else {
    ctx2.fillStyle = primary; ctx2.beginPath(); ctx2.ellipse(cx,cy,sc*0.76,sc*0.46,0,0,Math.PI*2); ctx2.fill();
    if (s.p === 5 || s.p === 9) {
      const flap = Math.sin(t*3)*38;
      ctx2.fillStyle = accent;
      ctx2.beginPath(); ctx2.moveTo(cx,cy); ctx2.quadraticCurveTo(cx-sc,cy-sc+flap,cx-sc*1.35,cy+flap); ctx2.lineTo(cx,cy+12); ctx2.fill();
      ctx2.beginPath(); ctx2.moveTo(cx,cy); ctx2.quadraticCurveTo(cx+sc,cy-sc+flap,cx+sc*1.35,cy+flap); ctx2.lineTo(cx,cy+12); ctx2.fill();
    }
  }
  // Eyes
  ctx2.fillStyle = "#fff1b8";
  ctx2.beginPath(); ctx2.arc(cx+sc*0.24,cy-sc*0.02,Math.max(4,sc*0.09),0,Math.PI*2); ctx2.fill();
  ctx2.beginPath(); ctx2.arc(cx+sc*0.02,cy-sc*0.02,Math.max(4,sc*0.09),0,Math.PI*2); ctx2.fill();
  ctx2.restore();
  requestAnimationFrame(draw);
}
syncUI();
draw();
</script>
</body>
</html>
"##
    );
    html
}
