#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline release controller tests. Only inert placeholder bytes and mocked service calls."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_controller as c

REV = "1" * 40
TAG = "v0.5.0"
APK = f"AETHERB0X-{TAG}-arm64.apk"
SOURCE = f"AETHERB0X-{TAG}-source.zip"
PREVIOUS = dict(tag="v0.4.0", sha256=c.audit.FIRST_APK, versionCode=5, commit=c.audit.FIRST, id=5)
BASE = dict(revision=REV, repository=c.REPO, tag=TAG, versionCode=6, previous=PREVIOUS,
            playerRun=10, playerAttempt=1, engineRun=11, engineAttempt=1,
            guest=dict(artifactId=1, sha256="2" * 64, legacyTick=10, watershedTick=18))
IDS = {"qualify": 40, "published": 41, "latest": 42}


def mock_bundle(args):
    assets = args.assets
    assets.mkdir()
    for name in ["Release-notes.md", "Screenshots.zip", "Android-gameplay.mp4", "Android-unfolded.mp4",
                 "Desktop-Vulkan.mp4", "Guide.html", "Playable-worlds.zip", "Qualification.zip"]:
        (assets / name).write_bytes(b"placeholder")
    with zipfile.ZipFile(args.unsigned, "x") as z:
        z.writestr("placeholder", b"fixture")
    (assets / APK).write_bytes(args.unsigned.read_bytes())
    with zipfile.ZipFile(assets / SOURCE, "x") as z:
        z.writestr("sample", "placeholder")
        z.comment = REV.encode()
    rows = []
    for file in assets.iterdir():
        rows.append(dict(file=file.name, sha256=c.digest(file), size=file.stat().st_size,
                         url=f"https://github.com/{c.REPO}/releases/download/{TAG}/{file.name}"))
    m = dict(name=f"AETHERB0X {TAG} · Synthetic", tag=TAG, versionName=TAG[1:], versionCode=6,
             apk=APK, abi="arm64-v8a", package=c.audit.PACKAGE, signingCertificateSha256=c.audit.CERT,
             releaseCommit=REV, buildCommit=REV, upgradedFrom=PREVIOUS, files=rows,
             unsignedSha256=c.digest(args.unsigned))
    c.stamp(assets / "release-manifest.json", m)
    sums = "".join(c.digest(file) + "  " + file.name + "\n" for file in assets.iterdir())
    path = assets / "SHA256SUMS.txt"
    path.write_bytes(sums.encode())
    args.checksums_sha256 = c.digest(path)
    c.stamp(args.state / "signed.json", dict(revision=REV, tag=TAG, versionCode=6, auditRun=40,
            unsignedSha256=m["unsignedSha256"], apkSha256=c.digest(assets / APK),
            signingCertificateSha256=c.audit.CERT))


class RepositoryIdentityTest(unittest.TestCase):
    def test_require_live_public_project(self):
        project = dict(id=1519780422, full_name="ShamelesAbyss/AETHERB0X",
                       private=False, visibility="public", archived=False, default_branch="main")
        c.check_repository(project)
        for key, wrong in (("id", 123), ("full_name", "Other/AETHERB0X"),
                           ("private", True), ("private", 0), ("visibility", "internal"),
                           ("visibility", "private"), ("archived", True), ("default_branch", "dev")):
            with self.subTest(key=key, value=wrong):
                with self.assertRaises(ValueError):
                    c.check_repository({**project, key: wrong})
                with self.assertRaises(ValueError):
                    c.check_repository({k: v for k, v in project.items() if k != key})


