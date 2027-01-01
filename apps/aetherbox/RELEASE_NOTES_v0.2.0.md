# AETHERB0X v0.2.0: Living Kingdoms

Android ARM64 · version code 2 · EIDOLITH v0.8.0 ETHELIA
(`e35589df9d6f43b42ec987c7b088bde65bf0afd4`).

## What changed

- **Living Civilizations:** Three Hearths puts Verdant, Emberborn, and
  Stonekin around a contested coast. Settlements pay for construction and
  fortifications. Disputes can escalate into war; naval sieges carry real
  crews and supplies. The Chronicle records what happened.
- **God Tools and World Ages:** Open a magma vent and watch it flow,
  ignite fuel, or cool into stone. Direct calamity control supports
  Flintskitter and Cindercoil with a burst action. Ten Ages have distinct
  atmosphere treatments. Gesture checks cover map fit, close zoom, and
  pinching without accidentally painting.
- **Wildlife and sound:** Canopy Shellback joins the field roster. Accepted
  siege departures, magma vents, and Siltweave casts have original
  procedural cues.
- **Portable backups:** Export the current world, including unsaved edits,
  through Android’s document picker. Import a supported journal into a
  new Realm Shelf slot without replacing the current world or other saves.

## Start playing

Open **World → New world or starter scenario → Starter worlds →
Three Hearths**, then choose **Start paused**. Use **World → Fit whole map**
for the overview. Existing v0.1.0 worlds keep the legacy rules. New-rule
worlds use ABJ8 and cannot be opened by v0.1.0.

## Verification and limits

Targeted host tests covered the integrated siege, calamity, and magma
scenario; real v0.1.0 journal replay; portable byte integrity and provider
read/write failure handling; and all four regional scheduling levels with
10,000 assigned actors. A separate 128×128 test reached tick 4,096 through
real steps and could still inspect and save at the limit. The Android
Rust host and Java shelf accepted the generated files. This is not a
statement of physical Fold performance or live document-picker validation.

The largest Android map is 128×128. It has a 4,096-tick replay allowance;
64×64 has 16,384. Reopening a save does not reset it. Larger persistent
worlds and full roadmap coverage remain in development.
