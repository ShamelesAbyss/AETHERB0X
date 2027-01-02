#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Control one reviewed AETHERB0X release from a trusted local checkout. Never signs."""
import argparse
import contextlib
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_audit as audit
from release_audit import check, strict, digest, github, REPO, SHA, HASH, ID

ROOT = audit.APP.parents[1]
FLOW = "aetherbox-release-audit.yml"


def read(path):
    check(path.is_file() and not path.is_symlink() and path.stat().st_size < audit.MIB,
          "Expected a local JSON receipt")
    return json.loads(path.read_bytes())


def stamp(path, obj):
    """Write-once checkpoints. A crash cannot turn a partial file into valid state."""
    if path.exists():
        check(read(path) == obj, f"Conflicting checkpoint {path.name}")
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write((json.dumps(obj, indent=2, sort_keys=True) + "\n").encode())
        out.flush()
        os.fsync(out.fileno())
    try:
        if os.name == "nt":
            # Same-directory rename on Windows refuses to replace an existing file.
            os.rename(out.name, path)
        else:
            os.link(out.name, path)
    finally:
        Path(out.name).unlink(missing_ok=True)


@contextlib.contextmanager
def locked(root):
    with (root / "controller.lock").open("a+b") as f:
        if os.name == "nt":
            import msvcrt
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def gh(*args, body=None, cwd=ROOT):
    data = json.dumps(body).encode() if body is not None else None
    return subprocess.check_output(["gh", *args], cwd=cwd, input=data).decode("utf8")


def write(method, endpoint, body):
    return json.loads(gh("api", "--method", method, f"repos/{REPO}/{endpoint}", "--input", "-", body=body))


def check_repository(info):
    # A transferred or recreated repository can have a familiar name.
    check(info.get("id") == 1519780422 and info.get("full_name") == REPO
          and info.get("private") is False and info.get("visibility") == "public"
          and info.get("archived") is False and info.get("default_branch") == "main",
          "Expected the public AETHERB0X repository on main")


def guard(revision, allowed):
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    check(head == strict(revision, SHA), "Use the exact reviewed checkout")
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], cwd=ROOT, check=True)
    check(not subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard",
          "--", "apps/aetherbox/tools"], cwd=ROOT), "Unexpected files alongside release tools")
    check_repository(json.loads(gh("api", "repos/" + REPO)))
    check(github("branches/main")["commit"]["sha"] == revision, "Main has moved")
    check(github("releases/latest")["id"] in allowed, "Unexpected latest release")


def run_id(state, phase, inputs, supplied):
    stored = state / (phase + ".run.json")
    if stored.exists():
        number = strict(read(stored)["id"], ID)
        check(not supplied or supplied == number, "Audit ID differs from the saved run")
        return number
    pending = state / (phase + ".dispatch.json")
    if not supplied:
        check(not pending.exists(), f"Dispatch outcome unknown. Check GitHub and provide --{phase}-run")
        stamp(pending, inputs)
        output = gh("workflow", "run", FLOW, "--repo", REPO, "--ref", "main", "--json", body=inputs)
        matches = re.findall(rf"https://github\.com/{re.escape(REPO)}/actions/runs/([0-9]+)\b", output)
        check(len(set(matches)) == 1, f"Check GitHub and supply --{phase}-run with the exact audit ID")
        supplied = matches[0]
    check(not pending.exists() or read(pending) == inputs, "Audit inputs changed")
    return strict(supplied, ID)


def verify_run(run, revision, number):
    check(str(run["id"]) == number and run["event"] == "workflow_dispatch"
          and run["head_sha"] == revision and run["head_branch"] == "main"
          and run["path"] == ".github/workflows/" + FLOW
          and run["repository"]["full_name"] == run["head_repository"]["full_name"] == REPO,
          "Audit is from another source, workflow or branch")


