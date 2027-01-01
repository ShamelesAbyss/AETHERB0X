# Auditing an Android release

The GitHub workflow checks an exact revision and issues a short-lived JSON receipt. A separate trusted local process controls the established production signer, draft, publication and promotion. No keystore, password, release signing permission or write-capable GitHub token is required by this hosted workflow. No permission changes are needed for the two pinned actions when the First Light allowlist remains in effect.

## Trust boundaries

- The controller starts from a reviewed commit on the private repository’s default branch. Keep the controller and signer isolated from downloaded scripts, project build hooks and untrusted worktrees. A successful audit alone cannot authorize signing. Check the intended source, reviewed workflow files, local build hashes and owner’s release policy independently.
- Dispatch on branch `main` and pass `revision` as its exact 40-character commit. The workflow checks the checkout and the live branch before and after its work. Keep the branch tip unchanged through promotion. Use independent feature branches for further development.
- Require a completed, successful run of `.github/workflows/aetherbox-release-audit.yml` on that exact commit and a successful job named `audit`. A skipped job cannot authorize a release. Fetch the artifact by its ID from that run and attempt, check its GitHub SHA-256 and expiry, then require the single file `aetherbox-receipt.json`. Match its repository, phase, revision, auditRun, auditAttempt, requested runs, versions and artifact identities. Every active stage must succeed. Never accept the newest artifact merely because its name matches.
- Serialize the whole operation with a local release lock. GitHub concurrency covers the audit job only. A changed branch, changed tag, rerun, expired proof or conflicting release calls for a fresh check. Keep published files immutable.

## Controller sequence

All workflow inputs are strings. The release ID is GitHub’s numeric release ID. The checksum pin is the lowercase SHA-256 of the complete local `SHA256SUMS.txt` file, computed before upload. Keep that pin independent from remote asset metadata.

1. **Prepare.** Bump both Cargo versions and Android manifest name and code. Adapt the existing build recipes, baseline commit and version assertions in the Android workflow, guest scripts and instrumentation. Keep the actual previous stable commit as the upgrade source. Run the Android gameplay workflow by manual dispatch on the reviewed main commit. Require the engine workflow on the same commit via push or manual dispatch. Preserve the videos and inspect the playable result.
2. **Qualify.** Dispatch with `phase=qualify`, `revision`, `previous_tag`, `player_run` and `engine_run`. Use numeric workflow run IDs. The audit verifies the previous release APK and certificate, increasing semantic version and code, successful jobs and Android journals. It checks the exact source and baseline recorded in the successful attempt’s API 35 guest archive. The upgrade used QA-signed x86_64 apps. Production ARM64 installation on physical hardware remains separate.
3. **Sign locally.** Verify two matching clean ARM64 builds from this commit. Use only the established production identity. Verify the signed APK’s entry bytes against the qualified package, production certificate and native alignment before building the distribution. Keep release files, qualification evidence, source and notes within the reviewed scope. The signed APK must remain separate from all signing materials.
4. **Create and check the draft locally.** Use an annotated tag at this exact commit. Set the release target to the full commit. Verify the complete draft inventory, notes, sizes and hashes via the authorized local publisher. Publish without marking latest.
5. **Audit the published downloads.** Supply the same inputs as qualification, set `phase=published` and add `release_id` and `checksums_sha256`. The prior stable release must still be latest. Compare the downloaded APK digest and receipt against the local originals. Check every published download from the local publisher too.
6. **Promote.** Only after the independent download checks pass, mark the verified release latest. Repeat the same audit with `phase=latest`. Store the receipts and outcome in the release records. If a check fails, preserve the candidate and state the failing gate before retrying. Do not overwrite previous official assets.

For an existing stable release, `phase=inspect` takes `revision` for the current main verifier, `release_id` and `checksums_sha256`. It checks the installed release metadata, published bytes, tag, source reference, signature and latest status. It deliberately omits candidate authorization, upgrade runs and new-build provenance checks. Its receipt records the verifier and the release commits separately. It cannot qualify a new build.

## Asset contract

Use the First Light distribution names with the new version in `AETHERB0X-vX.Y.Z-arm64.apk` and `AETHERB0X-vX.Y.Z-source.zip`. Generate the source ZIP with `git archive` from the exact commit so the ZIP comment carries the release commit. The release bundle also includes `Release-notes.md`, `SHA256SUMS.txt`, `release-manifest.json`, `Screenshots.zip`, `Playable-worlds.zip`, `Qualification.zip`, `Android-gameplay.mp4`, `Android-unfolded.mp4`, `Desktop-Vulkan.mp4` and an HTML field guide. Use simple flat ASCII filenames. The audit limits each uploaded item to 512 MiB.

Keep the v0.4.0 manifest fields. New releases require `buildCommit` and `releaseCommit` to equal the reviewed commit. Include the previous tag, Android code and verified APK digest in `upgradedFrom`. Manifest `files` describes every uploaded file except the manifest and checksum list. Each row contains `file`, `size`, `sha256` and the exact private GitHub download `url`. The separately pinned SHA256SUMS.txt covers every uploaded file except itself using two spaces between digest and name. Record the exact-source audit receipt in the evidence archive before freezing the asset set.

## Development checks

From the repository root with Python 3.11 or newer, run `python -B -I apps/aetherbox/tools/test_release_audit.py`. These are offline policy tests with synthetic data. A hosted inspection of an already verified release exercises authenticated downloads and the real Android Build Tools without providing signing material.

The design draws on the [Vesperwake candidate workflow](https://github.com/ShamelesAbyss/Vesperwake/blob/main/.github/workflows/android-official-v0132.yml) and [independent publication checks](https://github.com/ShamelesAbyss/Vesperwake/blob/main/.github/workflows/android-genesis-publication.yml). AETHERB0X retains its own signing identity, release policy and local trust boundary.
