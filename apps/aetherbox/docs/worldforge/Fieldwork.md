# Worldforge field observations

These observations describe development revision `3abe76da2185a258221569ecbbcf6dc5ae4b3fca`. They predate the later ecology lens and harbor work. All six terrains use the ordinary inhabited setup. None of the counts include ambient sprites or the separate mass-population stress fixture.

## Twenty turns of the atlas

<p>
<img width="32%" src="roll-14.png" alt="Ithinreth, a chain of twenty landmasses">
<img width="32%" src="roll-19.png" alt="Tenolos, three large landmasses and 68 animals">
<img width="32%" src="roll-20.png" alt="Isurdin, eighteen landmasses with six founding sites">
</p>

On an Android 15 x86_64 emulator running SwiftShader, the [twenty consecutive Shattered Seas draws](shuffles.csv) gave twenty distinct chart pixel hashes and twenty names. Land covered 18–37% of the map. Founding sites ranged from four to seven, animals from 35 to 68. Previous restored both the chart hash and displayed facts of draw 19. Elapsed times include the driver, so they cannot measure generation time. The screenshots show draws 14, 19 and 20.

In a separate six-process journey the player created Shattered Seas at 64 × 64 with seed `13762283057876645407`. At tick 8 it had 29 people in six towns. A cold launch used the local checkpoint. A deliberately damaged test cache caused a replay and the following launch used the repaired checkpoint. Private progress survived another cold launch at tick 42 with 37 people, ten homes and six towns. The original portable journal stayed unchanged at SHA-256 `b6fb11401b831af7e0810e4b6ebc6ca78efffc824a76504e41493b4d998b2f77`.

The isolated test package used a different application ID and QA signer with the same game DEX and x86_64 library. After the first save the instrumentation driver needed to wait for Continue and the final shelf layout. No physical handset was measured.

## Hosted Android journey

The [successful upgrade and gameplay run](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53204649885) used revision 1305969 with the obsolete preview bridge removed and the corrected navigation wait. The fresh Android 15 emulator upgraded a QA build of the v0.7.0 player from version code 8 to 9. The test recorded 151 seconds of H.264 gameplay at 720 × 1440 and checked 35 screenshots. The saved portrait world and the copy reopened in the wider layout both had SHA-256 5c80d413597946273c74fdee107c05e10b6ca281ad70a79f35797ce520936964. This test used an ephemeral QA signature. An upgrade from the production Dominion release still requires a newer package.

## Six worlds left alone

On the Windows host the same Android setup code created six 64 × 64 worlds. They used the seed above except Wandering Continents, which used `11513014200915312508`. With no orders after founding, the first and last observations were 320 ticks apart.

| Geography | Towns | Residents | Wildlife | Births | Losses |
|---|---:|---:|---:|---:|---:|
| Shattered Seas | 6 → 9 | 29 → 142 | 53 → 53 | 28 | 28 |
| Drowned Crown | 6 → 14 | 38 → 161 | 76 → 87 | 55 | 44 |
| Wandering Continents | 5 → 9 | 26 → 122 | 73 → 65 | 35 | 43 |
| River Kingdoms | 6 → 10 | 35 → 159 | 104 → 96 | 49 | 57 |
| The Rift Coast | 6 → 12 | 32 → 148 | 54 → 48 | 30 | 36 |
| Emberlands | 6 → 11 | 28 → 138 | 56 → 45 | 19 | 30 |

Residents count living civic workers. Wildlife births are the change in living individuals plus recorded losses in these closed runs. All six journals replayed to matching final canonical bytes. The world, court and street cameras left the simulation unchanged at ticks 0, 80, 160 and 320. Offscreen Vulkan used a GeForce RTX 4070 Laptop GPU. No voyage launched in these six runs.

In a second Shattered Seas trial, 49 ordinary Sunbarrow edits changed one inhabited island at tick zero. Neither branch received animal edits. Both began with four Lantern Myceliths there. By tick 76 the altered island had none and the control had five. At tick 160 it was zero against six. Six survived elsewhere in the altered world. This was a local disappearance. The observation records energy depletion without attributing a specific cause to every death.

## Scale and limits

A separate host test checked six recipes at each of 64, 96, 128 and 256 tiles per side. It ran 240, 24, 24 and 8 ticks respectively. On the largest maps the final Bestiary held 912–1,681 individuals. Checkpoint restores took 228–257 ms on this host. The short 256-tile trials cannot establish sustained play, battery life or long-world recovery times.

The 10,000-actor exercise used the separate mass scheduler. It does not describe the normal wildlife density, the number of citizens or Android performance.
