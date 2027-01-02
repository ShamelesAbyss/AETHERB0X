# Trusted local release controller

This command implements the [release audit protocol](release-audit.md). Run it on a trusted local workstation with a clean, reviewed checkout of the exact current private main commit, a signed-in GitHub CLI, Python 3.11+, Git, JDK 21 and Android Build Tools 35.0.0. Keep the source fixed through the last check. Independent feature branches can progress in parallel.

Use an exclusive local state directory outside the repository for this release. All attempts must use the same directory. The controller serializes access there and writes checkpoints once. Keep this directory private and separate from the distribution folder. Preserve the receipts until publication and recovery are complete. The controller does not request, store or use a signing key.

## Qualification

Dispatch the Android journey on the exact current main revision against the preceding stable tag. Wait for that and the main engine run to pass. Supply both numeric run IDs, the previous tag and a full 40-character reviewed commit.

```powershell
$controller = 'apps/aetherbox/tools/release_controller.py'
python -B -I $controller qualify --state $state --revision $commit --player-run $playerRun --engine-run $engineRun --previous-tag $previousTag
```

This downloads the preceding signed release APK and the exact successful attempt’s emulator proof into temporary state storage. It checks both, dispatches the read-only hosted audit, monitors it and downloads its exact attempt’s receipt. The controller verifies the repository, commits, workflow path, jobs, artifact ID, digest, saved ticks and release identity. The signer receives `qualify.json` only on success.

## One-time Windows enrollment

Keep a separate Windows sign-in dedicated to trusted release work. Use a locally reviewed copy of these tools at the reviewed main revision. The account needs read access to the original AETHERB0X PKCS12 file, its own private local profile and GitHub CLI access to read the public repository and successful Actions evidence. Only the separate publisher needs release write access. Never run pull-request jobs, installers from the game tree or development commands as the signing user.

In a private local console under that identity, with trusted `JAVA_HOME` and `ANDROID_HOME` already set, run the following once.

```powershell
python -B -I apps/aetherbox/tools/release_sign.py enroll
```

Enter the original local path, alias and passphrase at the hidden prompts. Keep the key in place. Use no cloud-synced path, transcript, shared shell history or chat. The independent signer checks the pinned certificate and stores a user-scoped encrypted record in local application data. It refuses to overwrite a record. [Windows data protection](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) relies on that account's security. Code running as the same user can access its data. A key backup is still necessary. A tool digest change requires local review. Never work around a failed enrollment by replacing the production certificate.

## Routine release

Use a trusted non-signing Windows builder with a fresh absolute state path on the build drive. Use the qualification state above. The builder independently extracts the reviewed tree twice at the same source path and uses separate clean output directories. The fixed source path matters to native code generation. Path-independent reproducibility is a separate property.

```powershell
$signer = 'apps/aetherbox/tools/release_sign.py'
python -B -I $signer build --state $state --revision $commit
```

The trusted launcher must pin the full reviewed commit and the matching unsigned digest reported by the builder through a trusted channel. Never accept a pin supplied by an untrusted pull request or read solely from a mutable handoff directory. The account identifier in the build receipt prevents accidental reuse and cannot authenticate the builder. Keep the signing checkout and state private to the signer. Copy only `request.json`, `qualify.run.json`, `qualify.json`, `build.json` and `unsigned.apk` into a fresh private signing state. Preserve them for a retry. In the dedicated sign-in run the following with the trusted values.

```powershell
python -B -I apps/aetherbox/tools/release_sign.py sign --state $signingState --revision $commit --unsigned-sha256 $unsignedPin
```

The signer rechecks GitHub, the exact successful run and attempt, upgrade receipts, ARM64 payload and tool hashes. It uses [apksigner](https://developer.android.com/tools/apksigner) via standard input. It verifies the certificate, v2 and v3 signatures, alignment and unchanged archive entries before creating the final file and `signed.json`. An orphaned APK, receipt or pending file requires local review. Never delete evidence to trigger a retry.

Return exactly the signed APK, `approved.json` and `signed.json` from the signing state to the publisher. Confirm that the approved unsigned digest matches the independent pin. Place all three in the original qualification directory alongside the builder’s `build.json` and `unsigned.apk`. Keep this directory separate from the new [distribution bundle](release-bundle.md). Check that each account can run Git in its own trusted checkout. Never grant blanket trust to other directories.

The commands expose a noninteractive path for qualified releases after provisioning. The repository never creates a local account, schedules a privileged job, grants a new credential or links the signing account to hosted runners. The protected handoff and trusted launcher belong to the private workstation. Run the four offline suites for audit, controller, signing and assembly with `python -B -I` and the corresponding `test_release_*.py` file before commissioning.

## Publishing and recovery

Prepare and inspect the twelve distribution assets described in the audit protocol. Use one HTML guide, the exact signed ARM64 APK and an unmodified source ZIP from `git archive --format=zip` at the reviewed commit with a single root prefix. The manifest also carries `unsignedSha256`. Supply the verified unsigned build separately. Obtain the SHA-256 of the final local checksum list before transfer.

```powershell
$pin = (Get-FileHash -LiteralPath (Join-Path $assets 'SHA256SUMS.txt') -Algorithm SHA256).Hash.ToLowerInvariant()
python -B -I $controller publish --state $state --revision $commit --assets $assets --unsigned $unsigned --checksums-sha256 $pin
```

This command publishes to the public AETHERB0X repository. The controller checks its GitHub ID (1519780422), full name, visibility, active status and default branch. Review every file for public distribution before publishing. It creates or verifies an annotated tag, creates a draft, uploads only missing assets, rechecks draft identity and digest inventory, publishes without promotion, requests the independent hosted verification, downloads every file locally and checks all bytes and signatures again. Successful checks permit promotion. The final audit must confirm the same release as latest.

If interrupted, repeat the same command with the same state, commit and original checksum pin. The controller refuses any conflicting tag, release, receipt or asset. A disconnected audit dispatch may leave its ID unknown. Check the exact run on GitHub before supplying `--qualify-run` during qualification, or `--published-run` or `--latest-run` during publication. Never substitute another workflow’s run. A failed audit with a known ID can be rerun on GitHub after reviewing its cause. A source change needs fresh qualification. Do not remove state to bypass a failed check.

Run `python -B -I apps/aetherbox/tools/test_release_controller.py` for offline service simulations. The tests create inert fixtures only. They cover interruption, recovery, repeated invocation, conflicting or extra files, unknown dispatch results, signature receipt disagreement, changed APK content, invalid qualification and a failed publication download.