def receipt(state, phase, base, supplied=None, publication=None):
    expected = {**base, "phase": phase, **(publication or {})}
    inputs = {"phase": phase, "revision": base["revision"], "previous_tag": base["previous"]["tag"],
              "player_run": str(base["playerRun"]), "engine_run": str(base["engineRun"])}
    if publication:
        inputs.update(release_id=str(publication["releaseId"]), checksums_sha256=publication["checksumsSha256"])
    number = run_id(state, phase, inputs, supplied)
    endpoint = "actions/runs/" + number
    run = github(endpoint)
    verify_run(run, base["revision"], number)
    stamp(state / (phase + ".run.json"), {"id": number})
    if run["status"] != "completed":
        print(f"Monitoring {phase} audit {number}", flush=True)
        subprocess.run(["gh", "run", "watch", number, "--repo", REPO, "--interval", "20", "--exit-status"],
                       timeout=1800, check=True, stdout=subprocess.DEVNULL)
        run = github(endpoint)
        verify_run(run, base["revision"], number)
    attempt = run["run_attempt"]
    jobs = github(f"{endpoint}/attempts/{attempt}/jobs")
    job, = jobs["jobs"]
    check(run["status"] == "completed" and run["conclusion"] == "success" and jobs["total_count"] == 1
          and job["name"] == "audit" and job["conclusion"] == "success" and job["run_id"] == run["id"]
          and job["run_attempt"] == attempt and job["head_sha"] == base["revision"],
          "Audit did not complete successfully")
    rows = github(endpoint + "/artifacts?per_page=100")["artifacts"]
    item, = [a for a in rows if a["name"] == f"aetherbox-audit-{number}-{attempt}"]
    check(not item["expired"] and item["size_in_bytes"] < audit.MIB
          and item["workflow_run"]["id"] == run["id"] and item["workflow_run"]["head_sha"] == base["revision"],
          "Stale or foreign audit archive")
    with tempfile.TemporaryDirectory(dir=state) as tmp:
        path = Path(tmp) / "receipt.zip"
        artifact = strict(str(item["id"]), ID)
        audit.download("actions/artifacts/" + artifact + "/zip", path, item)
        with zipfile.ZipFile(path) as z:
            check(z.namelist() == ["aetherbox-receipt.json"] and z.infolist()[0].file_size < audit.MIB,
                  "Unexpected audit archive")
            proof = json.loads(z.read(z.infolist()[0]))
    check(proof == dict(expected, auditRun=run["id"], auditAttempt=attempt),
          "Hosted receipt does not match local source, checks or signed bytes")
    stamp(state / (phase + ".json"), proof)
    return proof


def baselines(state, request):
    rev = request["revision"]
    with tempfile.TemporaryDirectory(dir=state) as tmp:
        previous = audit.prior(request["previousTag"], Path(tmp))
        tag, code = audit.candidate(previous)
        player = audit.qualified_run(request["playerRun"], rev, True)
        engine = audit.qualified_run(request["engineRun"], rev, False)
        guest = audit.journey(player, Path(tmp) / "journey.zip", rev, previous["commit"],
                              previous["versionCode"], code)
    return dict(revision=rev, repository=REPO, tag=tag, versionCode=code, previous=previous,
                playerRun=player["id"], playerAttempt=player["run_attempt"], guest=guest,
                engineRun=engine["id"], engineAttempt=engine["run_attempt"])


def signature(proof, signed, apk_hash, unsigned_hash):
    wanted = {k: proof[k] for k in ("revision", "tag", "versionCode", "auditRun")}
    wanted.update(apkSha256=apk_hash, unsignedSha256=unsigned_hash, signingCertificateSha256=audit.CERT)
    check(type(signed["versionCode"]) is int and type(signed["auditRun"]) is int
          and all(signed[k] == v for k, v in wanted.items()), "Signing receipt mismatch")


def same_entries(unsigned, apk):
    with zipfile.ZipFile(unsigned) as a, zipfile.ZipFile(apk) as b:
        check(len(a.namelist()) == len(set(a.namelist())) == len(b.namelist())
              and set(a.namelist()) == set(b.namelist()), "APK member set changed")
        for name in a.namelist():
            check(a.getinfo(name).file_size == b.getinfo(name).file_size <= 128 * audit.MIB
                  and a.read(name) == b.read(name), "APK entry changed after signing")


def verify_source(path, revision):
    with zipfile.ZipFile(path) as z:
        check(z.comment == revision.encode("ascii"), "Source archive commit mismatch")
        first = z.namelist()[0]
        prefix = first.split("/")[0] + "/" if first.endswith("/") else ""
        if prefix:
            strict(prefix, r"[a-zA-Z0-9_.-]+/")
    with subprocess.Popen(["git", "archive", "--format=zip", "--prefix=" + prefix, revision],
                          stdout=subprocess.PIPE, cwd=ROOT) as proc:
        h = sha256()
        for part in iter(lambda: proc.stdout.read(audit.MIB), b""):
            h.update(part)
        check(proc.wait() == 0 and h.hexdigest() == digest(path),
              "Regenerate the archive with git archive from the exact release commit")


