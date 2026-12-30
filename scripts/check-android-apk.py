#!/usr/bin/env python3
"""Check the single Android host APK, before signing or delivery.

The shared launcher, SDL and two native hosts are the only allowed native
libraries. Game modules and cartridges are never part of this package.
"""
import argparse
import hashlib
import io
import struct
import zipfile
from pathlib import PurePosixPath

NATIVE = {"lib/arm64-v8a/" + name for name in (
    "libie2_launcher_lib.so", "libie_recomp_host.so", "libie_recomp_3ds_host.so", "libSDL3.so")}
FORBIDDEN = {".nds", ".3ds", ".cci", ".cia", ".cxi", ".sav", ".dsv", ".pak", ".iemod", ".iekit", ".rom"}


def elf_check(data, name):
    if len(data) < 64 or data[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", data, 18)[0] != 183:
        raise ValueError(f"Not an ELF64 ARM64 host: {name}")
    phoff = struct.unpack_from("<Q", data, 32)[0]
    size, count = struct.unpack_from("<HH", data, 54)
    if size < 56 or phoff + size * count > len(data):
        raise ValueError(f"Invalid ELF program header: {name}")
    loads = 0
    for i in range(count):
        kind, _, offset, vaddr, _, _, _, align = struct.unpack_from("<IIQQQQQQ", data, phoff + size * i)
        if kind == 1:
            loads += 1
            if align < 16384 or offset % 16384 != vaddr % 16384:
                raise ValueError(f"ELF load not compatible with 16 KiB pages: {name}")
    if not loads:
        raise ValueError(f"ELF has no loadable segments: {name}")


def check(path, embedded_kit_sha256=None):
    with zipfile.ZipFile(path) as apk:
        names = apk.namelist()
        if len(set(names)) != len(names) or apk.testzip() is not None:
            raise ValueError("Duplicated or damaged APK entry")
        native = {n for n in names if n.startswith("lib/") and n.endswith(".so")}
        if native != NATIVE:
            raise ValueError(f"Native host mismatch: missing={NATIVE-native}, unexpected={native-NATIVE}")
        if not {"AndroidManifest.xml", "classes.dex", "resources.arsc"}.issubset(names):
            raise ValueError("Incomplete app package")
        for name in names:
            p = PurePosixPath(name)
            pinned_kit = name == "assets/preparation.iekit" and bool(embedded_kit_sha256)
            if p.is_absolute() or ".." in p.parts or (p.suffix.lower() in FORBIDDEN and not pinned_kit):
                raise ValueError(f"Forbidden entry: {name}")
            if name.startswith("assets/") and name not in {"assets/dexopt/baseline.prof", "assets/dexopt/baseline.profm"}:
                if name != "assets/preparation.iekit" or not embedded_kit_sha256:
                    raise ValueError(f"Unexpected APK asset: {name}")
        if embedded_kit_sha256:
            if "assets/preparation.iekit" not in names:
                raise ValueError("Pinned embedded kit missing")
            info = apk.getinfo("assets/preparation.iekit")
            if info.file_size > 512 * 1024 * 1024:
                raise ValueError("Embedded kit exceeds its limit")
            data = apk.read(info)
            if hashlib.sha256(data).hexdigest() != embedded_kit_sha256:
                raise ValueError("Embedded kit hash mismatch")
            with zipfile.ZipFile(io.BytesIO(data)) as kit:
                files = kit.namelist()
                if not files or files[0] != "kit.txt" or len(set(files)) != len(files) or kit.testzip() is not None:
                    raise ValueError("Invalid embedded preparation kit")
                allowed_packs = {"ie1", "ie1en", "ie1it", "ie1es", "ie1jp", "ie2fr", "ie2en", "ie2it", "ie2es", "ie3_eur"}
                for name in files:
                    p = PurePosixPath(name)
                    if p.is_absolute() or ".." in p.parts or p.suffix.lower() in FORBIDDEN:
                        raise ValueError(f"Forbidden preparation kit entry: {name}")
                    if name in {"kit.txt", "libie_compiler.so", "libie3_prepare.so"}:
                        continue
                    if len(p.parts) < 3 or p.parts[0] != "packs" or p.parts[1] not in allowed_packs:
                        raise ValueError(f"Unknown preparation kit entry: {name}")
                    if p.name.lower().endswith((".nds", ".3ds", ".cia", ".pak", ".iemod")):
                        raise ValueError(f"Game data in preparation kit: {name}")
        for name in sorted(NATIVE):
            if apk.getinfo(name).compress_type != zipfile.ZIP_STORED:
                raise ValueError(f"Compressed native host: {name}")
            elf_check(apk.read(name), name)
    print("APK verified: 4 ARM64 hosts, 16 KiB ELF segments, no game modules or assets")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk")
    parser.add_argument("--embedded-kit-sha256")
    args = parser.parse_args()
    check(args.apk, args.embedded_kit_sha256)
