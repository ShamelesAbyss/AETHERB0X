"""Make the unsigned ARM64 APK reproducible. zipalign and signing are separate."""
from pathlib import Path
import sys
import zipfile

base, dex, native, out = map(Path, sys.argv[1:])
payload = {"classes.dex": dex, "lib/arm64-v8a/libaetherbox_android.so": native}
with zipfile.ZipFile(base) as src, zipfile.ZipFile(out, "x", allowZip64=False) as dest:
    names = src.namelist()
    if len(set(names)) != len(names) or any(name in names for name in payload):
        raise ValueError("Unexpected duplicate APK member")
    for name in sorted(names + list(payload)):
        meta = zipfile.ZipInfo(name, (2000, 1, 1, 0, 0, 0))
        meta.create_system = 0
        meta.external_attr = 0x20
        if name in payload:
            data = payload[name].read_bytes()
        else:
            meta.compress_type = src.getinfo(name).compress_type
            data = src.read(name)
        dest.writestr(meta, data)
