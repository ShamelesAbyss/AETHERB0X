# AETHERB0X v0.6.0 — Rise of Empires

**Android · ARM64 · Vulkan · Build 7**
[Download the APK](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/AETHERB0X-v0.6.0-arm64.apk) · [Interactive guide](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/AETHERB0X-v0.6.0-Player-Guide.html) · [Playable worlds](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Playable-worlds.zip) · [Checksums](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/SHA256SUMS.txt)

Twenty founders arrive beside a river. Follow a worker bringing timber home, then watch that same town send settlers across the hills. When two governments contest the border, residents can leave their jobs, take provisions and march under their own standards.

## What changed

- **Living World** starts four independent communities on suitable terrain. Leave it off to shape an empty sandbox. Wasteland starts empty.
- **Growing cities** extend beyond the earlier twelve-town, 192-worker and four-house limits. Watch builders deliver supplies to individual sites, farms spread and paths form along busy routes.
- **Trade and exploration** put caravans, settlers and supply voyages on the map at the same time. Altering a riverbank can turn a delivery around.
- **Government and warfare** bring grievances, mustering, combat, truces and protectorates. Choose **Peaceful councils** for a world without declarations of war.
- **Watch mode** leaves the map open while you control time and zoom. Find a worker, follow a family and revisit the history of a town. Look for pennants, coastal shallows, animated water and wildlife.

## Follow the first campaign

Start **Watershed**, seed **9181**, **64 × 64**, with Living World on and Peaceful councils off. Zoom twice, tap **Watch** or hold **World**, then press **Play** at 1×. Watch the red roofs west of the river. Tap the map once to restore the controls. Hold **−** to fit the island.

[Android hands-off recording](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Android-gameplay.mp4) · [Wide Android view](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Android-unfolded.mp4) · [Desktop Vulkan](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Desktop-Vulkan.mp4) · [Screenshot gallery](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Screenshots.zip)

The 30-minute recording uses an earlier Android development build, `68c0846`. At about 0:25 Ashstead calls four workers to the border. A truce follows. The release includes subsequent shoreline, event-counting and return-cargo fixes. The [qualification archive](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Qualification.zip) separates the evidence by build and platform.

## Install and keep your worlds

Use an ARM64 device with Android 8.0 or later and Vulkan support. Export important saves first. Open the signed APK over the original AETHERB0X installation and choose **Update**. If Android reports a signature conflict, keep your existing app and data intact. Separate test installations have their own storage.

Earlier journals keep their original rules. To use the demonstration worlds, extract the ZIP, choose **World → Import world backup as new slot** and then **Load saved world**. Keep the original backup. Experimental development files can replay differently across builds.

## Known limitations

- Living World saves reconstruct history from founding. One 10,802-tick save took about 5 minutes 41 seconds to 5 minutes 57 seconds to restore on an Android 15 emulator. Leave the app in the foreground while loading.
- New journals allow up to 8,192 commands. Tick ceilings are 65,536 at side 64 or 96, 32,768 at 128 and 8,192 at 256. Importing a backup retains its elapsed history. Rolling checkpoints are planned.
- The largest continuous map is 256 × 256. Dense settlements and large battles can slow time. Conflict is frequent under ordinary rules.
- On a 1024 × 1000 emulator, the first layout could clip the outer toolbar buttons. Hold **World** for one second, then tap the map once to restore all six controls.
- Upgrade and startup tests use temporary QA signatures on Android x86_64 with software Vulkan. The production APK targets ARM64. Physical Fold behavior, frame rates, heat and battery use remain unmeasured.

[Complete source archive](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/AETHERB0X-v0.6.0-source.zip) · [Release manifest](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/release-manifest.json)

**AETHERB0X · EIDOLITH · Shameless Abyss**
