#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Trusted Windows controller only. Never install this on a pull-request runner."""
import argparse
import csv
import ctypes
from ctypes import wintypes
import getpass
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_controller as controller
import release_audit as audit
from release_audit import check, digest, strict

class Blob(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("data", ctypes.POINTER(ctypes.c_ubyte))]


def private_bytes(data, protect):
    """DPAPI user scope with UI disabled. No machine-wide fallback."""
    check(os.name == "nt" and 0 < len(data) < 65536, "Expected a small Windows credential")
    raw = (ctypes.c_ubyte * len(data)).from_buffer_copy(data)
    source, result = Blob(len(data), raw), Blob()
    fn = (ctypes.windll.crypt32.CryptProtectData if protect
          else ctypes.windll.crypt32.CryptUnprotectData)
    try:
        ok = fn(ctypes.byref(source), None, None, None, None, 1, ctypes.byref(result))
        check(ok, "Credential protection failed for this Windows identity")
        return ctypes.string_at(result.data, result.size)
    finally:
        ctypes.memset(raw, 0, len(data))
        if result.data:
            ctypes.memset(result.data, 0, result.size)
            ctypes.windll.kernel32.LocalFree(ctypes.cast(result.data, ctypes.c_void_p))


def local(path, exists=True):
    p = Path(path)
    check(p.is_absolute() and not str(p).startswith("\\\\") and ".." not in p.parts
          and ":" not in str(p)[2:] and all(not s.casefold().startswith("onedrive")
          and s == s.rstrip(" .") for s in p.parts), "Use a local non-synced absolute path")
    for part in (*reversed(p.parents), p):
        try:
            attrs = part.lstat()
        except FileNotFoundError:
            break
        check(not stat.S_ISLNK(attrs.st_mode) and not getattr(attrs, "st_file_attributes", 0)
              & stat.FILE_ATTRIBUTE_REPARSE_POINT, "Links and junctions are forbidden")
    check(not exists or p.exists(), "Missing trusted input")
    return p


def tools():
    check(Path(os.environ.get("ANDROID_SDK_ROOT") or os.environ["ANDROID_HOME"]) ==
          Path(os.environ["ANDROID_HOME"]), "Conflicting SDK roots")
    java = Path(os.environ["JAVA_HOME"]) / "bin"
    sdk = Path(os.environ["ANDROID_HOME"]) / "build-tools/35.0.0"
    return {name: local(p) for name,p in {
        "java": java / "java.exe", "keytool": java / "keytool.exe",
        "jar": sdk / "lib/apksigner.jar", "align": sdk / "zipalign.exe",
        "aapt": sdk / "aapt2.exe"}.items()}


def clean_env():
    env = os.environ.copy()
    for name in ("JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS", "CLASSPATH",
                 "GH_TOKEN", "GITHUB_TOKEN"):
        env.pop(name, None)
    return env


def invoke(command, secret):
    check(secret and not any(c in secret for c in "\r\n\0"), "Invalid local passphrase")
    proc = subprocess.run(command, input=(secret + "\n").encode("utf8"),
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          check=False, timeout=90, env=clean_env())
    check(proc.returncode == 0, "Key operation failed. Check the enrolled identity locally.")
    return proc.stdout


def certificate(t, key, alias, password):
    der = invoke([t["keytool"], "-exportcert", "-keystore", key, "-storetype", "PKCS12",
                  "-alias", alias], password)
    return hashlib.sha256(der).hexdigest()


def enroll(vault, t):
    check(sys.stdin.isatty() and sys.stderr.isatty(), "Enrollment requires a private interactive console")
    check(not vault.exists(), "Already enrolled. No credential was changed.")
    key = local(getpass.getpass("Existing AETHERB0X PKCS12 absolute path (hidden): ").strip('"'))
    check(key.suffix.lower() in (".p12", ".pfx") and key.is_file()
          and not key.is_relative_to(controller.ROOT), "Expected an external PKCS12 file")
    alias = getpass.getpass("Existing production alias (hidden): ")
    password = getpass.getpass("Keystore passphrase (hidden): ")
    check(certificate(t, key, alias, password) == audit.CERT, "Wrong signing identity")
    record = {"key":str(key), "alias":alias, "secret":password, "repo":audit.REPO,
              "tools":{k:digest(v) for k,v in t.items()}}
    data = private_bytes(json.dumps(record).encode(), True)
    check(json.loads(private_bytes(data, False)) == record, "DPAPI readback failed")
    vault.parent.mkdir(parents=True, exist_ok=True)
    local(vault.parent)
    with vault.open("xb") as f:
        f.write(data)
    print("Verified and enrolled the existing certificate for this Windows account.")


