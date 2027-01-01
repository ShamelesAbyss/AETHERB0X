#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline release-policy regressions. Fixtures never contain keys or installable APKs."""
import io
import json
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_audit as audit

REV = "a" * 40
PIN = "b" * 64
OLD = {"tag": "v0.4.0", "commit": audit.FIRST, "versionCode": 5, "id": 7, "sha256": audit.FIRST_APK}
ENV = dict(GITHUB_SHA=REV, GITHUB_REPOSITORY=audit.REPO, GITHUB_REF="refs/heads/living-history-v050",
           GITHUB_EVENT_NAME="workflow_dispatch", REVISION=REV, GITHUB_RUN_ID="1",
           GITHUB_RUN_ATTEMPT="1", PLAYER_RUN="2", ENGINE_RUN="3", PREVIOUS_TAG=OLD["tag"],
           RELEASE_ID="8", CHECKSUMS_SHA256=PIN)


def guest(changed=False, baseline=audit.FIRST, wrong_code=False):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("source.txt", f"{REV} tree\n{baseline} prior\n")
        z.writestr("result.txt", "AETHERB0X_EMULATOR_PASS api=35 abi=x86_64 upgrade=5-6 journey=portrait reopen=unfolded\n")
        z.writestr("installed.txt", "versionCode=60 minSdk=26\n" if wrong_code else "versionCode=6 minSdk=26\n")
        z.writestr("video.json", json.dumps({"streams": [{"codec_name": "h264", "duration": "45.12"}]}))
        z.writestr("journey.mp4", "test-only placeholder")
        for shot in ("upgrade/upgrade-restored", "journey/favorite-reopened", "unfolded/wide-following"):
            z.writestr(shot + ".png", "test-only placeholder")
        for phase in ("baseline", "upgrade", "journey", "unfolded"):
            folder = "upgrade" if phase == "baseline" else phase
            key = "legacy" if folder == "upgrade" else "watershed"
            h = "c" * 64 if phase == "unfolded" and changed else PIN
            z.writestr(f"{folder}/{phase}.txt",
                       f"INSTRUMENTATION_RESULT: result=OMNI_PASS {phase}\n"
                       f"INSTRUMENTATION_RESULT: {key}={h}\n"
                       "INSTRUMENTATION_RESULT: saved_tick=12\nINSTRUMENTATION_CODE: -1\n")
    with zipfile.ZipFile(buf) as z:
        return audit.check_guest(z, REV, audit.FIRST, 5, 6)