class FakeService:
    def __init__(self):
        self.dispatched, self.uploaded, self.data = [], [], {}
        self.release = self.tag = self.interrupt = None
        self.latest, self.creations = 5, 0
        self.invalid = None

    def gh(self, *args, body=None, cwd=None):
        if args[:2] == ("workflow", "run"):
            phase = body["phase"]
            self.dispatched.append(phase)
            if self.interrupt == "dispatch":
                raise InterruptedError()
            return f"https://github.com/{c.REPO}/actions/runs/{IDS[phase]}"
        assert args[:3] == ("release", "upload", TAG) and args[-2:] == ("--repo", c.REPO)
        for n in args[3:-2]:
            assert n not in self.uploaded
            self.uploaded.append(n)
            value = (cwd / n).read_bytes()
            self.data[n] = value
            self.release["assets"].append(dict(name=n, state="uploaded", size=len(value),
                digest="sha256:" + sha256(value).hexdigest(),
                browser_download_url=f"https://github.com/{c.REPO}/releases/download/{TAG}/{n}"))
            if self.interrupt == "upload":
                raise InterruptedError()

    def write(self, method, endpoint, body):
        if (method, endpoint) == ("POST", "git/tags"):
            assert body["object"] == REV
            return {"sha": "2" * 40}
        if (method, endpoint) == ("POST", "git/refs"):
            assert not self.tag
            self.tag = {"ref": body["ref"], "object": {"type": "tag"}}
        elif (method, endpoint) == ("POST", "releases"):
            assert not self.release and body["draft"]
            self.release = dict(body, id=6, assets=[])
            self.creations += 1
        else:
            assert (method, endpoint) == ("PATCH", "releases/6")
            if "draft" in body:
                assert body == {"draft": False, "make_latest": "false"}
                self.release["draft"] = False
            else:
                assert body == {"make_latest": "true"} and not self.release["draft"]
                self.latest = 6
                if self.interrupt == "promote":
                    raise InterruptedError()
        return self.release

    def github(self, endpoint):
        if endpoint.startswith("git/matching-refs/"):
            return [self.tag] if self.tag else []
        if endpoint == "releases?per_page=100":
            return [self.release] if self.release else []
        if endpoint == "releases/6":
            return self.release
        if endpoint in ("releases/latest", "releases/tags/v0.4.0"):
            return {"id": self.latest if endpoint.endswith("latest") else 5}
        assert endpoint.startswith("actions/runs/")
        number = int(endpoint.split("/")[2])
        if endpoint.endswith("/jobs"):
            result = "skipped" if self.invalid == "job" else "success"
            return dict(total_count=1, jobs=[dict(name="audit", run_id=number, run_attempt=1,
                                                  conclusion=result, head_sha=REV)])
        if "artifacts?" in endpoint:
            return dict(artifacts=[dict(name=f"aetherbox-audit-{number}-1", id=number, size_in_bytes=600,
                        expired=self.invalid == "expired", workflow_run=dict(id=number, head_sha=REV))])
        repo = {"full_name": c.REPO}
        return dict(id=number, event="workflow_dispatch", head_sha=REV, head_branch="main",
                    path=".github/workflows/" + c.FLOW, repository=repo, head_repository=repo,
                    run_attempt=1, status="completed", conclusion="success")

    def download(self, endpoint, path, item):
        phase, = [p for p, number in IDS.items() if number == item["id"]]
        proof = dict(BASE, phase=phase, auditRun=item["id"], auditAttempt=1)
        if phase != "qualify":
            proof.update(releaseId=6, releaseCommit=REV, apkSha256=sha256(self.data[APK]).hexdigest(),
                         checksumsSha256=sha256(self.data["SHA256SUMS.txt"]).hexdigest())
        if self.invalid == "receipt":
            proof["revision"] = "0" * 40
        with zipfile.ZipFile(path, "x") as z:
            z.writestr("aetherbox-receipt.json", json.dumps(proof))

    def asset(self, path, item):
        raw = self.data[item["name"]]
        if self.invalid == "download" and item["name"] == APK:
            raw += b"changed"
        path.write_bytes(raw)
        return c.digest(path)

    def guard(self, revision, allowed):
        assert revision == REV and self.latest in allowed


class ControllerTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = Path(d.name)
        self.args = SimpleNamespace(state=root, revision=REV, assets=root / "bundle", unsigned=root / "unsigned.zip",
                                    stage="qualify", player_run="10", engine_run="11", previous_tag="v0.4.0",
                                    published_run=None, latest_run=None)
        self.remote = r = FakeService()
        for p in (patch.multiple(c, gh=r.gh, github=r.github, write=r.write, guard=r.guard),
                  patch.object(c, "verify_source"), patch.object(c, "baselines", return_value=BASE),
                  patch.multiple(c.audit, asset=r.asset, download=r.download),
                  patch.object(c.audit, "inspect_apk", return_value=6),
                  patch.object(c.audit, "tag_commit", return_value=REV),
                  patch.object(c.subprocess, "run", side_effect=AssertionError("No subprocess allowed")),
                  patch.object(c.subprocess, "check_output", side_effect=AssertionError("No subprocess allowed"))):
            p.start()
            self.addCleanup(p.stop)

    def prepare(self):
        c.operate(self.args)
        mock_bundle(self.args)
        self.args.stage = "publish"

    def test_qualification_publication_repeat(self):
        self.prepare()
        c.operate(self.args)
        c.operate(self.args)
        self.assertEqual(self.remote.latest, 6)
        self.assertEqual(self.remote.creations, 1)
        self.assertEqual(self.remote.dispatched, ["qualify", "published", "latest"])
        self.assertEqual(len(self.remote.uploaded), 12)

    def test_interrupted_upload_and_promotion(self):
        self.prepare()
        for interruption in ("upload", "promote"):
            self.remote.interrupt = interruption
            with self.assertRaises(InterruptedError):
                c.operate(self.args)
        self.remote.interrupt = None
        c.operate(self.args)
        self.assertEqual(len(self.remote.uploaded), 12)
        self.assertEqual(self.remote.creations, 1)
        self.assertTrue((self.args.state / "latest.json").is_file())

    def test_unknown_dispatch_does_not_retry(self):
        self.remote.interrupt = "dispatch"
        with self.assertRaises(InterruptedError):
            c.operate(self.args)
        with self.assertRaisesRegex(ValueError, "unknown"):
            c.operate(self.args)
        self.args.qualify_run = "40"
        c.operate(self.args)
        self.assertEqual(self.remote.dispatched, ["qualify"])

    def test_conflicting_draft_never_overwritten(self):
        self.prepare()
        self.remote.interrupt = "upload"
        with self.assertRaises(InterruptedError):
            c.operate(self.args)
        self.remote.release["assets"][0]["digest"] = "wrong"
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            c.operate(self.args)
        self.assertEqual(self.remote.latest, 5)
        self.assertEqual(len(self.remote.uploaded), 1)

    def test_download_mismatch_does_not_promote(self):
        self.prepare()
        self.remote.invalid = "download"
        with self.assertRaisesRegex(ValueError, "Asset hash mismatch"):
            c.operate(self.args)
        self.assertEqual(self.remote.latest, 5)

    def test_malformed_or_untrusted_proof_rejected(self):
        for invalid in ("receipt", "job", "expired"):
            self.remote.invalid = invalid
            with self.subTest(case=invalid), self.assertRaises(ValueError):
                c.operate(self.args)
        self.assertFalse((self.args.state / "qualify.json").exists())

    def test_every_signing_receipt_field_pinned(self):
        self.prepare()
        signed = c.read(self.args.state / "signed.json")
        proof = c.read(self.args.state / "qualify.json")
        for key in signed:
            with self.subTest(key=key), self.assertRaises(ValueError):
                c.signature(proof, {**signed, key: False}, signed["apkSha256"], signed["unsignedSha256"])

    def test_extra_asset_rejected_before_tag_creation(self):
        self.prepare()
        (self.args.assets / "unexpected.txt").write_bytes(b"private")
        with self.assertRaisesRegex(ValueError, "release folder"):
            c.operate(self.args)
        self.assertIsNone(self.remote.tag)

    def test_changed_payload(self):
        self.prepare()
        alt = self.args.state / "other.zip"
        with zipfile.ZipFile(alt, "x") as z:
            z.writestr("placeholder", b"changed")
        with self.assertRaisesRegex(ValueError, "entry changed"):
            c.same_entries(self.args.unsigned, alt)


if __name__ == "__main__":
    unittest.main(verbosity=2)
