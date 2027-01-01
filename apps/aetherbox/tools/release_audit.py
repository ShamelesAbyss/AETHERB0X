#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Read-only exact-source release audit. No signing, deployment or release writes."""
from hashlib import file_digest
from pathlib import Path
from xml.etree import ElementTree
import json
import os
import re
import struct
import subprocess
import tempfile
import tomllib
import zipfile

REPO = "ShamelesAbyss/AETHERB0X"
PACKAGE = "com.shamelessabyss.aetherbox"
CERT = "9ee383c63fb2899c3a729d010e4c3fc52e844f572e655a4c276198e74d91f077"
FIRST = "cefec50717fcb167025de9c95b9efec8e8c12a44"
RISE = "2c354cc86b1c4199a9fa33df327e1789129d5b76"
PANDAEMONIUM = "862c8f57848772b2709945793cc519f623bc3754"
DOMINION = "759e3a023deab0ccf7d36a97e05ba4529e799cc1"
WORLDFORGE = "d85ca04a971dee259cc695bbef791437de6541e5"
# Shattered Seas 9182, 64x64, independent founders, eight steps. Verified on
# the released Worldforge host as well as on the candidate with a cold reopen.
ATLAS_SAVE = "241795e86b944778ee0c326950fbb1ef1c60cc773c48d6f90983cf3bdb016116"
ATLAS_CENSUS = ("tick=8 people=21 homes=4 sites=0 towns=4 realms=4 food=113 fields=4 "
                "roads=17 caravans=0 ships=0 wars=0 births=0 losses=0 contacts=1 "
                "trades=0 declarations=0 armies=0 orders=0 returns=0")
FIRST_APK = "49b588ede19dec449563c889ddf6889f8ca9152ab1f8b549700d40b1a14af96a"
APP = Path(__file__).resolve().parents[1]
SHA = r"[a-f0-9]{40}"
HASH = r"[a-f0-9]{64}"
ID = r"[1-9][0-9]{0,18}"
MIB = 1024 * 1024


def check(condition, message):
    if not condition:
        raise ValueError(message)


def strict(value, pattern):
    check(isinstance(value, str) and re.fullmatch(pattern, value), "Invalid release input")
    return value


def version(name):
    strict(name, r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}")
    return tuple(int(i) for i in name.split("."))


def digest(file):
    with file.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def github(path):
    return json.loads(subprocess.check_output(["gh", "api", "repos/" + REPO + "/" + path]))


def download(endpoint, target, meta):
    size = meta.get("size", meta.get("size_in_bytes"))
    check(type(size) is int and 0 < size <= 512 * MIB, "Unexpected asset size")
    # Actions returns a download redirect and rejects the release asset media type.
    # The redirected bytes must still match both the API size and its SHA-256.
    mime = "application/json" if endpoint.startswith("actions/artifacts/") else "application/octet-stream"
    with target.open("xb") as out:
        subprocess.run(["gh", "api", "-H", "Accept: " + mime,
                        "repos/" + REPO + "/" + endpoint], stdout=out, check=True)
    h = digest(target)
    check(target.stat().st_size == size and meta["digest"] == "sha256:" + h,
          "Downloaded bytes differ from GitHub metadata")
    return h


def tag_commit(tag):
    version(tag.removeprefix("v"))
    check(tag.startswith("v"), "Expected a release tag")
    obj = github("git/ref/tags/" + tag)["object"]
    if obj["type"] == "tag":
        obj = github("git/tags/" + strict(obj["sha"], SHA))["object"]
    check(obj["type"] == "commit", "Tag must resolve to one commit")
    return strict(obj["sha"], SHA)


def check_run(run, jobs, revision, player):
    path = "aetherbox-journey.yml" if player else "verify.yml"
    events = {"workflow_dispatch"} if player else {"push", "workflow_dispatch"}
    check(run["repository"]["full_name"] == run["head_repository"]["full_name"] == REPO
          and run["head_sha"] == revision and run["head_branch"] == "main"
          and run["path"] == ".github/workflows/" + path and run["event"] in events
          and run["status"] == "completed" and run["conclusion"] == "success",
          "Need a successful main workflow at the exact release revision")
    expected = {"arm64", "journey"} if player else {"host", "android"}
    check(expected <= {j["name"] for j in jobs} and all(
        j["head_sha"] == revision and j["run_id"] == run["id"]
        and j["run_attempt"] == run["run_attempt"] and j["conclusion"] == "success"
        for j in jobs), "Job results missing, failed or from another run")


