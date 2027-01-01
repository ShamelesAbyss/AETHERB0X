#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Assemble a signed AETHERB0X distribution offline. No signing or remote operations."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import zipfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_controller as controller
import release_audit as audit
from release_audit import check, strict, digest, MIB, HASH, SHA

MEDIA = {"Release-notes.md", "Screenshots.zip", "Android-gameplay.mp4", "Android-unfolded.mp4",
         "Desktop-Vulkan.mp4", "Playable-worlds.zip", "Qualification.zip"}
MEMORIAL = "532240ed8011deb2a90749058417954b54a65764cd2668049eb7bf40c681713b"
PRIVATE = re.compile(rb"(?i)(?:\b[a-z]:[\\/](?:users|android|astra-builds|windows|program files)|"
                     rb"/(?:home|users)/[^/\s]+/|-----BEGIN [A-Z ]*PRIVATE KEY|"
                     rb"gh[psuor]_[a-z0-9]{25,}|github_pat_|AKIA[A-Z0-9]{16})")


def encoded(obj):
    return (json.dumps(obj, sort_keys=True, ensure_ascii=False, indent=2, allow_nan=False) + "\n").encode()


def safe(path, file=False):
    check(path.is_absolute() and ".." not in path.parts and not str(path).startswith("\\\\")
          and ":" not in str(path)[2:], "Use an absolute local path")
    for part in (*reversed(path.parents), path):
        try:
            mode = part.lstat()
        except FileNotFoundError:
            check(part == path and not file, "Missing parent or release input")
            break
        check(not stat.S_ISLNK(mode.st_mode) and not getattr(mode, "st_file_attributes", 0)
              & stat.FILE_ATTRIBUTE_REPARSE_POINT, "No symbolic links or reparse points")
        if file and part == path:
            check(stat.S_ISREG(mode.st_mode) and mode.st_nlink == 1 and 0 < mode.st_size <= 512 * MIB,
                  "Expected a single regular release file")
        else:
            check(stat.S_ISDIR(mode.st_mode), "Expected a directory")
    return path


def text_data(data):
    check(not PRIVATE.search(data) and b"\0" not in data, "Private or binary material in release text")
    return data.decode("utf8")


def validate_archive(path, proof):
    types = {"Screenshots.zip": {".png"}, "Playable-worlds.zip": {".abj", ".txt"},
             "Qualification.zip": {".png", ".txt", ".log", ".json", ".csv", ".sha256", ".mp4", ".md"}}
    seen, kinds, summary = set(), set(), False
    with zipfile.ZipFile(path) as z:
        check(len(z.infolist()) <= 2048 and sum(i.file_size for i in z.infolist()) <= 1024 * MIB,
              "Oversized media archive")
        for entry in z.infolist():
            name = entry.filename.rstrip("/")
            parts = name.split("/")
            check(all(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._ -]*", p) and p == p.rstrip(" .") for p in parts)
                  and name.casefold() not in seen and not entry.flag_bits & 1
                  and stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG, stat.S_IFDIR),
                  "Ambiguous or unsafe archive entry")
            seen.add(name.casefold())
            if entry.is_dir():
                continue
            kind = Path(name).suffix.lower()
            check(kind in types[path.name] and entry.file_size > 0, "Unexpected evidence or save type")
            kinds.add(kind)
            with z.open(entry) as stream:
                if kind in (".png", ".mp4"):
                    head = stream.read(16)
                    check(head.startswith(b"\x89PNG\r\n\x1a\n") if kind == ".png"
                          else head[4:8] == b"ftyp", "Unexpected media header")
                    while stream.read(MIB):
                        pass
                    continue
                check(entry.file_size <= 16 * MIB, "Excessively large text or journal")
                data = stream.read()
            if kind == ".abj":
                check(len(data) > 8 and data.startswith(b"ABJ")
                      and zlib.crc32(data[:-4]) == int.from_bytes(data[-4:], "little"), "Invalid world checksum")
            else:
                text = text_data(data)
                if path.name == "Qualification.zip" and name == "qualify.json":
                    check(json.loads(text) == proof, "Qualification evidence changed")
                    summary = True
    check({ "Screenshots.zip": ".png" in kinds, "Playable-worlds.zip": ".abj" in kinds,
            "Qualification.zip": summary }[path.name], "Missing screenshots, worlds or qualification receipt")


