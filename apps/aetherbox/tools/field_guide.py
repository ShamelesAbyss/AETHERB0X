from pathlib import Path
import base64,re,zipfile,struct,zlib
from html.parser import HTMLParser
import argparse
args=argparse.ArgumentParser(description="Build the portable First Light guide from native example outputs and Android captures.")
args.add_argument("inputs",type=Path,help="Directory containing valleys/, river/, android/ and sunwash.abj")
args.add_argument("output",type=Path,help="Fresh destination for the guide and its playable worlds")
opts=args.parse_args()
w=opts.inputs
out=opts.output
out.mkdir(parents=True,exist_ok=False)
saves={p.name:p.read_bytes() for p in sorted((w/'valleys').glob('*.abj'))}
saves['sunwash-8192.abj']=(w/'sunwash.abj').read_bytes()
for name in ['before','untouched','diverted']:
    saves['river-'+name+'.abj']=(w/('river/'+name+'.abj8')).read_bytes()
def b64(body):
    return base64.b64encode(body).decode('ascii')
def pic(file):
    return 'data:image/png;base64,'+b64((w/file).read_bytes())
def link(file,label):
    return f'<a href="data:application/octet-stream;base64,{b64(saves[file])}" download="{file}">{label} <span>↓</span></a>'
if len(saves)!=11:
    raise ValueError('Expected exactly 11 player journals')
for name,b in saves.items():
    if not re.fullmatch(r'[a-z0-9-]+[.]abj',name):
        raise ValueError('Invalid journal name')
    assert b[:3]==b'ABJ' and zlib.crc32(b[:-4])==struct.unpack('<I',b[-4:])[0],name
with zipfile.ZipFile(out/'Playable-worlds.zip','w',zipfile.ZIP_DEFLATED) as z:
    for name,b in saves.items():
        z.writestr(name,b)
    z.writestr('Play.txt','Extract the .abj files. In the First Light release, choose World > Import world backup as new slot. Select a file, then World > Load saved world. Import one branch at a time to distinguish worlds that share the same seed. Try valley-0688 before war breaks out. Compare it with alliance-0688. River edits are on row 22, columns 20 through 27. A replay may take time to open, especially at tick 8192.\n')
