# AETHERB0X v0.2.1: World Creation Fix

Android ARM64 · version code 3 · EIDOLITH v0.8.0 ETHELIA, unchanged.

- Fixed an Android bridge check that rejected ordinary new-rule worlds and
  the Three Hearths starter before the world generator could run.
- Added a direct **World → Starter worlds → Three Hearths** route, rather
  than requiring players to find the button inside the New World dialog.
- Kept the existing save formats, legacy rules, and Realm Shelf. No export
  or clearing app data is needed to install this as an update.

The failed requests in v0.2.0 kept the previous world. The new JNI regression
shows the old request refused before Rust and the fixed request forwarded
unchanged, with rejected candidates leaving the active world intact. This
patch does not change the simulation, replay limits, or expansion scope of
[Living Kingdoms](RELEASE_NOTES_v0.2.0.md). Physical device verification is
separate from the native and packaging checks.