def check_unsigned(path, t, proof):
    subprocess.run([t["align"], "-c", "-P", "16", "4", path], check=True, env=clean_env())
    meta = subprocess.check_output([t["aapt"], "dump", "badging", path], text=True, env=clean_env())
    check(audit.check_manifest(meta, proof["tag"][1:]) == proof["versionCode"],
          "Build identity mismatch")
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        lib = "lib/arm64-v8a/libaetherbox_android.so"
        check(len(names)==len(set(names)) and [n for n in names if n.endswith(".so")]==[lib]
              and z.getinfo(lib).compress_type == zipfile.ZIP_STORED
              and z.getinfo(lib).file_size <= 128*audit.MIB, "Unexpected player payload")
        audit.check_elf(z.read(lib))


def sign_file(t, key, alias, password, unsigned, pending):
    check(not pending.exists(), "Refusing to replace a signing output")
    invoke([t["java"], "-jar", t["jar"], "sign", "--min-sdk-version", "26",
            "--ks", key, "--ks-type", "PKCS12", "--ks-key-alias", alias,
            "--ks-pass", "stdin", "--v1-signing-enabled", "false",
            "--v2-signing-enabled", "true", "--v3-signing-enabled", "true",
            "--v4-signing-enabled", "false", "--out", pending, unsigned], password)


def recorded_source(state, revision):
    request = controller.read(state / "request.json")
    check(request["revision"] == strict(revision, audit.SHA), "State belongs to another revision")
    previous = controller.read(state / "qualify.json")["previous"]
    controller.guard(revision, {previous["id"]})
    check((state/"qualify.run.json").is_file(), "Missing independent audit ID")
    base = controller.baselines(state, request)
    proof = controller.receipt(state, "qualify", base)
    check(proof["previous"]==previous and proof["revision"]==revision, "Qualification changed")
    return proof


def pair(state, proof, t):
    """Build two fresh archives from the qualified tree. Never run a checkout build hook."""
    rev, tag = proof["revision"], proof["tag"]
    outputs = []
    # Cargo's source identity can influence native code generation even after
    # debug path remapping. Re-extract both archives at the same absolute path.
    # Each pass has a fresh source directory, cargo cache, temp and output.
    with tempfile.TemporaryDirectory(dir=state, prefix="rebuild-") as tmp:
        root = Path(tmp)
        archive = root / "source.zip"
        subprocess.run(["git", "archive", "--format=zip", "--output="+str(archive), rev],
                       cwd=controller.ROOT, check=True)
        source_pin = digest(archive)
        for label in ("first", "second"):
            check(source_pin == digest(archive), "Source archive changed")
            source = root/"src"
            source.mkdir()
            with zipfile.ZipFile(archive) as z:
                check(z.comment == rev.encode(), "Source archive mismatch")
                z.extractall(source)
            build = root/label
            scratch = root/(label+"-tmp")
            scratch.mkdir()
            env = clean_env()
            env.update(CARGO_BUILD_BUILD_DIR=str(build/"cargo"), CARGO_BUILD_JOBS="2",
                       TMP=str(scratch), TEMP=str(scratch), TMPDIR=str(scratch))
            subprocess.run(["pwsh.exe", "-NoProfile", "-NonInteractive", "-File",
                            root/"src/apps/aetherbox/android/build-arm64.ps1",
                            "-Out", build, "-Sdk", env["ANDROID_HOME"]],
                           check=True, cwd=root, env=env)
            unsigned = build/f"AETHERB0X-{tag}-arm64-unsigned.apk"
            local(unsigned)
            check_unsigned(unsigned,t,proof)
            outputs.append(digest(unsigned))
            if label == "first":
                check(local(source).resolve() == local(root).resolve()/"src",
                      "Unexpected temporary source directory")
                source.rename(root/"completed-first-source")
        check(outputs[0] == outputs[1], "Clean builds differ")
        dest = state/"unsigned.apk"
        if not dest.exists():
            with unsigned.open("rb") as src, dest.open("xb") as dst:
                shutil.copyfileobj(src,dst)
        local(dest)
    check(outputs[0]==outputs[1]==digest(dest), "Reproduction failed")
    return dest, outputs[0]


def account():
    exe = local(Path(os.environ["SystemRoot"]) / "System32/whoami.exe")
    row = subprocess.check_output([exe, "/user", "/fo", "csv", "/nh"], env=clean_env())
    sid = next(csv.reader(row.decode("mbcs").splitlines()))[-1]
    return hashlib.sha256(strict(sid, r"S-1-[0-9-]+").encode()).hexdigest()


def build_only(state, revision, t):
    """Runs under a trusted *non-signing* account. Its state never holds a credential."""
    proof = recorded_source(state, revision)
    unsigned, pin = pair(state, proof, t)
    controller.guard(revision, {proof["previous"]["id"]})
    controller.stamp(state/"build.json", dict(revision=revision, auditRun=proof["auditRun"],
                     builder=account(), unsignedSha256=pin, cleanBuilds=2))
    print("Two matching clean builds", unsigned.name, pin)