def local_bundle(state, proof, folder, unsigned, pin):
    tag, rev = proof["tag"], proof["revision"]
    apk = f"AETHERB0X-{tag}-arm64.apk"
    source = f"AETHERB0X-{tag}-source.zip"
    entries = list(folder.iterdir())
    names = {strict(p.name, r"[A-Za-z0-9][A-Za-z0-9._-]{0,160}") for p in entries}
    guide, = [n for n in names if n.endswith(".html")]
    expected = {apk, source, "release-manifest.json", "SHA256SUMS.txt", "Release-notes.md",
                "Screenshots.zip", "Android-gameplay.mp4", "Android-unfolded.mp4", "Desktop-Vulkan.mp4",
                "Playable-worlds.zip", "Qualification.zip", guide}
    check(names == expected and all(p.is_file() and not p.is_symlink() and
          0 < p.stat().st_size <= 512 * audit.MIB for p in entries), "Use an isolated 12-file release folder")
    sums = folder / "SHA256SUMS.txt"
    check(digest(sums) == strict(pin, HASH), "Local checksum inventory changed")
    hashes = audit.checksums(sums.read_text("utf8"), names)
    hashes[sums.name] = pin
    check(all(digest(folder / n) == h for n, h in hashes.items()), "Local asset changed")
    manifest = read(folder / "release-manifest.json")
    unsigned_hash = digest(unsigned)
    signature(proof, read(state / "signed.json"), hashes[apk], unsigned_hash)
    check(manifest["name"].startswith(f"AETHERB0X {tag} ") and manifest["tag"] == tag
          and manifest["releaseCommit"] == manifest["buildCommit"] == rev and manifest["apk"] == apk
          and manifest["abi"] == "arm64-v8a" and manifest["versionName"] == tag[1:]
          and manifest["package"] == audit.PACKAGE and manifest["signingCertificateSha256"] == audit.CERT
          and manifest["unsignedSha256"] == unsigned_hash and manifest["versionCode"] == proof["versionCode"]
          and all(manifest["upgradedFrom"][k] == proof["previous"][k] for k in ("tag", "versionCode", "sha256")),
          "Release manifest source, package or upgrade identity mismatch")
    rows = manifest["files"]
    check(len(rows) == len(names) - 2 and {r["file"] for r in rows} ==
          names - {sums.name, "release-manifest.json"}, "Wrong manifest inventory")
    for row in rows:
        name = row["file"]
        check(row["size"] == (folder / name).stat().st_size and row["sha256"] == hashes[name]
              and row["url"] == f"https://github.com/{REPO}/releases/download/{tag}/{name}",
              "Wrong manifest entry")
    check(audit.inspect_apk(folder / apk, tag[1:]) == proof["versionCode"], "Wrong signed APK")
    same_entries(unsigned, folder / apk)
    verify_source(folder / source, rev)
    return {"name": manifest["name"], "tag_name": tag, "target_commitish": rev,
            "body": (folder / "Release-notes.md").read_text("utf8").strip()}, hashes, hashes[apk]


def exact_tag(tag, revision, create=False):
    target = "refs/tags/" + tag
    matches = [i for i in github("git/matching-refs/tags/" + tag) if i["ref"] == target]
    if not matches and create:
        obj = write("POST", "git/tags", dict(tag=tag, message="AETHERB0X " + tag,
                                            object=revision, type="commit"))
        write("POST", "git/refs", dict(ref=target, sha=strict(obj["sha"], SHA)))
        return exact_tag(tag, revision)
    check(len(matches) == 1 and matches[0]["object"]["type"] == "tag" and audit.tag_commit(tag) == revision,
          "Need an annotated tag at the exact release commit")


def posted(release, spec, hashes, complete=True):
    check(not release["prerelease"] and all(release[k] == spec[k] for k in spec if k != "body")
          and release["body"].replace("\r", "").strip() == spec["body"],
          "Release identity or notes differ from local originals")
    names = set()
    for item in release["assets"]:
        name = item["name"]
        check(name not in names and name in hashes and item["state"] == "uploaded"
              and item["digest"] == "sha256:" + hashes[name], "Conflicting release asset. Nothing overwritten")
        names.add(name)
    missing = sorted(set(hashes) - names)
    check(not missing or (release["draft"] and not complete), "Incomplete release")
    return missing


def draft(state, spec, hashes, folder, previous):
    tag, rev = spec["tag_name"], spec["target_commitish"]
    matches = [r for r in github("releases?per_page=100") if r["tag_name"] == tag]
    intent = state / "publish-intent.json"
    check(len(matches) <= 1 and (not matches or intent.exists()), "Pre-existing release needs review")
    stamp(intent, {"tag": tag, "revision": rev, "hashes": hashes})
    if not matches:
        check(not (state / "release-id.json").exists(), "Recorded release disappeared")
        guard(rev, {previous})
        exact_tag(tag, rev, create=True)
        release = write("POST", "releases", dict(spec, draft=True, prerelease=False, make_latest="false"))
    else:
        release, = matches
        exact_tag(tag, rev)
    rid = strict(str(release["id"]), ID)
    stamp(state / "release-id.json", {"id": rid})
    missing = posted(release, spec, hashes, complete=False)
    if missing:
        guard(rev, {previous})
        for name in missing:
            check(digest(folder / name) == hashes[name], "Asset changed before upload")
        gh("release", "upload", tag, *missing, "--repo", REPO, cwd=folder)
    endpoint = "releases/" + rid
    release = github(endpoint)
    posted(release, spec, hashes)
    if release["draft"]:
        guard(rev, {previous})
        exact_tag(tag, rev)
        stamp(state / "publication.json", {"id": rid, "inventory": hashes["SHA256SUMS.txt"]})
        write("PATCH", endpoint, dict(draft=False, make_latest="false"))
    check((state / "publication.json").exists(), "Release was published outside this controller")
    return endpoint, int(rid)


