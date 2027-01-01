# Assemble a release offline

Run from a clean, trusted checkout at the exact qualified commit. Use Python 3.11+, Git, Java and Android build-tools 35.0.0. The assembler reads the finished controller and signer state, checks the APK with the Android tools, and compares every payload entry with the approved unsigned build. It needs no signing key, token, network, tag or phone.

Use separate absolute local directories for source, completed state, reviewed media and output. Keep output on the build volume with its parent already present. Use regular files with no links. Keep private credentials away from all four directories. Review the checkout, media, logs and portable guide for sensitive content and accurate evidence before approving. The format checks and filters cannot establish playback quality, provenance or complete redaction.

## Reviewed media

Supply exactly these eight files. Each must be at most 512 MiB.

| File | Content |
| --- | --- |
| `Release-notes.md` | UTF-8, first line `# AETHERB0X vX.Y.Z — Title` matching the exact release name |
| One `.html` guide | Portable UTF-8 HTML, simple filename such as `Field-guide.html` |
| `Android-gameplay.mp4` | Reviewed Android gameplay |
| `Android-unfolded.mp4` | Reviewed wide Android session |
| `Desktop-Vulkan.mp4` | Separate desktop Vulkan evidence |
| `Screenshots.zip` | At least one PNG, only PNG files |
| `Playable-worlds.zip` | At least one CRC-checked ABJ journal, optional TXT instructions |
| `Qualification.zip` | Root `qualify.json` matching the controller receipt, optional public PNG, MP4, TXT, LOG, JSON, CSV, SHA256 or MD evidence |

Identify emulator, desktop and any physical observations separately in the notes and evidence. Limit each ZIP to 2,048 entries and 1 GiB expanded. Each text or journal member is capped at 16 MiB. Keep notes and guide under 64 MiB each. No nested archives, hidden files, traversal or case collisions.

## Review and assemble

Set `$revision` to the approved full commit ID and `$name` to the exact title. Set `$state`, `$media` and `$assets` to the isolated paths. Keep proof files in state and only the reviewed media in the media folder.

```powershell
$tool = "apps/aetherbox/tools/release_bundle.py"
$inputs = @("--state", $state, "--media", $media, "--revision", $revision, "--name", $name)
python -B -I $tool review @inputs
```

Compare the printed hashes with the approved record. Preserve the reviewed input digest independently as `$approved`. This digest binds the reviewed bytes, title, qualified revision and receipt. It cannot grant release authorization.

```powershell
python -B -I $tool assemble @inputs --approval $approved --assets $assets
```

The tool stages the eight inputs, signed ARM64 APK, exact Git source ZIP, ten-entry release manifest and eleven-entry checksum list. It checks the AETHERB0X, EIDOLITH and Shameless Abyss credits and compares the archived README to the reviewed commit. The controller validates the folder before installation. Preserve the printed SHA-256 of `SHA256SUMS.txt` separately for the controller's `--checksums-sha256` argument. Publication is a separate operation with fresh remote checks.

Repeat the same command to verify an existing bundle. Changed, incomplete or extra files stop the run. Preserve any failed output for investigation and use a fresh destination after resolving the discrepancy. Use the same Git version, configuration and timezone for byte-identical ZIP regeneration.

Run `python -B -I apps/aetherbox/tools/test_release_bundle.py` for offline tests. These use disposable Git and ZIP fixtures and substitute only the Android inspection result. They do not certify an actual signed APK or gameplay session.
