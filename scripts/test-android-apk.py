#!/usr/bin/env python3
"""Synthetic packaging regression tests; never require a cartridge or real APK."""
import hashlib
import importlib.util
import io
from pathlib import Path
import struct
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("check_android_apk", Path(__file__).with_name("check-android-apk.py"))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


def elf():
    data = bytearray(120)
    data[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<H", data, 18, 183)
    struct.pack_into("<Q", data, 32, 64)
    struct.pack_into("<HH", data, 54, 56, 1)
    struct.pack_into("<IIQQQQQQ", data, 64, 1, 5, 0, 0, 0, 120, 120, 16384)
    return data


def kit(extra=None):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as archive:
        archive.writestr("kit.txt", "fixture")
        if extra:
            archive.writestr(extra, "fixture")
    return buf.getvalue()


class AndroidPackageTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.path = Path(self.directory.name) / "fixture.apk"

    def package(self, data=None, name="assets/preparation.iekit"):
        with zipfile.ZipFile(self.path, "w") as archive:
            for native in check.NATIVE:
                archive.writestr(native, elf())
            for required in ("AndroidManifest.xml", "classes.dex", "resources.arsc"):
                archive.writestr(required, "fixture")
            if data is not None:
                archive.writestr(name, data)

    def test_plain_host(self):
        self.package()
        check.check(self.path)

    def test_explicit_pinned_preview_kit(self):
        data = kit()
        self.package(data)
        check.check(self.path, hashlib.sha256(data).hexdigest())

    def test_private_kit_requires_explicit_hash(self):
        self.package(kit())
        with self.assertRaises(ValueError):
            check.check(self.path)

    def test_wrong_hash(self):
        self.package(kit())
        with self.assertRaises(ValueError):
            check.check(self.path, "0" * 64)

    def test_unexpected_asset_name(self):
        data = kit()
        self.package(data, "assets/other.iekit")
        with self.assertRaises(ValueError):
            check.check(self.path, hashlib.sha256(data).hexdigest())

    def test_nested_cartridge_rejected(self):
        data = kit("packs/ie3_eur/game.3ds")
        self.package(data)
        with self.assertRaises(ValueError):
            check.check(self.path, hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    unittest.main()