def qualified_run(number, revision, player):
    endpoint = "actions/runs/" + strict(number, ID)
    run = github(endpoint)
    check(str(run["id"]) == number, "Unexpected run identity")
    jobs = github(f"{endpoint}/attempts/{run['run_attempt']}/jobs?per_page=100")
    check(jobs["total_count"] == len(jobs["jobs"]), "Incomplete job list")
    check_run(run, jobs["jobs"], revision, player)
    return run


def check_guest(z, revision, previous, old_code, code):
    check(len(z.namelist()) == len(set(z.namelist())), "Ambiguous journey evidence")

    def read(name):
        check(z.getinfo(name).file_size <= MIB, "Oversized receipt")
        return z.read(name).decode("utf8")

    source = read("source.txt").splitlines()
    check(source[0].split()[0] == revision and source[1].split()[0] == previous,
          "Wrong player or upgrade baseline")
    check(read("result.txt").strip() ==
          f"AETHERB0X_EMULATOR_PASS api=35 abi=x86_64 upgrade={old_code}-{code} journey=portrait reopen=unfolded",
          "Missing authenticated run evidence for the expected version pair")
    check(re.search(r"\bversionCode=" + str(code) + r"\b", read("installed.txt")),
          "Installed code mismatch")
    stream, = json.loads(read("video.json"))["streams"]
    check(z.getinfo("journey.mp4").file_size > 0 and stream["codec_name"] == "h264"
          and float(stream["duration"]) >= 25, "Missing Android gameplay recording")
    for shot in ("upgrade/upgrade-restored", "journey/favorite-reopened", "unfolded/wide-following"):
        check(z.getinfo(shot + ".png").file_size > 0, "Missing Android screenshot")

    def receipt(phase, key):
        folder = "upgrade" if phase in ("dominion", "baseline") else phase
        lines = read(f"{folder}/{phase}.txt").splitlines()
        prefix = "INSTRUMENTATION_RESULT: "
        check(prefix + "result=OMNI_PASS " + phase in lines and "INSTRUMENTATION_CODE: -1" in lines,
              "Instrumentation did not complete")
        def field(name):
            start = prefix + name + "="
            value, = [line[len(start):] for line in lines if line.startswith(start)]
            return value
        if key == "worldforge":
            check(field("worldforge_seed") == "13762283057876645407", "Unexpected Worldforge seed")
            check(field(key) == field("watershed"), "Worldforge journal differs from compatibility field")
            seed = field("opening_seed")
            check(re.fullmatch(r"0|[1-9][0-9]{0,19}", seed) and int(seed) < 2**64,
                  "Malformed unsigned atlas seed")
            return strict(field(key), HASH), int(strict(field("saved_tick"), ID)), seed
        if key == "atlas_save":
            check(field("atlas_seed") == "9182" and field("atlas_tick") == "8",
                  "Incorrect Worldforge upgrade fixture")
            check((field(key), field("atlas_census")) == (ATLAS_SAVE, ATLAS_CENSUS),
                  "Worldforge upgrade journal or census diverged from the released host")
            return field(key)
        if key == "frontier":
            census = field("frontier_census")
            fields = ("tick people homes sites towns realms food fields roads caravans ships wars "
                      "births losses contacts trades declarations armies orders returns").split()
            pattern = " ".join(name + r"=[0-9]{1,20}" for name in fields)
            check(re.fullmatch(pattern, census), "Missing or malformed Frontier census")
            values = dict(part.split("=") for part in census.split())
            check(field("frontier_tick") == values["tick"] == "8" and int(values["people"]) > 0
                  and int(values["towns"]) > 0, "Wrong or empty Frontier world")
            return strict(field(key), HASH), census
        return strict(field(key), HASH), int(strict(field("saved_tick"), ID))

    old = receipt("baseline", "legacy")
    new = receipt("journey", "watershed")
    check(old == receipt("upgrade", "legacy") and new == receipt("unfolded", "watershed"),
          "Journal or tick changed after replacement or wide reopen")
    result = {"legacyTick": old[1], "watershedTick": new[1]}
    if code in (10, 11):
        portrait = receipt("journey", "worldforge")
        wide = receipt("unfolded", "worldforge")
        check(portrait[:2] == wide[:2] == new and new[0] != old[0],
              "Reused fixture or incorrect Worldforge reopen")
        check(portrait[2] != wide[2], "Repeated fixed atlas opening")
        result.update(worldforgeTick=new[1], worldforgeSha256=new[0])
    if code in (8, 9, 10, 11):
        expected = {8: (RISE, 7), 9: (PANDAEMONIUM, 8), 10: (DOMINION, 9), 11: (WORLDFORGE, 10)}[code]
        check((previous, old_code) == expected, "Wrong production baseline for the Frontier upgrade")
        for phase in ("baseline", "upgrade"):
            check(z.getinfo(f"upgrade/{phase}-frontier.png").file_size > 0, "Missing Frontier screenshot")
        original = receipt("baseline", "frontier")
        check(original == receipt("upgrade", "frontier") and original[0] not in (old[0], new[0]),
              "Frontier journal or census changed, or fixture reused")
        result.update(frontierTick=8, frontierSha256=original[0], frontierCensus=original[1])
        if code == 11:
            # The legacy picker was retired in Worldforge. Require witnesses
            # from the original writer, then both in-place upgrades.
            check(len(source) >= 3 and source[2].split()[:1] == [DOMINION],
                  "The historical writer must be the published Dominion source")
            check(receipt("dominion", "legacy") == old and receipt("dominion", "frontier") == original,
                  "Dominion saves changed on the first upgrade")
            for phase in ("baseline", "upgrade"):
                check(z.getinfo(f"upgrade/{phase}-atlas.png").file_size > 0, "Missing atlas save screenshot")
                check(receipt(phase, "atlas_save") not in (old[0], original[0], new[0]),
                      "A different world was substituted for the Worldforge save")
            result.update(atlasSeed=9182, atlasTick=8, atlasSha256=ATLAS_SAVE, atlasCensus=ATLAS_CENSUS,
                          historicalWriter=DOMINION)
    return result