def verified_pair(state, proof, t, pin):
    """Never execute a game build or an imported script in the signing account."""
    report = controller.read(local(state/"build.json"))
    check(strict(pin, audit.HASH) == controller.read(local(state/"approved.json"))["unsignedSha256"],
          "Independent build pin changed")
    builder = strict(report["builder"], audit.HASH)
    check(builder != account() and report == dict(revision=proof["revision"],
          auditRun=proof["auditRun"], builder=builder, unsignedSha256=pin, cleanBuilds=2),
          "Missing independent build proof")
    unsigned = local(state/"unsigned.apk")
    check(unsigned.stat().st_nlink == 1 and digest(unsigned) == pin, "Unsigned payload changed")
    check_unsigned(unsigned, t, proof)
    return unsigned, pin


def operate(state, revision, vault, t, pin):
    proof = recorded_source(state, revision)
    check(vault.is_file(), "One-time local enrollment required")
    signed = state / ("AETHERB0X-"+proof["tag"]+"-arm64.apk")
    pending = state / "signing-incomplete.apk"
    check(not pending.exists(), "Incomplete operation preserved for review")
    check(signed.exists() == (state/"signed.json").exists(), "Incomplete signing receipt")
    if not signed.exists():
        unsigned, unsigned_hash = verified_pair(state, proof, t, pin)
        controller.guard(revision, {proof["previous"]["id"]})
        check(local(vault).stat().st_size<65536, "Invalid enrollment data")
        identity = json.loads(private_bytes(vault.read_bytes(), False))
        check(identity["repo"]==audit.REPO and identity["tools"]=={k:digest(v) for k,v in t.items()},
              "Toolchain changed since enrollment")
        key = local(identity["key"])
        alias = identity["alias"]
        check(certificate(t,key,alias,identity["secret"])==audit.CERT, "Certificate changed")
        check(digest(unsigned)==unsigned_hash==pin, "Signing input changed")
        sign_file(t,key,alias,identity["secret"],unsigned,pending)
        del identity
        controller.same_entries(unsigned,pending)
        check(digest(unsigned)==unsigned_hash and audit.inspect_apk(pending,proof["tag"][1:])==
              proof["versionCode"], "Signed package verification failed")
        controller.guard(revision, {proof["previous"]["id"]})
        os.rename(pending, signed)
    else:
        check((state/"signed.json").is_file(), "Existing APK requires its original signing receipt")
        unsigned = local(state/"unsigned.apk")
        unsigned_hash = digest(unsigned)
        check(unsigned_hash==pin, "Original signing input changed")
        controller.same_entries(unsigned,local(signed))
        check(audit.inspect_apk(signed,proof["tag"][1:])==proof["versionCode"], "Identity mismatch")
    controller.stamp(state/"signed.json",dict(revision=revision, tag=proof["tag"],
        versionCode=proof["versionCode"], auditRun=proof["auditRun"], unsignedSha256=unsigned_hash,
        apkSha256=digest(signed), signingCertificateSha256=audit.CERT))
    print("Verified signed package", signed.name, digest(signed))


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("enroll","build","sign"))
    parser.add_argument("--unsigned-sha256")
    parser.add_argument("--state",type=Path)
    parser.add_argument("--revision")
    args=parser.parse_args()
    check(os.name=="nt" and sys.flags.isolated and not os.environ.get("CI")
          and not os.environ.get("GITHUB_ACTIONS"),"Use a trusted isolated Windows release account")
    for name in ("JAVA_TOOL_OPTIONS","_JAVA_OPTIONS","JDK_JAVA_OPTIONS","CLASSPATH"):
        check(not os.environ.get(name),"Clear Java overrides in the signing process")
    os.environ.update(GH_HOST="github.com",GH_PROMPT_DISABLED="1",GIT_TERMINAL_PROMPT="0")
    vault=local(Path(os.environ["LOCALAPPDATA"])/"AETHERB0X/production/identity.dpapi",False)
    t=tools()
    if args.action=="enroll":
        enroll(vault,t)
        return
    state=local(args.state)
    strict(args.revision, audit.SHA)
    check(state.is_dir() and not state.is_relative_to(controller.ROOT) and not state.is_relative_to(vault.parent),
          "Use dedicated controller state outside the source and credentials")
    for item in state.iterdir():
        check(local(item).is_file() and item.stat().st_nlink == 1, "Unexpected state entry")
    with controller.locked(state):
        if args.action=="build":
            check(not vault.exists(), "Never build as the enrolled signer")
            build_only(state,args.revision,t)
        else:
            check(vault.is_file(), "One-time local enrollment required")
            pin = strict(args.unsigned_sha256, audit.HASH)
            check(digest(local(state/"unsigned.apk")) == pin, "Unexpected unsigned hash")
            controller.stamp(state/"approved.json", dict(unsignedSha256=pin))
            with controller.locked(vault.parent):
                operate(state,args.revision,vault,t,pin)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        # Suppress exception arguments, which could include private paths or command lines.
        print("Release signer stopped safely during", sys.argv[1] if len(sys.argv)>1 and
              sys.argv[1] in ("enroll","build","sign") else "setup", type(exc).__name__,
              file=sys.stderr)
        sys.exit(1)
