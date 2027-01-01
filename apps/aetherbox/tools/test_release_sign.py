#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Offline signer boundary tests. No Android tools, account credentials or DPAPI calls."""
import io
import json
import os
from pathlib import Path
from types import SimpleNamespace
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_sign as sign

REV = "a" * 40
TAG = "v0.5.0"
PROOF = dict(revision=REV, tag=TAG, versionCode=6, auditRun=53, previous={"id": 42})
CANARY = "synthetic value ! 0123"


class SignerBoundaryTest(unittest.TestCase):
    def setUp(self):
        # The local build wrapper supplies project-specific TEMP and TMP.
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.vault = self.root / "mock-enrollment"
        self.vault.write_bytes(b"synthetic record")
        self.state = self.root / "state"
        self.state.mkdir()
        self.unsigned = self.state / "unsigned.apk"
        self.pending = self.state / "signing-incomplete.apk"
        self.signed = self.state / ("AETHERB0X-" + TAG + "-arm64.apk")
        self.receipt = self.state / "signed.json"
        self.unsigned.write_bytes(b"synthetic build")
        self.trusted_pin = sign.digest(self.unsigned)
        self.t = {name: self.root / name for name in ("java", "keytool", "jar", "align", "aapt")}
        for path in self.t.values():
            path.write_bytes(path.name.encode())
        self.record = dict(repo=sign.audit.REPO, alias="mock", secret=CANARY,
                           key=str(self.root / "inert-file"),
                           tools={name: sign.digest(p) for name, p in self.t.items()})
        (self.root / "inert-file").write_bytes(b"inert placeholder")
        self.run = self.stub(subprocess, "run", side_effect=AssertionError("No real process"))
        self.stub(subprocess, "Popen", side_effect=AssertionError("No real process"))
        self.stub(subprocess, "check_output", side_effect=AssertionError("No real process"))
        self.stub(sign.getpass, "getpass", side_effect=AssertionError("No real enrollment"))
        self.private = self.stub(sign, "private_bytes", side_effect=AssertionError("No real DPAPI"))
        self.guard = self.stub(sign.controller, "guard")
        self.stub(sign.controller, "baselines", side_effect=AssertionError("No network"))
        self.stub(sign.controller, "receipt", side_effect=AssertionError("No network"))
        self.stub(sign.controller, "github", side_effect=AssertionError("No network"))

    def stub(self, obj, name, **kwargs):
        context = patch.object(obj, name, **kwargs)
        self.addCleanup(context.stop)
        return context.start()

    def operate(self):
        return sign.operate(self.state, REV, self.vault, self.t, self.trusted_pin)

    def stage(self):
        self.stub(sign, "recorded_source", return_value=PROOF)
        self.pair = self.stub(sign, "verified_pair", return_value=(self.unsigned, sign.digest(self.unsigned)))
        self.private.side_effect = lambda data, protect: json.dumps(self.record).encode()
        self.cert = self.stub(sign, "certificate", return_value=sign.audit.CERT)
        self.signer = self.stub(sign, "sign_file", side_effect=lambda *args: self.pending.write_bytes(b"signed"))
        self.stub(sign.controller, "same_entries")
        self.inspect = self.stub(sign.audit, "inspect_apk", return_value=6)

    def test_passphrase_is_stdin_only_and_java_overrides_removed(self):
        self.run.side_effect = None
        self.run.return_value = SimpleNamespace(returncode=0, stdout=b"")
        blocked = ("JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS",
                   "CLASSPATH", "GH_TOKEN", "GITHUB_TOKEN")
        with patch.object(os, "environ", {k: "unsafe" for k in blocked}):
            sign.sign_file(self.t, self.root / "inert-file", "mock", CANARY, self.unsigned, self.pending)
        args, kw = self.run.call_args
        self.assertNotIn(CANARY, str(args))
        self.assertEqual(kw["input"], (CANARY + "\n").encode())
        self.assertEqual(kw["stderr"], subprocess.DEVNULL)
        self.assertFalse(set(blocked) & kw["env"].keys())
        argv = args[0]
        self.assertEqual(argv[argv.index("--ks-pass") + 1], "stdin")
        for scheme, enabled in ((1, "false"), (2, "true"), (3, "true"), (4, "false")):
            self.assertEqual(argv[argv.index(f"--v{scheme}-signing-enabled") + 1], enabled)

    def test_invalid_input_never_reaches_process(self):
        for value in ["", "one\ntwo", "one\rtwo", "one\0two"]:
            with self.subTest(length=len(value)), self.assertRaises(ValueError):
                sign.invoke(["placeholder"], value)
        self.run.assert_not_called()

    def test_failed_key_operation_does_not_echo_output(self):
        self.run.side_effect = None
        self.run.return_value = SimpleNamespace(returncode=1, stdout=CANARY.encode())
        with self.assertRaises(ValueError) as result:
            sign.invoke(["placeholder"], CANARY)
        self.assertNotIn(CANARY, str(result.exception))

    def test_existing_enrollment_and_noninteractive_sessions_refused(self):
        interactive = Mock()
        interactive.isatty.return_value = True
        with patch.object(sys, "stdin", interactive), patch.object(sys, "stderr", interactive):
            with self.assertRaises(ValueError):
                sign.enroll(self.vault, self.t)
        with patch.object(sys, "stdin", io.StringIO()):
            with self.assertRaises(ValueError):
                sign.enroll(self.root / "absent", self.t)
        self.private.assert_not_called()
        self.assertEqual(self.vault.read_bytes(), b"synthetic record")

    def test_ci_refused_before_tool_or_vault_access(self):
        tool_lookup = self.stub(sign, "tools", side_effect=AssertionError("No tool lookup"))
        for name in ("GITHUB_ACTIONS", "CI"):
            with patch.object(sys, "argv", ["release_sign.py", "sign"]), \
                 patch.object(os, "environ", {name: "true"}), self.assertRaises(ValueError):
                sign.main()
        tool_lookup.assert_not_called()
        self.private.assert_not_called()

    def test_relative_or_escaping_paths_refused(self):
        for path in [Path("relative"), self.state / ".." / "outside", self.state / "value:stream",
                     self.state / "OneDrive - Sync" / "private", self.state / "trailing."]:
            with self.subTest(path=path.name), self.assertRaises(ValueError):
                sign.local(path, False)
        attrs = SimpleNamespace(st_mode=sign.stat.S_IFDIR, st_file_attributes=sign.stat.FILE_ATTRIBUTE_REPARSE_POINT)
        with patch.object(Path, "lstat", return_value=attrs), self.assertRaises(ValueError):
            sign.local(self.unsigned)

    def test_conflicting_android_roots_refused(self):
        paths = dict(ANDROID_HOME=str(self.root), ANDROID_SDK_ROOT=str(self.state), JAVA_HOME=str(self.root))
        with patch.object(os, "environ", paths), patch.object(sign, "local") as probe, self.assertRaises(ValueError):
            sign.tools()
        probe.assert_not_called()

    def test_build_handoff_identity_and_integrity(self):
        self.stub(sign, "account", return_value="1" * 64)
        checked = self.stub(sign, "check_unsigned")
        pin = sign.digest(self.unsigned)
        record = dict(revision=REV, auditRun=53, builder="2" * 64, unsignedSha256=pin, cleanBuilds=2)
        approved = self.state / "approved.json"
        report = self.state / "build.json"
        sign.controller.stamp(approved, {"unsignedSha256": pin})
        for key, wrong in dict(builder="1" * 64, unsignedSha256="3" * 64, revision="b" * 40,
                               cleanBuilds=1, auditRun=99, unrecognized=True).items():
            report.write_text(json.dumps({**record, key: wrong}), encoding="utf8")
            with self.subTest(field=key), self.assertRaises(ValueError):
                sign.verified_pair(self.state, PROOF, self.t, self.trusted_pin)
        checked.assert_not_called()
        report.write_text(json.dumps(record), encoding="utf8")
        with self.assertRaises(ValueError):
            sign.verified_pair(self.state, PROOF, self.t, "3" * 64)
        approved.write_text(json.dumps({"unsignedSha256":"4" * 64}), encoding="utf8")
        with self.assertRaises(ValueError):
            sign.verified_pair(self.state, PROOF, self.t, self.trusted_pin)
        approved.write_text(json.dumps({"unsignedSha256":pin}), encoding="utf8")
        self.assertEqual(sign.verified_pair(self.state, PROOF, self.t, self.trusted_pin), (self.unsigned, pin))
        checked.assert_called_once()
        self.unsigned.write_bytes(b"different")
        with self.assertRaises(ValueError):
            sign.verified_pair(self.state, PROOF, self.t, self.trusted_pin)
        self.private.assert_not_called()

    @unittest.skipUnless(os.name == "nt" and sys.flags.isolated, "Windows isolated launcher")
    def test_launcher_enforces_builder_separation_and_external_pin(self):
        simulated_vault = self.root / "AETHERB0X/production/identity.dpapi"
        simulated_vault.parent.mkdir(parents=True)
        simulated_vault.write_bytes(b"simulated vault marker only")
        self.stub(sign, "tools", return_value=self.t)
        build = self.stub(sign, "build_only")
        operate = self.stub(sign, "operate")
        def launch(action, pin):
            argv = ["release_sign.py", action, "--revision", REV, "--state", str(self.state),
                    "--unsigned-sha256", pin]
            with patch.object(sys, "argv", argv), patch.object(os, "environ", {"LOCALAPPDATA": str(self.root)}):
                sign.main()
        pin = sign.digest(self.unsigned)
        with self.assertRaises(ValueError):
            launch("build", pin)
        build.assert_not_called()
        with self.assertRaises(ValueError):
            launch("sign", "c" * 64)
        operate.assert_not_called()
        self.assertFalse((self.state / "approved.json").exists())
        launch("sign", pin)
        operate.assert_called_once()
        self.assertEqual(operate.call_args.args[-1], pin)
        self.assertEqual(sign.controller.read(self.state / "approved.json")["unsignedSha256"], pin)
        self.private.assert_not_called()

    def test_stale_or_missing_qualification_fails_before_decryption(self):
        sign.controller.stamp(self.state / "request.json", {"revision": REV})
        sign.controller.stamp(self.state / "qualify.json", PROOF)
        with self.assertRaises(ValueError):
            sign.recorded_source(self.state, "b" * 40)
        self.guard.assert_not_called()
        with self.assertRaises(ValueError):
            self.operate()
        self.private.assert_not_called()

    def test_failed_build_or_changed_main_prevents_key_use(self):
        self.stage()
        self.pair.side_effect = ValueError("Non-reproducible")
        with self.assertRaises(ValueError):
            self.operate()
        self.pair.side_effect = None
        self.guard.side_effect = ValueError("Main changed")
        with self.assertRaises(ValueError):
            self.operate()
        self.private.assert_not_called()
        self.signer.assert_not_called()

    def test_unsigned_identity_and_packaging(self):
        self.run.side_effect = None
        self.run.return_value = SimpleNamespace(returncode=0)
        meta = (f"package: name='{sign.audit.PACKAGE}' versionCode='6' versionName='0.5.0'\n"
                "minSdkVersion:'26'\ntargetSdkVersion:'35'\n"
                "  uses-feature: name='android.hardware.vulkan.level' version='1'\n"
                "native-code: 'arm64-v8a'\n")
        subprocess.check_output.side_effect = None
        self.stub(sign.audit, "check_elf")
        for name, mode in [("plain", zipfile.ZIP_STORED), ("compressed", zipfile.ZIP_DEFLATED)]:
            path = self.root / (name + ".zip")
            with zipfile.ZipFile(path, "x", compression=mode) as z:
                z.writestr("AndroidManifest.xml", "placeholder")
                z.writestr("classes.dex", "placeholder")
                z.writestr("lib/arm64-v8a/libaetherbox_android.so", "placeholder")
            subprocess.check_output.return_value = meta
            if name == "compressed":
                with self.assertRaises(ValueError):
                    sign.check_unsigned(path, self.t, PROOF)
                continue
            sign.check_unsigned(path, self.t, PROOF)
            changes = [
                meta.replace("versionCode='6'", "versionCode='5'"),
                meta.replace("0.5.0", "0.5.1"),
                meta.replace("arm64-v8a", "x86_64"),
                meta + "native-code: 'x86_64'\n",
                meta.replace("minSdkVersion:'26'", "minSdkVersion:'35'"),
                meta.replace("android.hardware.vulkan.level", "android.hardware.camera"),
                meta.replace(sign.audit.PACKAGE, sign.audit.PACKAGE + ".preview")]
            for i, changed in enumerate(changes):
                subprocess.check_output.return_value = changed
                with self.subTest(case=i), self.assertRaises(ValueError):
                    sign.check_unsigned(path, self.t, PROOF)

    def test_branch_move_after_signing_blocks_promotion(self):
        self.stage()
        self.guard.side_effect = [None, ValueError("Main changed")]
        with self.assertRaises(ValueError):
            self.operate()
        self.assertTrue(self.pending.exists())
        self.assertFalse(self.signed.exists())
        self.assertFalse(self.receipt.exists())

    def test_missing_vault_and_incomplete_output_preserved(self):
        self.stage()
        with self.assertRaises(ValueError):
            sign.operate(self.state, REV, self.root / "missing", self.t, self.trusted_pin)
        self.pending.write_bytes(b"interrupted")
        with self.assertRaises(ValueError):
            self.operate()
        self.assertEqual(self.pending.read_bytes(), b"interrupted")
        self.private.assert_not_called()
        self.signer.assert_not_called()

    def test_wrong_repository_tool_or_certificate_refused(self):
        self.stage()
        self.record["repo"] = "different"
        with self.assertRaises(ValueError):
            self.operate()
        self.record["repo"] = sign.audit.REPO
        self.cert.return_value = "0" * 64
        with self.assertRaises(ValueError):
            self.operate()
        self.cert.return_value = sign.audit.CERT
        for name in self.t:
            original = self.record["tools"][name]
            self.record["tools"][name] = "0" * 64
            with self.subTest(tool=name), self.assertRaises(ValueError):
                self.operate()
            self.record["tools"][name] = original
        self.signer.assert_not_called()
        self.assertFalse(self.receipt.exists())

    def test_tampered_input_refused_before_signing(self):
        self.stage()
        self.unsigned.write_bytes(b"changed")
        with self.assertRaises(ValueError):
            self.operate()
        self.signer.assert_not_called()

    def test_verification_failure_keeps_pending_without_receipt(self):
        self.stage()
        self.inspect.return_value = 99
        with self.assertRaises(ValueError):
            self.operate()
        self.assertTrue(self.pending.exists())
        self.assertFalse(self.signed.exists())
        self.assertFalse(self.receipt.exists())

    def test_orphaned_receipt_cannot_trigger_another_signature(self):
        self.stage()
        sign.controller.stamp(self.receipt, {"auditRun": 999})
        with self.assertRaises(ValueError):
            self.operate()
        self.signer.assert_not_called()
        self.private.assert_not_called()
        self.assertFalse(self.signed.exists())

    def test_resume_revalidates_without_signing_twice(self):
        self.stage()
        with patch.object(sys, "stdout", io.StringIO()) as stream:
            self.operate()
            self.operate()
            self.assertNotIn(CANARY, stream.getvalue())
        self.assertEqual(self.signer.call_count, 1)
        self.assertEqual(self.private.call_count, 1)
        receipt = sign.controller.read(self.receipt)
        sign.controller.signature(PROOF, receipt, sign.digest(self.signed), sign.digest(self.unsigned))
        self.assertNotIn(CANARY, self.receipt.read_text("utf8"))
        with self.assertRaises(ValueError):
            sign.operate(self.state, REV, self.vault, self.t, "5" * 64)
        self.signed.write_bytes(b"changed after signing")
        with self.assertRaises(ValueError):
            self.operate()
        self.assertEqual(self.signer.call_count, 1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