def journey(run, path, revision, previous, old_code, code):
    aid = run["id"]
    response = github(f"actions/runs/{aid}/artifacts?per_page=100")
    expected = "aetherbox-api35-x86_64-" + str(run["run_attempt"])
    item, = [a for a in response["artifacts"] if a["name"] == expected]
    check(not item["expired"] and item["workflow_run"]["id"] == aid
          and item["workflow_run"]["head_sha"] == revision, "Expired or foreign journey archive")
    identifier = strict(str(item["id"]), ID)
    h = download("actions/artifacts/" + identifier + "/zip", path, item)
    with zipfile.ZipFile(path) as z:
        return {"artifactId": item["id"], "sha256": h,
                **check_guest(z, revision, previous, old_code, code)}


def check_elf(data):
    check(data[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<HH", data, 16) == (3, 183),
          "Require a 64-bit little-endian AArch64 shared object")
    offset, = struct.unpack_from("<Q", data, 32)
    size, count = struct.unpack_from("<HH", data, 54)
    check(size == 56 and 0 < count <= 512, "Invalid ELF program headers")
    loads = 0
    for n in range(count):
        kind, _, file_off, virt, _, _, _, align = struct.unpack_from("<II6Q", data, offset + n * size)
        if kind == 1:
            check(align >= 16384 and not align & (align - 1) and file_off % align == virt % align,
                  "Misaligned ELF LOAD")
            loads += 1
    check(loads, "ELF has no loadable segments")


def check_manifest(badging, name):
    match = re.search(r"^package: name='([^']+)' versionCode='([0-9]+)' versionName='([^']+)'", badging, re.M)
    check(match and match[1] == PACKAGE and match[3] == name, "Unexpected package or version")
    check([s.strip() for s in re.findall(r"^native-code:(.*)$", badging, re.M)] == ["'arm64-v8a'"]
          and re.search(r"^(?:minSdkVersion|sdkVersion):'26'$", badging, re.M) and "targetSdkVersion:'35'" in badging.splitlines()
          and "uses-feature: name='android.hardware.vulkan.level' version='1'" in badging,
          "Unexpected ABI or Android requirements")
    return int(match[2])


def check_android(badging, verification, name):
    code = check_manifest(badging, name)
    check("Number of signers: 1" in verification.splitlines()
          and "Signer #1 certificate SHA-256 digest: " + CERT in verification.splitlines()
          and all(re.search(r"^Verified using v" + v + r" scheme .+: true$", verification, re.M)
                  for v in ("2", "3")), "Production certificate or signature scheme mismatch")
    return code


def inspect_apk(file, name):
    sdk = os.environ.get("ANDROID_SDK_ROOT") or os.environ["ANDROID_HOME"]
    bt = Path(sdk) / "build-tools" / "35.0.0"
    def tool(program, *args):
        if os.name == "nt" and program == "apksigner":
            java = str(Path(os.environ["JAVA_HOME"]) / "bin/java.exe") if "JAVA_HOME" in os.environ else "java.exe"
            command = [java, "-jar", str(bt / "lib/apksigner.jar")]
        else:
            command = [str(bt / (program + (".exe" if os.name == "nt" else "")))]
        return subprocess.check_output([*command, *args, str(file)], text=True)
    tool("zipalign", "-c", "-P", "16", "4")
    signed = tool("apksigner", "verify", "--min-sdk-version", "26", "--verbose", "--print-certs")
    code = check_android(tool("aapt2", "dump", "badging"), signed, name)
    with zipfile.ZipFile(file) as apk:
        lib = "lib/arm64-v8a/libaetherbox_android.so"
        check(len(set(apk.namelist())) == len(apk.namelist()) and
              [n for n in apk.namelist() if n.endswith(".so")] == [lib]
              and apk.getinfo(lib).compress_type == zipfile.ZIP_STORED
              and apk.getinfo(lib).file_size <= 128 * MIB, "Unexpected native contents")
        check_elf(apk.read(lib))
    return code


def assets(release):
    check(not release["draft"] and not release["prerelease"], "Expected published stable release")
    items = {}
    for a in release["assets"]:
        name = strict(a["name"], r"[A-Za-z0-9][A-Za-z0-9._-]{0,160}")
        url = f"https://github.com/{REPO}/releases/download/{release['tag_name']}/{name}"
        check(name not in items and a["state"] == "uploaded" and a["browser_download_url"] == url,
              "Ambiguous release asset or wrong download URL")
        items[name] = a
    return items


def asset(file, item):
    return download("releases/assets/" + strict(str(item["id"]), ID), file, item)


def prior(tag, root):
    rev = tag_commit(tag)
    release = github("releases/tags/" + tag)
    check(release["tag_name"] == tag and release["target_commitish"] == rev, "Prior release revision mismatch")
    name = f"AETHERB0X-{tag}-arm64.apk"
    path = root / name
    h = asset(path, assets(release)[name])
    code = inspect_apk(path, tag[1:])
    check((tag != "v0.4.0" or (h == FIRST_APK and rev == FIRST and code == 5)) and code >= 5,
          "First Light identity changed or prior build too old")
    return {"tag": tag, "sha256": h, "versionCode": code, "commit": rev, "id": release["id"]}


def advancement(name, code, old):
    check(version(name) > version(old["tag"][1:]) and old["versionCode"] < code <= 2100000000,
          "Both semantic version and Android code must advance")


def candidate(old):
    root = ElementTree.parse(APP / "android/AndroidManifest.xml").getroot()
    ns = "{http://schemas.android.com/apk/res/android}"
    name, code = root.attrib[ns + "versionName"], int(root.attrib[ns + "versionCode"])
    advancement(name, code, old)
    check(root.attrib["package"] == PACKAGE, "Package identity changed")
    for path in ("Cargo.toml", "android/rust/Cargo.toml"):
        check(tomllib.loads((APP / path).read_text("utf8"))["package"]["version"] == name,
              "Rust package version mismatch")
    return "v" + name, code


def checksums(raw, names):
    table = {}
    for line in raw.splitlines():
        h, name = line.split("  ", 1)
        check(name not in table, "Duplicate checksum")
        table[name] = strict(h, HASH)
    check(set(table) == set(names) - {"SHA256SUMS.txt"}, "Incomplete release checksum inventory")
    return table


def release_files(release, root, checksums_pin):
    items = assets(release)
    tag = release["tag_name"]
    apk, source = f"AETHERB0X-{tag}-arm64.apk", f"AETHERB0X-{tag}-source.zip"
    required = {apk, source, "release-manifest.json", "Release-notes.md", "Screenshots.zip",
                "Android-gameplay.mp4", "Android-unfolded.mp4", "Desktop-Vulkan.mp4",
                "Playable-worlds.zip", "Qualification.zip", "SHA256SUMS.txt"}
    check(required <= items.keys() and any(n.endswith(".html") for n in items)
          and [n for n in items if n.lower().endswith(".apk")] == [apk], "Incomplete release or extra APK")
    sums = root / "SHA256SUMS.txt"
    check(items[sums.name]["size"] < MIB and asset(sums, items[sums.name]) == strict(checksums_pin, HASH),
          "Release checksum inventory differs from local pin")
    table = checksums(sums.read_text("utf8"), items)
    for name, expected in table.items():
        check(asset(root / name, items[name]) == expected, "Asset hash mismatch")
    check((root / "Release-notes.md").read_text("utf8").strip() == release["body"].replace("\r", "").strip(),
          "Release notes differ from posted body")
    with zipfile.ZipFile(root / source) as z:
        check(z.comment == release["target_commitish"].encode("ascii"), "Source archive revision mismatch")
    manifest = json.loads((root / "release-manifest.json").read_text("utf8"))
    check(manifest["name"] == release["name"] and manifest["apk"] == apk and manifest["abi"] == "arm64-v8a"
          and manifest["tag"] == tag and manifest["releaseCommit"] == release["target_commitish"]
          and manifest["signingCertificateSha256"] == CERT and manifest["package"] == PACKAGE
          and manifest["versionName"] == tag[1:], "Release manifest identity mismatch")
    expected = set(table) - {"release-manifest.json"}
    check(len(manifest["files"]) == len(expected)
          and {a["file"] for a in manifest["files"]} == expected, "Manifest asset inventory mismatch")
    for entry in manifest["files"]:
        name = entry["file"]
        check(entry["sha256"] == table[name] and entry["size"] == items[name]["size"]
              and entry["url"] == items[name]["browser_download_url"], "Manifest asset mismatch")
    code = inspect_apk(root / apk, tag[1:])
    check(code == manifest["versionCode"], "Manifest code differs from the signed APK")
    if tag == "v0.4.0":
        check(code == 5 and table[apk] == FIRST_APK and manifest["releaseCommit"] == FIRST,
              "First Light pin mismatch")
    return manifest, table[apk]


def check_context(env):
    revision = strict(env["REVISION"], SHA)
    check(env["GITHUB_REPOSITORY"] == REPO and env["GITHUB_REF"] == "refs/heads/main"
          and env["GITHUB_EVENT_NAME"] == "workflow_dispatch" and env["GITHUB_SHA"] == revision,
          "Only a manual audit of this exact main commit is eligible")
    return revision


def audit(root, env):
    rev = check_context(env)
    stage = strict(env["STAGE"], "qualify|published|latest|inspect")
    check(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == rev
          and github("branches/main")["commit"]["sha"] == rev, "Main or checkout changed")
    receipt = {"phase": stage, "revision": rev, "repository": REPO,
               "auditRun": int(env["GITHUB_RUN_ID"]), "auditAttempt": int(env["GITHUB_RUN_ATTEMPT"])}
    if stage != "inspect":
        previous = prior(env["PREVIOUS_TAG"], root)
        tag, code = candidate(previous)
        player = qualified_run(env["PLAYER_RUN"], rev, True)
        engine = qualified_run(env["ENGINE_RUN"], rev, False)
        guest = journey(player, root / "run.zip", rev, previous["commit"], previous["versionCode"], code)
        receipt.update(previous=previous, tag=tag, versionCode=code, playerRun=player["id"],
                       engineRun=engine["id"], playerAttempt=player["run_attempt"],
                       engineAttempt=engine["run_attempt"], guest=guest)
    if stage != "qualify":
        rid = strict(env["RELEASE_ID"], ID)
        release = github("releases/" + rid)
        release_rev = tag_commit(release["tag_name"])
        check(str(release["id"]) == rid and release["target_commitish"] == release_rev,
              "Publication tag or immutable release ID mismatch")
        if stage != "inspect":
            check(release["tag_name"] == tag and release_rev == rev, "Release is not the qualified source")
        manifest, signed_hash = release_files(release, root, env["CHECKSUMS_SHA256"])
        if stage != "inspect":
            check(manifest["buildCommit"] == rev and manifest["versionCode"] == code
                  and all(manifest["upgradedFrom"][k] == previous[k] for k in ("tag", "versionCode", "sha256")),
                  "Build source or upgrade metadata mismatch")
        receipt.update(releaseId=release["id"], tag=release["tag_name"], releaseCommit=release_rev,
                       apkSha256=signed_hash, checksumsSha256=env["CHECKSUMS_SHA256"],
                       versionCode=manifest["versionCode"])
    expected = receipt["releaseId"] if stage in ("latest", "inspect") else previous["id"]
    check(github("releases/latest")["id"] == expected, "Unexpected latest release")
    check(github("branches/main")["commit"]["sha"] == rev, "Main changed during audit")
    return receipt


if __name__ == "__main__":
    out = Path(os.environ["RUNNER_TEMP"])
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        proof = audit(Path(tmp), os.environ)
    with (out / "aetherbox-receipt.json").open("x", encoding="utf8") as file:
        json.dump(proof, file, indent=2)
    print("Read-only audit passed", proof["phase"], proof["tag"], proof["revision"])
