#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline regression tests using a tiny throwaway checkout and no Android credentials."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_bundle as bundle

audit, ctl = bundle.audit, bundle.controller
TITLE = "AETHERB0X v0.5.0 — Fixture"
README = """# Synthetic fixture

### In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
"""


def archive(path, name, content):
    with zipfile.ZipFile(path, "x") as z:
        z.writestr(name, content)


class BundleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.root = Path(tmp.name).resolve()
        repo = cls.root / "repo"
        app = repo / "apps/aetherbox"
        (app / "android/rust").mkdir(parents=True)
        (repo / "README.md").write_bytes(README.encode())
        for path in ("Cargo.toml", "android/rust/Cargo.toml"):
            (app / path).write_bytes(b'[package]\nversion = "0.5.0"\n')
        (app / "android/AndroidManifest.xml").write_bytes(
            b'<manifest xmlns:android="http://schemas.android.com/apk/res/android" '
            b'package="com.shamelessabyss.aetherbox" android:versionName="0.5.0" android:versionCode="6"/>')
        for k in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"):
            if k in os.environ:
                raise RuntimeError("Run in a clean Git environment")
        # Temp directories on Windows may inherit Administrators as their owner.
        # Trust only the throwaway fixture for the lifetime of these child processes.
        cls.enterClassContext(patch.dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                                         GIT_CONFIG_COUNT="1", GIT_CONFIG_KEY_0="safe.directory",
                                         GIT_CONFIG_VALUE_0=repo.as_posix()))
        def git(*args):
            return subprocess.check_output(["git", "-c", "user.name=Fixture", "-c",
                                            "user.email=fixture@localhost", "-c", "commit.gpgSign=false",
                                            "-c", "core.hooksPath=disabled", *args], cwd=repo)
        git("init", "--quiet")
        git("add", "--", "README.md", "apps")
        git("commit", "-qm", "Fixture")
        cls.rev = git("rev-parse", "HEAD").decode().strip()
        cls.enterClassContext(patch.object(ctl, "ROOT", repo))
        cls.enterClassContext(patch.object(audit, "APP", app))
        cls.enterClassContext(patch.object(audit, "inspect_apk", return_value=6))
        for mod, attr in ((audit, "github"), (ctl, "github"), (ctl, "gh")):
            cls.enterClassContext(patch.object(mod, attr, side_effect=AssertionError("Network disabled"),
                                               create=True))

    def setUp(self):
        d = Path(self.enterContext(tempfile.TemporaryDirectory(dir=self.root)))
        self.media, self.state, self.assets = d / "media", d / "state", d / "assets"
        self.media.mkdir()
        self.state.mkdir()
        self.apk = self.state / "AETHERB0X-v0.5.0-arm64.apk"
        archive(self.apk, "sample", b"synthetic data")
        (self.state / "unsigned.apk").write_bytes(self.apk.read_bytes())
        h = bundle.digest(self.apk)
        meta = dict(revision=self.rev, tag="v0.5.0", versionCode=6, auditRun=23)
        self.proof = dict(**meta, repository=audit.REPO, phase="qualify", auditAttempt=1,
                          playerRun=4, playerAttempt=1, engineRun=7, engineAttempt=1,
                          guest=dict(artifactId=33, legacyTick=1, watershedTick=2, sha256="4" * 64),
                          previous=dict(tag="v0.4.0", sha256=audit.FIRST_APK,
                                                                 versionCode=5, id=1, commit=audit.FIRST))
        ctl.stamp(self.state / "qualify.json", self.proof)
        ctl.stamp(self.state / "request.json", dict(revision=self.rev, previousTag="v0.4.0",
                                                   playerRun="4", engineRun="7"))
        ctl.stamp(self.state / "qualify.run.json", dict(id="23"))
        ctl.stamp(self.state / "signed.json", dict(**meta, unsignedSha256=h, apkSha256=h,
                                                  signingCertificateSha256=audit.CERT))
        ctl.stamp(self.state / "approved.json", dict(unsignedSha256=h))
        ctl.stamp(self.state / "build.json", dict(revision=self.rev, auditRun=23, builder="e" * 64,
                                                 unsignedSha256=h, cleanBuilds=2))
        (self.media / "Release-notes.md").write_bytes(("# " + TITLE + "\n").encode())
        (self.media / "Field-guide.html").write_bytes(b"<html>Fixture</html>")
        for n in ("Android-gameplay", "Android-unfolded", "Desktop-Vulkan"):
            (self.media / (n + ".mp4")).write_bytes(b"\0\0\0\x14ftypisom")
        archive(self.media / "Screenshots.zip", "sample.png", b"\x89PNG\r\n\x1a\nsample")
        raw = b"ABJ8fixture"
        archive(self.media / "Playable-worlds.zip", "sample.abj", raw + zlib.crc32(raw).to_bytes(4, "little"))
        archive(self.media / "Qualification.zip", "qualify.json", bundle.encoded(self.proof))

    def approve(self):
        return bundle.review(self.state, self.media, self.rev, TITLE)[1]

    def build(self, pin, path=None):
        return bundle.assemble(self.state, self.media, path or self.assets, self.rev, TITLE, pin)

    def test_replay_exact_inventory_and_controller_compatibility(self):
        approval = self.approve()
        pin = self.build(approval)
        self.assertEqual(pin, self.build(approval))
        self.assertEqual(pin, self.build(approval, self.assets.with_name("second")))
        self.assertEqual(pin, bundle.digest(self.assets / "SHA256SUMS.txt"))
        _, hashes, _ = ctl.local_bundle(self.state, self.proof, self.assets, self.state / "unsigned.apk", pin)
        self.assertEqual(len(hashes), 12)
        self.assertEqual(len(ctl.read(self.assets / "release-manifest.json")["files"]), 10)
        (self.assets / "Desktop-Vulkan.mp4").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.build(approval)
        self.assertEqual((self.assets / "Desktop-Vulkan.mp4").read_bytes(), b"changed")

    def test_partial_output_never_overwritten(self):
        self.assets.mkdir()
        (self.assets / "keep").write_bytes(b"existing")
        with self.assertRaises(ValueError):
            self.build(self.approve())
        self.assertEqual((self.assets / "keep").read_bytes(), b"existing")

    def test_cli_review_and_path_isolation(self):
        args = ["release_bundle.py", "review", "--state", str(self.state), "--media", str(self.media),
                "--revision", self.rev, "--name", TITLE]
        with patch.object(sys, "argv", args), patch("builtins.print") as report:
            bundle.main()
            report.assert_called_with("Review digest", self.approve())
            args[1] = "assemble"
            args.extend(["--assets", str(self.media / "other"), "--approval", self.approve()])
            with self.assertRaisesRegex(ValueError, "separate release"):
                bundle.main()

    def test_wrong_qualification_request(self):
        checkpoint = self.state / "request.json"
        checkpoint.write_bytes(bundle.encoded(dict(ctl.read(checkpoint), playerRun="5")))
        with self.assertRaisesRegex(ValueError, "qualification request"):
            self.approve()

    def test_source_verification_failure_leaves_no_output(self):
        with patch.object(ctl, "verify_source", side_effect=ValueError("bad archive")):
            with self.assertRaisesRegex(ValueError, "bad archive"):
                self.build(self.approve())
        self.assertFalse(self.assets.exists())

    def test_changed_media_and_extra_files(self):
        approval = self.approve()
        (self.media / "Field-guide.html").write_bytes(b"<html>Other</html>")
        with self.assertRaisesRegex(ValueError, "inputs changed"):
            self.build(approval)
        (self.media / "extra.txt").write_bytes(b"other")
        with self.assertRaises(ValueError):
            self.approve()

    def test_archive_rejects_unsafe_members_and_private_text(self):
        for name, content in (("../x.txt", b"other"), ("secret.jks", b"other"),
                              ("info.txt", b"file:///C:/Users/local/dev"), ("bad.abj", b"ABJinvalid")):
            with self.subTest(name=name):
                path = self.state / "Playable-worlds.zip"
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr(name, content)
                    data = b"ABJ8fixture"
                    z.writestr("good.abj", data + zlib.crc32(data).to_bytes(4, "little"))
                with self.assertRaises(ValueError):
                    bundle.validate_archive(path, self.proof)

    def test_wrong_proof_or_revision(self):
        with self.assertRaisesRegex(ValueError, "Qualification evidence changed"):
            bundle.validate_archive(self.media / "Qualification.zip", dict(self.proof, auditRun=24))
        with self.assertRaisesRegex(ValueError, "Wrong source"):
            bundle.review(self.state, self.media, "1" * 40, TITLE)

    def test_mismatched_payload_even_with_matching_signed_receipt(self):
        with zipfile.ZipFile(self.apk, "a") as z:
            z.writestr("extra", b"unapproved")
        with self.assertRaisesRegex(ValueError, "Signing receipt"):
            self.approve()
        receipt = self.state / "signed.json"
        receipt.write_bytes(bundle.encoded(dict(ctl.read(receipt), apkSha256=bundle.digest(self.apk))))
        with self.assertRaisesRegex(ValueError, "APK member"):
            self.approve()

    def test_missing_approval_or_partial_signing(self):
        (self.state / "approved.json").unlink()
        with self.assertRaises(ValueError):
            self.approve()
        (self.state / "signing-incomplete.apk").write_bytes(b"partial")
        with self.assertRaisesRegex(ValueError, "Incomplete signing"):
            self.approve()


if __name__ == "__main__":
    unittest.main()