def media_inventory(folder, name, proof):
    entries = list(folder.iterdir())
    names = {strict(p.name, r"[A-Za-z0-9][A-Za-z0-9._-]{0,160}") for p in entries}
    guides = {n for n in names if n.endswith(".html")}
    check(len(guides) == 1 and names == MEDIA | guides, "Expected exactly eight approved media inputs")
    outputs = {}
    for p in sorted(entries):
        safe(p, file=True)
        if p.suffix == ".zip":
            validate_archive(p, proof)
        elif p.suffix == ".mp4":
            with p.open("rb") as data:
                check(data.read(12)[4:8] == b"ftyp", "Invalid video header")
        else:
            check(p.stat().st_size <= 64 * MIB, "Oversized notes or field guide")
            text = text_data(p.read_bytes())
            if p.suffix == ".md":
                check(text.splitlines()[0] == "# " + name, "Release notes heading differs from title")
            else:
                check("<html" in text.lower() and not re.search(r"(?i)file:/{2,}", text),
                      "Invalid portable guide")
        outputs[p.name] = digest(p)
    return outputs


def local_source(revision):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=controller.ROOT)
    check(git("rev-parse", "HEAD").decode().strip() == revision, "Wrong source checkout")
    git("diff", "--quiet", "HEAD", "--")
    check(not git("ls-files", "--others", "--exclude-standard", "--", "apps/aetherbox/tools"),
          "Unexpected files beside release tools")
    readme = git("show", revision + ":README.md").replace(b"\r\n", b"\n")
    check(sha256(readme[readme.rfind(b"### In Loving Memory of "):]).hexdigest() == MEMORIAL,
          "Preserve the exact final README memorial")
    return readme


def review(state, media, revision, name):
    """Bind the title, source, audit, unsigned and signed hashes, and every approved input."""
    strict(revision, SHA)
    local_source(revision)
    def load(filename):
        return controller.read(safe(state / filename, file=True))
    proof = load("qualify.json")
    check(proof["phase"] == "qualify" and proof["repository"] == audit.REPO and proof["revision"] == revision
          and str(proof["auditRun"]) == load("qualify.run.json")["id"], "Wrong qualification receipt")
    old = proof["previous"]
    check(load("request.json") == dict(revision=revision, previousTag=old["tag"],
          playerRun=str(proof["playerRun"]), engineRun=str(proof["engineRun"])), "Wrong qualification request")
    guest = proof["guest"]
    for number in (proof["auditRun"], proof["auditAttempt"], proof["playerRun"], proof["playerAttempt"],
                   proof["engineRun"], proof["engineAttempt"], old["id"], guest["artifactId"],
                   guest["legacyTick"], guest["watershedTick"]):
        check(type(number) is int and number > 0, "Invalid qualification identifier")
    strict(guest["sha256"], HASH)
    strict(old["commit"], SHA)
    check(old["tag"].startswith("v") and old["versionCode"] >= 5, "Invalid upgrade baseline")
    if old["tag"] == "v0.4.0":
        check((old["commit"], old["sha256"], old["versionCode"]) == (audit.FIRST, audit.FIRST_APK, 5),
              "First Light baseline changed")
    tag, code = audit.candidate(old)
    check((proof["tag"], proof["versionCode"]) == (tag, code), "Wrong release version")
    strict(old["sha256"], HASH)
    check(name.startswith("AETHERB0X " + tag + " ") and name.isprintable() and name == name.strip()
          and len(name) <= 120, "Expected AETHERB0X release title with exact tag")
    apk = f"AETHERB0X-{tag}-arm64.apk"
    check(not os.path.lexists(state / "signing-incomplete.apk"), "Incomplete signing state")
    unsigned = safe(state / "unsigned.apk", file=True)
    signed = safe(state / apk, file=True)
    h, signed_hash = digest(unsigned), digest(signed)
    controller.signature(proof, load("signed.json"), signed_hash, h)
    build = load("build.json")
    check(build == dict(revision=revision, auditRun=proof["auditRun"], builder=strict(build["builder"], HASH),
                        unsignedSha256=h, cleanBuilds=2) and load("approved.json") == dict(unsignedSha256=h),
          "Missing clean-build and approval agreement")
    check(audit.inspect_apk(signed, tag[1:]) == code, "Wrong signed APK version")
    controller.same_entries(unsigned, signed)
    plan = dict(name=name, revision=revision, proof=proof, unsignedSha256=h,
                apk=apk, apkSha256=signed_hash, media=media_inventory(media, name, proof))
    return plan, sha256(encoded(plan)).hexdigest()


