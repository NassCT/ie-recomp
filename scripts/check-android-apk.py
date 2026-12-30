#!/usr/bin/env python3
"""Check the single Android host APK, before signing or delivery.

The shared launcher, SDL and two native hosts are the only allowed native
libraries. Game modules and cartridges are never part of this package.
"""
import argparse
import hashlib
import io
import json
import re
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


def check_notices(kit, files):
    """Optional v1 notice bundle: only bounded UTF-8 license texts named in
    their exact hashed index. Nothing executable or cartridge-derived belongs
    here. This checks package integrity, not license compliance."""
    prefix = "licenses/"
    names = {name for name in files if name.startswith(prefix)}
    if not names:
        return set()
    index_name = "licenses/INDEX.json"
    if index_name not in names or len(names) > 256:
        raise ValueError("Invalid preparation notice inventory")
    infos = [kit.getinfo(name) for name in names]
    if any(info.file_size > 4 * 1024 * 1024 for info in infos) or sum(info.file_size for info in infos) > 16 * 1024 * 1024:
        raise ValueError("Preparation notice bundle exceeds its limits")
    def read_text(name):
        data = kit.read(name)
        if b"\x00" in data:
            raise ValueError("Binary preparation notice")
        data.decode("utf-8", errors="strict")
        return data
    indexed = json.loads(read_text(index_name))
    if not isinstance(indexed, dict) or type(indexed.get("format_version")) is not int or indexed["format_version"] != 1 or not isinstance(indexed.get("files"), list):
        raise ValueError("Unsupported preparation notice index")
    if set(indexed) - {"format_version", "files", "missing", "notes"}:
        raise ValueError("Unexpected notice index fields")
    for key in ("missing", "notes"):
        if key in indexed and (not isinstance(indexed[key], list) or len(indexed[key]) > 256 or any(not isinstance(value, str) or len(value) > 4096 for value in indexed[key])):
            raise ValueError("Invalid notice index annotation")
    seen = {index_name}
    for entry in indexed["files"]:
        if not isinstance(entry, dict) or set(entry) != {"path", "sha256", "size", "component", "version", "license", "source"}:
            raise ValueError("Invalid notice index entry")
        name = entry["path"]
        if not isinstance(name, str) or name in seen or name not in names or not re.fullmatch(r"licenses/[A-Za-z0-9._/-]+", name):
            raise ValueError("Unknown, duplicate or unsafe notice path")
        parts = name.split("/")
        if any(part in {"", ".", ".."} for part in parts) or PurePosixPath(name).suffix not in {".txt", ".md"}:
            raise ValueError("Only named text notices are permitted")
        if type(entry["size"]) is not int or entry["size"] < 0 or not isinstance(entry["sha256"], str) or not re.fullmatch(r"[0-9a-f]{64}", entry["sha256"]):
            raise ValueError("Invalid notice size or checksum")
        if any(not isinstance(entry[k], str) or len(entry[k]) > 4096 for k in ("component", "version", "license", "source")):
            raise ValueError("Invalid notice metadata")
        data = read_text(name)
        if len(data) != entry["size"] or hashlib.sha256(data).hexdigest() != entry["sha256"]:
            raise ValueError("Preparation notice checksum or size mismatch")
        seen.add(name)
    if seen != names:
        raise ValueError("Unindexed preparation notice")
    return names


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
                notices = check_notices(kit, files)
                allowed_packs = {"ie1", "ie1en", "ie1it", "ie1es", "ie1jp", "ie2fr", "ie2en", "ie2it", "ie2es", "ie3_eur"}
                for name in files:
                    p = PurePosixPath(name)
                    if p.is_absolute() or ".." in p.parts or p.suffix.lower() in FORBIDDEN:
                        raise ValueError(f"Forbidden preparation kit entry: {name}")
                    if name in notices or name in {"kit.txt", "libie_compiler.so", "libie3_prepare.so"}:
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