class ReleaseAuditTest(unittest.TestCase):
    def test_download_media_types_preserve_byte_verification(self):
        import hashlib
        import tempfile
        data = b"synthetic artifact"
        expected = hashlib.sha256(data).hexdigest()
        def transfer(command, stdout, check):
            self.assertTrue(check)
            self.assertIn("Accept: " + mime, command)
            stdout.write(data)
        with tempfile.TemporaryDirectory() as folder, patch.object(audit.subprocess, "run", transfer):
            for route, mime in [("actions/artifacts/19/zip", "application/json"),
                                ("releases/assets/23", "application/octet-stream")]:
                with self.subTest(route=route):
                    target = Path(folder) / route.split("/")[0]
                    meta = dict(size_in_bytes=len(data), digest="sha256:" + expected)
                    self.assertEqual(audit.download(route, target, meta), expected)
                    with self.assertRaises(ValueError):
                        audit.download(route, target.with_suffix(".bad"), dict(meta, digest="sha256:" + PIN))

    def test_main_and_repo_scope(self):
        self.assertEqual(audit.check_context(ENV), REV)
        for key, bad in dict(GITHUB_REF="refs/tags/main", GITHUB_EVENT_NAME="pull_request",
                             GITHUB_REPOSITORY="elsewhere/AETHERB0X", GITHUB_SHA="d" * 40,
                             REVISION="main").items():
            with self.subTest(key=key), self.assertRaises(ValueError):
                audit.check_context(dict(ENV, **{key: bad}))

    def test_progression(self):
        audit.advancement("0.4.10", 10, dict(OLD, tag="v0.4.9"))
        for name, code in [("0.4.0", 6), ("0.3.1", 9), ("0.4.1", 5), ("0.4.1", 1),
                           ("0.4.1-dev", 6), ("0.04.1", 6), ("1.0.0", 2100000001)]:
            with self.subTest(name=name, code=code), self.assertRaises(ValueError):
                audit.advancement(name, code, OLD)

    def test_wrong_branch_run_job_or_attempt(self):
        repo = {"full_name": audit.REPO}
        run = dict(repository=repo, head_repository=repo, head_sha=REV, head_branch="living-history-v050",
                   path=".github/workflows/aetherbox-journey.yml", event="workflow_dispatch",
                   status="completed", conclusion="success", id=5, run_attempt=1)
        jobs = [dict(name=name, head_sha=REV, run_id=5, run_attempt=1, conclusion="success")
                for name in ("arm64", "journey")]
        audit.check_run(run, jobs, REV, True)
        for key, bad in dict(path=".github/workflows/other.yml", event="pull_request",
                             head_repository={"full_name": "fork/AETHERB0X"}, head_sha="1" * 40,
                             head_branch="feature", conclusion="failure", run_attempt=2).items():
            with self.subTest(key=key), self.assertRaises(ValueError):
                audit.check_run(dict(run, **{key: bad}), jobs, REV, True)
        for bad in [jobs[:1], [jobs[0], dict(jobs[1], conclusion="skipped")],
                    [dict(jobs[0], run_id=6), jobs[1]]]:
            with self.assertRaises(ValueError):
                audit.check_run(run, bad, REV, True)

    def test_journey_identity_and_reopen(self):
        self.assertEqual(guest()["legacyTick"], 12)
        for kwargs in [dict(changed=True), dict(baseline="c" * 40), dict(wrong_code=True)]:
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                guest(**kwargs)

    def test_android_identity(self):
        info = (f"package: name='{audit.PACKAGE}' versionCode='6' versionName='0.5.0'\n"
                "minSdkVersion:'26'\ntargetSdkVersion:'35'\n"
                "  uses-feature: name='android.hardware.vulkan.level' version='1'\n"
                "native-code: 'arm64-v8a' \n")
        signer = ("Verified using v2 scheme (APK Signature Scheme v2): true\n"
                  "Verified using v3 scheme (APK Signature Scheme v3): true\n"
                  "Number of signers: 1\nSigner #1 certificate SHA-256 digest: " + audit.CERT + "\n")
        self.assertEqual(audit.check_android(info, signer, "0.5.0"), 6)
        for a, b in [(info.replace("arm64-v8a", "x86_64"), signer),
                     (info.replace("arm64-v8a", "arm64-v8a' 'x86_64"), signer),
                     (info.replace(audit.PACKAGE, audit.PACKAGE + ".preview"), signer),
                     (info.replace("0.5.0", "0.6.0"), signer),
                     (info, signer.replace(audit.CERT, PIN)), (info, signer.replace("signers: 1", "signers: 2")),
                     (info, signer.replace("true", "false", 1))]:
            with self.assertRaises(ValueError):
                audit.check_android(a, b, "0.5.0")

    def test_elf_loads(self):
        binary = bytearray(120)
        binary[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<HH", binary, 16, 3, 183)
        struct.pack_into("<Q", binary, 32, 64)
        struct.pack_into("<HH", binary, 54, 56, 1)
        struct.pack_into("<II6Q", binary, 64, 1, 5, 0, 0, 0, 0, 0, 16384)
        audit.check_elf(binary)
        for offset, value in [(18, 62), (64, 0), (112, 4096), (80, 1)]:
            bad = bytearray(binary)
            struct.pack_into("<H", bad, offset, value)
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                audit.check_elf(bad)

    def test_inventory(self):
        names = {"player.apk", "SHA256SUMS.txt"}
        valid = PIN + "  player.apk\n"
        self.assertEqual(audit.checksums(valid, names), {"player.apk": PIN})
        for bad in [valid + valid, valid + PIN + "  more\n", "", "zzz  player.apk\n",
                    valid.replace("player", "../player")]:
            with self.assertRaises(ValueError):
                audit.checksums(bad, names)

    def test_release_asset_identity(self):
        item = dict(name="Player.apk", state="uploaded",
                    browser_download_url=f"https://github.com/{audit.REPO}/releases/download/v0.5.0/Player.apk")
        release = dict(draft=False, prerelease=False, assets=[item], tag_name="v0.5.0")
        self.assertEqual(audit.assets(release), {"Player.apk": item})
        for change in [dict(draft=True), dict(prerelease=True), dict(assets=[item, item]),
                       dict(assets=[dict(item, name="../Player.apk")]),
                       dict(assets=[dict(item, browser_download_url="https://example.invalid/file")])]:
            with self.assertRaises(ValueError):
                audit.assets(dict(release, **change))

    def test_all_stages_enforce_latest_and_revision(self):
        release = {"id": 8, "tag_name": "v0.5.0", "target_commitish": REV}
        manifest = {"buildCommit": REV, "versionCode": 6, "upgradedFrom": OLD}
        for stage, expected in [("qualify", 7), ("published", 7), ("latest", 8), ("inspect", 8)]:
            base = "f811fa75f60a30e930664893d3c8299a721283c3"
            answers = {"compare/" + base + "...main": {"merge_base_commit": {"sha": base}},
                       "compare/" + base + "..." + REV: {"merge_base_commit": {"sha": base}, "ahead_by": 1,
                           "files": [{"filename": "README.md", "status": "modified"}]}, "releases/8": release, "branches/living-history-v050": {"commit": {"sha": REV}},
                       "releases/latest": {"id": expected}}
            with self.subTest(stage=stage), patch.object(audit.subprocess, "check_output", return_value=REV), \
                 patch.object(audit, "prior", return_value=OLD), patch.object(audit, "candidate", return_value=("v0.5.0", 6)), \
                 patch.object(audit, "qualified_run", return_value={"id": 2, "run_attempt": 1}), \
                 patch.object(audit, "journey", return_value={}), patch.object(audit, "tag_commit", return_value=REV), \
                 patch.object(audit, "release_files", return_value=(manifest, PIN)), \
                 patch.object(audit, "github", side_effect=answers.__getitem__):
                env = dict(ENV, STAGE=stage)
                receipt = audit.audit(Path("."), env)
                self.assertEqual(receipt["phase"], stage)
                self.assertEqual("guest" in receipt, stage != "inspect")
                self.assertEqual("apkSha256" in receipt, stage != "qualify")
                answers["releases/latest"]["id"] = 99
                with self.assertRaises(ValueError):
                    audit.audit(Path("."), env)

    def test_maintenance_rejects_changes_to_the_game(self):
        base = "f811fa75f60a30e930664893d3c8299a721283c3"
        history = {"merge_base_commit": {"sha": base}}
        changes = dict(history, ahead_by=1,
                       files=[{"filename": "apps/aetherbox/src/lib.rs", "status": "modified"}])
        with patch.object(audit, "github", side_effect=[history, changes]), self.assertRaises(ValueError):
            audit.check_backport(REV)

    def test_dispatch_only_read_only_workflow(self):
        workflow = audit.APP.parents[1] / ".github/workflows/aetherbox-release-audit.yml"
        text = workflow.read_text("utf8")
        self.assertIn("  workflow_dispatch:\n", text)
        self.assertIn("permissions:\n  actions: read\n  contents: read\n", text)
        self.assertIn("persist-credentials: false", text)
        self.assertNotRegex(text, r"secrets\.|:\s*write\b|pull_request|\bpush:|\benvironment:")
        for line in text.splitlines():
            if "uses:" in line:
                self.assertRegex(line, r"@[0-9a-f]{40}$")


if __name__ == "__main__":
    unittest.main(verbosity=2)