def manifest(plan, folder, files):
    proof = plan["proof"]
    tag = proof["tag"]
    base = "https://github.com/" + audit.REPO
    return dict(name=plan["name"], tag=tag, repository=base, versionName=tag[1:],
                versionCode=proof["versionCode"], apk=plan["apk"], package=audit.PACKAGE,
                abi="arm64-v8a", minSdkVersion=26, targetSdkVersion=35, requires="Vulkan",
                elfAlignment=16384, signingCertificateSha256=audit.CERT, schemes=["v2", "v3"],
                unsignedSha256=plan["unsignedSha256"], releaseCommit=plan["revision"],
                buildCommit=plan["revision"], upgradedFrom={k: proof["previous"][k] for k in (
                    "tag", "versionCode", "sha256")},
                qualification={k: int(proof[k]) for k in ("auditRun", "auditAttempt", "playerRun", "engineRun")},
                files=[dict(file=n, sha256=files[n], size=(folder / n).stat().st_size,
                            url=f"{base}/releases/download/{tag}/{n}") for n in sorted(files)])


def materialize(folder, state, media, plan, create):
    proof, rev, apk = plan["proof"], plan["revision"], plan["apk"]
    source = f"AETHERB0X-{proof['tag']}-source.zip"
    files = {apk: plan["apkSha256"], **plan["media"]}
    if create:
        for name in files:
            p = safe((state if name == apk else media) / name, file=True)
            with p.open("rb") as src, (folder / name).open("xb") as dst:
                shutil.copyfileobj(src, dst, MIB)
        subprocess.run(["git", "archive", "--format=zip", "--prefix=AETHERB0X-" + proof["tag"][1:] + "/",
                        "--output=" + str(folder / source), rev], cwd=controller.ROOT, check=True)
    else:
        check({p.name for p in folder.iterdir()} == set(files) | {source, "release-manifest.json", "SHA256SUMS.txt"},
              "Existing distribution has a different inventory")
        for p in folder.iterdir():
            safe(p, file=True)
    with zipfile.ZipFile(folder / source) as z:
        check(z.comment == rev.encode() and all(not n.lower().endswith(
              (".jks", ".keystore", ".p12", ".pfx", ".pem", ".key", ".dpapi", ".idsig", ".apk", ".env"))
              for n in z.namelist()), "Unexpected source archive contents")
        readme = z.read(f"AETHERB0X-{proof['tag'][1:]}/README.md").replace(b"\r\n", b"\n")
        check(readme == local_source(rev), "Archived README changed")
    files[source] = digest(folder / source)
    data = encoded(manifest(plan, folder, files))
    files["release-manifest.json"] = sha256(data).hexdigest()
    sums = "".join(f"{files[n]}  {n}\n" for n in sorted(files)).encode()
    for name, content in (("release-manifest.json", data), ("SHA256SUMS.txt", sums)):
        if create:
            with (folder / name).open("xb") as output:
                output.write(content)
        else:
            check(digest(folder / name) == sha256(content).hexdigest(), "Existing distribution differs")
    pin = sha256(sums).hexdigest()
    controller.local_bundle(state, proof, folder, state / "unsigned.apk", pin)
    return pin


def assemble(state, media, assets, revision, name, approval):
    plan, expected = review(state, media, revision, name)
    check(strict(approval, HASH) == expected, "Reviewed release inputs changed")
    if assets.exists():
        return materialize(assets, state, media, plan, False)
    with tempfile.TemporaryDirectory(dir=assets.parent, prefix="assembling-") as tmp:
        folder = Path(tmp) / "complete"
        folder.mkdir()
        pin = materialize(folder, state, media, plan, True)
        check(not os.path.lexists(assets), "Output appeared during assembly")
        folder.rename(assets)
        return pin


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("review", "assemble"))
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--media", type=Path, required=True)
    parser.add_argument("--assets", type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--approval")
    args = parser.parse_args()
    check(not any(k in os.environ for k in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR",
              "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES")), "Use the trusted Git checkout")
    os.environ.update(GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="",
                      GIT_TERMINAL_PROMPT="0")
    write = args.command == "assemble"
    check((bool(args.approval), bool(args.assets)) == (write, write), "Use --assets and --approval with assemble")
    roots = [controller.ROOT, safe(args.state), safe(args.media)] + ([safe(args.assets)] if write else [])
    for i, path in enumerate(roots):
        for other in roots[:i]:
            check(not path.is_relative_to(other) and not other.is_relative_to(path),
                  "Use separate release, state, media and source directories")
    check(args.state.is_dir() and args.media.is_dir(), "Missing inputs")
    with controller.locked(args.state):
        if write:
            pin = assemble(args.state, args.media, args.assets, args.revision, args.name, args.approval)
            print("SHA256SUMS.txt", pin)
        else:
            plan, pin = review(args.state, args.media, args.revision, args.name)
            print("Source", args.revision, "Signed APK", plan["apkSha256"])
            for n, h in sorted(plan["media"].items()):
                print(h, n)
            print("Review digest", pin)


if __name__ == "__main__":
    main()