page="""<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>First Light · AETHERB0X</title>
<style>
:root{color-scheme:dark;--mint:#9ee7c4;--gold:#f4cc84;--paper:#f5ebd6;--ink:#0b191f;--rule:#325054}
*{box-sizing:border-box}body{background:var(--ink);color:var(--paper);font:17px/1.6 system-ui,sans-serif;margin:0 auto;padding:0 clamp(18px,5vw,70px);max-width:1210px}header,footer{padding:26px 0;display:flex;justify-content:space-between;gap:16px;flex-wrap:wrap}header,small,.num,caption{font:650 12px/1.65 system-ui;letter-spacing:2px;color:var(--mint);text-transform:uppercase}
section{padding:45px 0;border-top:1px solid var(--rule)}h1,h2,h3{font-family:Georgia,serif;font-weight:400;line-height:1.08;text-wrap:balance;letter-spacing:-.03em;margin:15px 0}h1{font-size:clamp(54px,8vw,100px)}h2{font-size:clamp(33px,5vw,60px)}h3{font-size:27px;color:var(--gold)}
p{max-width:68ch;color:#c2d1cf;margin:12px 0 20px}b,strong{color:var(--paper)}.split,.thirds,.pair{display:grid;grid-template-columns:1fr 1.12fr;gap:clamp(20px,4vw,52px);align-items:center}.thirds{grid-template-columns:1fr 1fr 1fr;align-items:start;gap:22px}.pair{grid-template-columns:1fr 1fr;align-items:start}.links{display:flex;gap:10px;flex-wrap:wrap}a,button{font:600 14px/1.5 system-ui;text-decoration:none;background:#193337;color:var(--mint);border:1px solid #38615b;border-radius:8px;padding:11px 14px;cursor:pointer;display:inline-block}a:hover,button:hover,button[aria-pressed=true]{color:#0d1e24;background:var(--mint)}a span{margin-left:8px}figure{margin:0}img{width:100%;display:block;border-radius:12px}figcaption,footer{font-size:14px;color:#a3b7b5;padding-top:10px}
table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums;margin:20px 0}th,td{text-align:left;border-bottom:1px solid var(--rule);padding:12px 10px}th{color:var(--gold);font-size:14px}td:first-child{color:var(--mint)}.result{background:#10272b;border-left:3px solid var(--gold);padding:8px 16px}.result p{margin:4px}.live{color:var(--gold)}.river{position:relative}.river img{border-radius:0}.river img+img{position:absolute;inset:0;clip-path:inset(0 0 0 50%)}.river i{position:absolute;top:0;bottom:0;left:50%;width:2px;background:#ffe4a4}input{width:100%;accent-color:var(--gold);margin:18px 0 0}label{display:flex;justify-content:space-between;font-size:14px;color:#d7e8e0}footer{border-top:1px solid var(--rule);padding:26px 0 48px}
@media(max-width:740px){.split,.pair,.thirds{grid-template-columns:1fr}section{padding:30px 0}th,td{padding:9px 4px;font-size:14px}.thirds figure{max-width:370px;margin:0 auto}}
</style><header><span>A E T H E R B 0 X</span><span>OMNIGENESIS &nbsp; / &nbsp; 0.4.0</span></header>
<section class=split><div><small>Watershed &nbsp; · &nbsp; Seed 9181</small><h1>First Light</h1>
<p>Three camps share a river valley. Watch them farm, trade and expand, or take a single life as your guide.</p>
<p>Press <b>Play</b> in the Android game. Choose <b>Menu → Find &amp; follow</b> and look for Brial Briar. Hold <b>World</b> to hide the controls. Drag to release the camera and tap once to bring the controls back.</p>
<p>For an empty landscape, open <b>World → New world</b> and uncheck <b>First Light</b>.</p></div>
<figure><img alt="A resident in the Watershed valley" src="@android/wide-following.png@"><figcaption>Android emulator · API 35 · SwiftShader Vulkan · 1024 × 1000</figcaption></figure></section>
<section><small>01 &nbsp; / &nbsp; A second chance at tick 688</small><h2>One decree saved a town.</h2>
<p>In a separate 32 × 32 world, Willowhollow and Cairnwatch opened trade relations at tick 8. The two settlements grew to 24 people. By tick 688, Willowhollow had exhausted its food. What would change if the towns became allies?</p>
<div class=links><button aria-pressed=true id=normal>Leave them alone</button><button aria-pressed=false id=pact>Decree an alliance</button></div>
<div class=pair><div><table><thead><tr><th>Tick</th><th>Verdant</th><th>Stonekin</th><th>Stonekin food</th></tr></thead><tbody id=rows></tbody></table><figcaption>Host simulation · Individual residents and stored food at six observed ticks. Both runs begin from the same save.</figcaption></div>
<div><h3 id=head></h3><div class=result aria-live=polite><p id=story></p></div>
<p>Both branches lost all 16 residents of Willowhollow by tick 744. Peace alone could not feed them.</p><div class=links>""" + link('valley-0688.abj','Before the decision')+link('alliance-0688.abj','With the decree')+"""</div></div></div>
<p><b>Try your own intervention.</b> Download a save, then select <b>World → Import world backup as new slot</b> in the Android game. Open it through <b>World → Load saved world</b>. Each import gets a separate slot. Import one branch at a time to distinguish identical seeds.</p>
</section>
<section><small>02 &nbsp; / &nbsp; Rechannel a river</small><h2>Eight tiles changed the flow.</h2>
<div class=split><div><p>On a 64 × 64 Watershed map, lower tiles 20 through 27 along row 22 once each. No rain is added. Water enters the cut on the first tick and reaches every lowered tile by tick 12.</p>
<p>At tick 48 the cut holds <strong>2,467 simulation units</strong> of water. The untouched bank holds zero. Both journals reopened and matched their original simulations on the next tick.</p>
<div class=links>"""+link('river-before.abj','Uncut bank')+link('river-diverted.abj','Diverted river')+"""</div></div>
<figure><div class=river><img src="@river/untouched.png@" alt="Original riverbank at tick 48"><img id=cut src="@river/diverted.png@" alt="The same bank after lowering eight tiles"><i id=bar></i></div><input type=range min=0 max=100 value=50 id=slider aria-label="Compare untouched and diverted channel"><label for=slider><span>Untouched</span><span>Diverted</span></label><figcaption>Drag the divider · Host CPU previews of game draw data at tick 48</figcaption></figure></div></section>
<section><small>03 &nbsp; / &nbsp; 8,192 ticks later</small><h2>Two worlds after 256 years</h2>
<div class=pair><div><h3>The two valleys</h3><p>Without intervention, six houses remained after their inhabitants died. At the start of year 257 both settlements were ruins. The Chronicle still remembers the leaders, the shortage and the war.</p>"""+link('valley-8192.abj','Explore the ruins')+"""</div>
<div><h3>Sunwash</h3><p>In a second 32 × 32 host trial, three Dawnfolk settled at (12, 13). One child was born. Three harvests yielded 24 food, and foraging helped sustain the camp. It ended with four residents and 59 food.</p>"""+link('sunwash-8192.abj','Visit Sunwash')+"""</div></div>
<p>Each civic year spans 32 simulation ticks. Workers do not yet age through generations. Both 256-year saves were replayed from disk and verified on the host.</p></section>
<section><small>04 &nbsp; / &nbsp; On Android</small><h2>From a seed to a story</h2><div class=thirds>
<figure><img alt="Watershed generation form" src="@android/preview.png@"><figcaption>Shuffle a seed or enter your own.</figcaption></figure>
<figure><img alt="First harvests in the Chronicle" src="@android/annals.png@"><figcaption>Read the annals and switch to town records.</figcaption></figure>
<figure><img alt="A bookmarked resident after reloading" src="@android/favorite-reopened.png@"><figcaption>Revisit a favorite after saving and reopening.</figcaption></figure>
</div></section><footer>Android captures come from a disposable API 35 x86_64 emulator. The river and civilization comparisons use deterministic host replays. Physical Fold performance remains unmeasured.</footer>
<script>
const $=id=>document.getElementById(id)
function render(pact){
const data=pact?[[688,16,8,174],[704,16,8,173],[744,0,8,171],[1024,0,8,227],[1048,0,8,232],[1100,0,8,247]]:[[688,16,8,174],[704,16,8,177],[744,0,8,137],[1024,0,8,0],[1048,0,0,0],[1100,0,0,0]]
$('rows').innerHTML=data.map(row=>'<tr>'+row.map(n=>'<td>'+n+'</td>').join('')+'</tr>').join('')
$('normal').setAttribute('aria-pressed',!pact)
$('pact').setAttribute('aria-pressed',pact)
$('head').textContent=pact?'Eight people remained':'Two empty towns'
$('story').textContent=pact?'A single alliance decree at tick 688 prevented the war. All eight Stonekin remained at tick 1,100, with 247 food in store.':'War began over a supply shortage at tick 704. Cairnwatch ran out of food by tick 1,024. Its last eight residents were gone by tick 1,048.'
}
$('normal').onclick=()=>render(false)
$('pact').onclick=()=>render(true)
$('slider').oninput=e=>{const x=e.target.value+'%';$('cut').style.clipPath='inset(0 0 0 '+x+')';$('bar').style.left=x}
render(false)
</script></html>"""
page=re.sub(r'@([a-z0-9_/-]+\.png)@',lambda m:pic(m[1]),page)
HTMLParser().feed(page)
assert page.count("data:image/png;base64,")==6 and page.count("data:application/octet-stream")==6
(out/'First-Light.html').write_text(page,encoding='utf8')
print(len(saves),'valid journals',len(page),'HTML bytes')