def publish(args, base, proof):
    state, rev, folder = args.state, args.revision, args.assets.resolve()
    spec, hashes, apk_hash = local_bundle(state, proof, folder, args.unsigned, args.checksums_sha256)
    previous = base["previous"]["id"]
    endpoint, rid = draft(state, spec, hashes, folder, previous)
    identity = dict(releaseId=rid, releaseCommit=rev, apkSha256=apk_hash,
                    checksumsSha256=hashes["SHA256SUMS.txt"])
    current = github("releases/latest")["id"]
    if current == rid:
        check((state / "promotion.json").is_file() and (state / "published.json").is_file(),
              "Promotion happened outside this controller")
    else:
        check(current == previous, "Previous stable release changed")
    release = github(endpoint)
    check(not release["draft"], "Release is still a draft")
    posted(release, spec, hashes)
    receipt(state, "published", base, args.published_run, identity)
    with tempfile.TemporaryDirectory(dir=state) as tmp:
        manifest, h = audit.release_files(github(endpoint), Path(tmp), hashes["SHA256SUMS.txt"])
        check(h == apk_hash and manifest["releaseCommit"] == rev, "Downloaded release mismatch")
    exact_tag(base["tag"], rev)
    posted(github(endpoint), spec, hashes)
    guard(rev, {current})
    if current != rid:
        stamp(state / "promotion.json", identity)
        write("PATCH", endpoint, dict(make_latest="true"))
    receipt(state, "latest", base, args.latest_run, identity)
    guard(rev, {rid})
    exact_tag(base["tag"], rev)
    posted(github(endpoint), spec, hashes)
    print("Verified latest", base["tag"], rev, apk_hash)


def operate(args):
    state = args.state
    if args.stage == "qualify":
        request = dict(revision=args.revision, previousTag=args.previous_tag,
                       playerRun=args.player_run, engineRun=args.engine_run)
        stamp(state / "request.json", request)
    else:
        request = read(state / "request.json")
        check(request["revision"] == args.revision and (state / "qualify.json").exists()
              and (state / "qualify.run.json").exists(), "Need a matching local qualification first")
    previous = request["previousTag"]
    check(previous.startswith("v"), "Expected vX.Y.Z baseline")
    audit.version(previous[1:])
    allowed = {github("releases/tags/" + previous)["id"]}
    if args.stage == "publish" and (state / "promotion.json").exists():
        allowed.add(read(state / "promotion.json")["releaseId"])
    guard(args.revision, allowed)
    base = baselines(state, request)
    proof = receipt(state, "qualify", base, getattr(args, "qualify_run", None))
    guard(args.revision, allowed)
    if args.stage == "qualify":
        print("Verified qualification", proof["tag"], proof["revision"], proof["auditRun"])
    else:
        publish(args, base, proof)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="stage", required=True)
    qualify = actions.add_parser("qualify", help="Verify QA and obtain a read-only hosted audit receipt")
    release = actions.add_parser("publish", help="Publish verified locally signed bytes and promote after audit")
    for stage in (qualify, release):
        stage.add_argument("--revision", required=True)
        stage.add_argument("--state", type=Path, required=True)
    qualify.add_argument("--previous-tag", required=True)
    qualify.add_argument("--player-run", required=True)
    qualify.add_argument("--engine-run", required=True)
    qualify.add_argument("--qualify-run", help="Resume a confirmed manual audit dispatch")
    release.add_argument("--assets", type=Path, required=True)
    release.add_argument("--unsigned", type=Path, required=True)
    release.add_argument("--checksums-sha256", required=True)
    release.add_argument("--published-run", help="Resume a confirmed published audit dispatch")
    release.add_argument("--latest-run", help="Resume a confirmed latest audit dispatch")
    args = parser.parse_args()
    check(not os.environ.get("GITHUB_ACTIONS"), "Publication belongs on the trusted controller")
    os.environ.update(GH_HOST="github.com", GH_PROMPT_DISABLED="1", GIT_TERMINAL_PROMPT="0")
    strict(args.revision, SHA)
    args.state = args.state.resolve()
    check(not args.state.is_relative_to(ROOT), "Store controller state outside the source checkout")
    args.state.mkdir(parents=True, exist_ok=True)
    with locked(args.state):
        operate(args)


if __name__ == "__main__":
    main()
