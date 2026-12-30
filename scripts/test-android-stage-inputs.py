#!/usr/bin/env python3
"""Synthetic staging preflight only. Never stages or builds an Android project."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import struct
import tempfile
from types import SimpleNamespace
import unittest
import zipfile

stage = runpy.run_path(str(Path(__file__).with_name("stage-android.py")))
SDL_MEMBER = stage["SDL_MEMBER"]


def elf(symbols, machine=183, align=16384, kind=3):
    """Minimal synthetic dynamic symbol table; no runnable code or game data."""
    names = bytearray(b"\0")
    entries = bytearray(24)
    for name in symbols:
        start = len(names)
        names.extend(name + b"\0")
        entries.extend(struct.pack("<IBBHQQ", start, 0x12, 0, 1, 0, 0))
    str_offset, sym_offset, shoff = 120, 256, 512
    data = bytearray(shoff + 3 * 64)
    struct.pack_into("<16sHHIQQQIHHHHHH", data, 0, b"\x7fELF\x02\x01\x01" + b"\0" * 9,
                     kind, machine, 1, 0, 64, shoff, 0, 64, 56, 1, 64, 3, 0)
    struct.pack_into("<IIQQQQQQ", data, 64, 1, 5, 0, 0, 0, len(data), len(data), align)
    data[str_offset:str_offset + len(names)] = names
    data[sym_offset:sym_offset + len(entries)] = entries
    struct.pack_into("<IIQQQQIIQQ", data, shoff + 64, 0, 3, 0, 0, str_offset, len(names), 0, 0, 1, 0)
    struct.pack_into("<IIQQQQIIQQ", data, shoff + 128, 0, 11, 0, 0, sym_offset, len(entries), 1, 0, 8, 24)
    return bytes(data)


def aar(version="3.4.18", abi="arm64-v8a", native=None, extra=None):
    out = io.BytesIO()
    prefix = "prefab/modules/SDL3-shared/libs/android.arm64-v8a/"
    with zipfile.ZipFile(out, "w") as z:
        z.writestr("prefab/prefab.json", json.dumps({"name": "SDL3", "version": version}))
        z.writestr(prefix + "abi.json", json.dumps({"abi": abi, "static": False}))
        z.writestr(SDL_MEMBER, elf([b"SDL_Init", b"SDL_GetVersion"]) if native is None else native)
        if extra:
            z.writestr(*extra)
    return out.getvalue()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class StageInputTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.host = self.root / "host"
        dest = self.host / "build/android"
        dest.mkdir(parents=True)
        self.hostlib = dest / "libie_recomp_host.so"
        self.sdl = dest / "SDL3-3.4.18.aar"
        self.hostlib.write_bytes(elf([b"ntr_android_host_main"]))
        self.sdl.write_bytes(aar())
        (self.host / "VERSION").write_text("0.1.65\n")
        self.args = SimpleNamespace(host_lib=None, host_lib_sha256=None, host_lib_engine_version=None,
                                    sdl_aar=None, sdl_aar_sha256=None)

    def verify(self):
        return stage["stage_native_inputs"](self.args, self.host, "0.1.65")

    def test_default_checkout(self):
        host, sdl, native, meta = self.verify()
        self.assertEqual(host, self.hostlib.read_bytes())
        self.assertEqual(sdl, self.sdl.read_bytes())
        self.assertEqual(meta["dsHost"]["sha256"], digest(self.hostlib))
        self.assertFalse(meta["dsHost"]["pinned"])
        self.assertEqual(meta["sdlArm64"]["sha256"], hashlib.sha256(native).hexdigest())
        self.assertNotIn(str(self.root), json.dumps(meta))

    def test_explicit_requires_digest_and_version(self):
        self.args.host_lib = self.hostlib
        with self.assertRaisesRegex(ValueError, "requires its expected SHA-256"):
            self.verify()
        self.args.host_lib_sha256 = digest(self.hostlib)
        with self.assertRaisesRegex(ValueError, "requires its verified engine version"):
            self.verify()
        self.args.host_lib_engine_version = "0.1.64"
        with self.assertRaisesRegex(ValueError, "does not match"):
            self.verify()
        self.args.host_lib_engine_version = "0.1.65"
        self.args.sdl_aar = self.sdl
        with self.assertRaisesRegex(ValueError, "requires its expected SHA-256"):
            self.verify()
        self.args.sdl_aar_sha256 = digest(self.sdl)
        self.assertTrue(self.verify()[3]["dsHost"]["pinned"])
        self.assertTrue(self.verify()[3]["sdlAar"]["pinned"])

    def test_external_default_symlink(self):
        external = self.root / "host.so"
        self.hostlib.rename(external)
        self.hostlib.symlink_to(external)
        with self.assertRaisesRegex(ValueError, "requires its expected SHA-256"):
            self.verify()
        self.args.host_lib_sha256 = digest(external)
        self.args.host_lib_engine_version = "0.1.65"
        self.assertEqual(self.verify()[3]["dsHost"]["input"], "external")

    def test_tampering(self):
        self.args.host_lib_sha256 = digest(self.hostlib)
        self.hostlib.write_bytes(self.hostlib.read_bytes() + b"modified")
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            self.verify()
        self.args.host_lib_sha256 = digest(self.hostlib)
        self.args.sdl_aar_sha256 = "f" * 64
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            self.verify()
        self.args.host_lib_sha256 = "NOT A DIGEST"
        with self.assertRaisesRegex(ValueError, "lowercase hex"):
            self.verify()

    def test_wrong_abi_or_game_exports(self):
        for host in (elf([b"ntr_android_host_main"], machine=62), elf([b"ntr_android_host_main"], align=4096),
                     elf([b"ntr_android_host_main"], kind=1), elf([b"ntr_module_run"]),
                     elf([b"ntr_android_host_main", b"ntr_module_describe"])):
            with self.subTest(host=host[:20]):
                self.hostlib.write_bytes(host)
                with self.assertRaises(ValueError):
                    self.verify()

    def test_wrong_sdl_version_abi_or_native(self):
        for bad in (aar(version="3.4.17"), aar(abi="x86_64"), aar(native=elf([b"ntr_android_host_main"])),
                    aar(extra=("game.nds", b"synthetic")), aar(extra=("../outside", b"synthetic")),
                    aar(extra=("other.so", b"synthetic"))):
            self.sdl.write_bytes(bad)
            with self.assertRaises(ValueError):
                self.verify()

    def test_bad_preflight_never_touches_staging(self):
        self.args.host = self.host
        self.args.engine3ds_version = "0.1.0"
        self.args.kit = None
        self.args.embed_kit = False
        self.args.kit_url = ""
        self.args.preview = False
        self.args.host_lib = self.hostlib
        project = self.root / "must-not-be-created"
        method = stage["stage"]
        original = method.__globals__["MAIN"]
        try:
            method.__globals__["MAIN"] = project
            with self.assertRaisesRegex(SystemExit, "requires its expected SHA-256"):
                method(self.args)
            self.assertFalse(project.exists())
        finally:
            method.__globals__["MAIN"] = original


if __name__ == "__main__":
    unittest.main()
