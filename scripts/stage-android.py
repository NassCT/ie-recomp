#!/usr/bin/env python3
"""Stage the shared Tauri launcher and a local game-free native host for Android.

Run after Tauri's android init and Rust Android build. Only the ignored generated
Android project is changed. The host checkout is a local input; no game module,
cartridge, secret, signature key, or extracted game asset is copied. An optional
verified game-free preparation kit may be embedded for a private test.
"""
import argparse
import hashlib
import io
import json
import os
import re
import shutil
import struct
import subprocess
from pathlib import Path, PurePosixPath
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "src-tauri/gen/android"
APP = PROJECT / "app"
MAIN = APP / "src/main"
PACKAGE = "io.github.nassct.ierecomp"
NS = "{http://schemas.android.com/apk/res/android}"
ET.register_namespace("android", NS[1:-1])


def need(path):
    if not path.is_file():
        raise SystemExit(f"Required build input is missing: {path}")
    return path


def replace(path, changes):
    text = need(path).read_text()
    for old, new in changes:
        text = text.replace(old, new)
    path.write_text(text)



# Overrides must name independently verified game-free artifacts, not just
# another checkout with the same version string. Keep their exact bytes in
# memory between verification and staging so a changed source cannot slip in.
SDL_VERSION = "3.4.18"
SDL_MEMBER = "prefab/modules/SDL3-shared/libs/android.arm64-v8a/libSDL3.so"
MAX_NATIVE_INPUT = 128 * 1024 * 1024
FORBIDDEN_GAME_SUFFIXES = {".nds", ".3ds", ".cci", ".cia", ".cxi", ".sav", ".dsv", ".pak", ".iemod", ".iekit", ".rom"}


def pinned_input(host, default, override, sha, label):
    path = need(override if override is not None else host / default)
    external = override is not None or not path.resolve().is_relative_to(host.resolve())
    if external and not sha:
        raise ValueError(f"{label}: explicit/external artifact requires its expected SHA-256")
    if sha is not None and not re.fullmatch(r"[0-9a-f]{64}", sha):
        raise ValueError(f"{label}: expected SHA-256 must be lowercase hex")
    with path.open("rb") as handle:
        expected_size = os.fstat(handle.fileno()).st_size
        if not 0 < expected_size <= MAX_NATIVE_INPUT:
            raise ValueError(f"{label}: invalid artifact size")
        data = handle.read(expected_size + 1)
    if len(data) != expected_size:
        raise ValueError(f"{label}: artifact size changed during verification")
    actual = hashlib.sha256(data).hexdigest()
    if sha is not None and sha != actual:
        raise ValueError(f"{label}: artifact SHA-256 mismatch")
    return data, {"sha256": actual, "size": len(data), "pinned": sha is not None,
                  "input": "external" if external else "checkout"}, external


def elf_exports(data, label):
    """Strict little-endian ELF64 ET_DYN ARM64, 16 KiB, defined dynsym names."""
    def fail():
        raise ValueError(f"{label}: invalid ARM64 shared-library ELF or symbol table")
    if len(data) < 64 or data[:6] != b"\x7fELF\x02\x01" or data[6] != 1:
        fail()
    if struct.unpack_from("<HHI", data, 16) != (3, 183, 1):
        fail()
    phoff, shoff = struct.unpack_from("<QQ", data, 32)
    phsize, phnum, shsize, shnum = struct.unpack_from("<HHHH", data, 54)
    if phsize < 56 or not 1 <= phnum <= 256 or phoff + phsize * phnum > len(data):
        fail()
    if shsize < 64 or not 1 <= shnum <= 1024 or shoff + shsize * shnum > len(data):
        fail()
    loads = 0
    for i in range(phnum):
        kind, _, offset, vaddr, _, filesz, memsz, align = struct.unpack_from("<IIQQQQQQ", data, phoff + i * phsize)
        if kind == 1:
            loads += 1
            if align < 16384 or offset % 16384 != vaddr % 16384 or filesz > memsz or offset + filesz > len(data):
                raise ValueError(f"{label}: ELF load incompatible with 16 KiB pages")
    if not loads:
        fail()
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, shoff + i * shsize) for i in range(shnum)]
    names = set()
    for sec in sections:
        if sec[1] != 11:  # SHT_DYNSYM
            continue
        start, size, link, entry_size = sec[4], sec[5], sec[6], sec[9]
        if entry_size != 24 or size % entry_size or size > 100_000 * entry_size or start + size > len(data) or link >= len(sections):
            fail()
        strings = sections[link]
        ststart, stsize = strings[4], strings[5]
        if strings[1] != 3 or ststart + stsize > len(data):
            fail()
        for pos in range(start, start + size, entry_size):
            index, info, other, shndx = struct.unpack_from("<IBBH", data, pos)
            if not shndx or (info >> 4) not in (1, 2) or (other & 3) not in (0, 3):
                continue
            if index >= stsize:
                fail()
            end = data.find(b"\0", ststart + index, ststart + stsize)
            if end < 0 or end - (ststart + index) > 4096:
                fail()
            names.add(data[ststart + index:end])
    if not names:
        fail()
    return names


def require_exports(data, label, expected):
    symbols = elf_exports(data, label)
    if not expected <= symbols or symbols & {b"ntr_module_describe", b"ntr_module_run", b"clockwork_module"}:
        raise ValueError(f"{label}: expected game-free host exports")


def checked_sdl(data):
    """Check prefab version/ABI and extract only the exact ARM64 SDL member."""
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        names = {item.filename for item in entries}
        allowed_so = {SDL_MEMBER.replace("arm64-v8a", abi) for abi in ("arm64-v8a", "armeabi-v7a", "x86", "x86_64")}
        if len(entries) != len(names) or len(entries) > 2048:
            raise ValueError("SDL AAR: duplicated or excessive entries")
        for item in entries:
            name = item.filename.rstrip("/")
            pure = PurePosixPath(name)
            if (not name or pure.is_absolute() or "\\" in name or any(part in ("", ".", "..") for part in name.split("/"))
                    or pure.suffix.lower() in FORBIDDEN_GAME_SUFFIXES
                    or pure.suffix.lower() == ".so" and name not in allowed_so):
                raise ValueError("SDL AAR: unexpected path or native/game entry")
        def small_json(name):
            if archive.getinfo(name).file_size > 8192:
                raise ValueError("SDL AAR: oversized prefab metadata")
            return json.loads(archive.read(name))
        prefab = small_json("prefab/prefab.json")
        abi = small_json("prefab/modules/SDL3-shared/libs/android.arm64-v8a/abi.json")
        if (not isinstance(prefab, dict) or prefab.get("name") != "SDL3" or prefab.get("version") != SDL_VERSION
                or not isinstance(abi, dict) or abi.get("abi") != "arm64-v8a" or abi.get("static") is not False):
            raise ValueError("SDL AAR: version or ABI mismatch")
        if archive.getinfo(SDL_MEMBER).file_size > MAX_NATIVE_INPUT:
            raise ValueError("SDL AAR: oversized ARM64 library")
        native = archive.read(SDL_MEMBER)
        require_exports(native, "SDL library", {b"SDL_GetVersion", b"SDL_Init"})
    return native


def host_source_revision(host):
    """Best-effort source identity; no paths, credentials or filenames logged."""
    try:
        commit = subprocess.check_output(["git", "-C", str(host), "rev-parse", "HEAD"], stderr=subprocess.DEVNULL, text=True).strip()
        if not re.fullmatch(r"[0-9a-f]{40,64}", commit):
            return None, None
        dirty = bool(subprocess.check_output(["git", "-C", str(host), "status", "--porcelain", "--untracked-files=no"], stderr=subprocess.DEVNULL))
        return commit, dirty
    except (OSError, subprocess.SubprocessError):
        return None, None


def stage_native_inputs(args, host, version):
    host_lib, host_info, external = pinned_input(host, "build/android/libie_recomp_host.so", args.host_lib, args.host_lib_sha256, "DS host library")
    if external and args.host_lib_engine_version is None:
        raise ValueError("External DS host library requires its verified engine version")
    if args.host_lib_engine_version is not None and args.host_lib_engine_version != version:
        raise ValueError("DS host artifact engine version does not match the Java host source VERSION")
    require_exports(host_lib, "DS host library", {b"ntr_android_host_main"})
    sdl_aar, sdl_info, _ = pinned_input(host, f"build/android/SDL3-{SDL_VERSION}.aar", args.sdl_aar, args.sdl_aar_sha256, "SDL AAR")
    sdl_lib = checked_sdl(sdl_aar)
    commit, dirty = host_source_revision(host)
    metadata = {"formatVersion": 1, "javaHost": {"version": version, "commit": commit, "trackedChanges": dirty},
                "dsHost": {**host_info, "engineVersion": version, "abi": "arm64-v8a"},
                "sdlAar": {**sdl_info, "version": SDL_VERSION},
                "sdlArm64": {"sha256": hashlib.sha256(sdl_lib).hexdigest(), "size": len(sdl_lib), "abi": "arm64-v8a"}}
    return host_lib, sdl_aar, sdl_lib, metadata


def stage(args):
    host = args.host.resolve()
    origin = host / "android/app/src/main"
    version = need(host / "VERSION").read_text().strip()
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or not re.fullmatch(r"\d+\.\d+\.\d+", args.engine3ds_version):
        raise SystemExit("Invalid engine version")
    kit_sha = ""
    if args.kit:
        with need(args.kit).open("rb") as kit:
            kit_sha = hashlib.file_digest(kit, "sha256").hexdigest()
    if args.embed_kit and not args.kit:
        raise SystemExit("An embedded kit must be supplied and pinned")
    if args.embed_kit and not args.preview:
        raise SystemExit("Embed the kit only for explicitly prepared private previews; the released app downloads its pinned kit")
    if args.kit_url and (not kit_sha or not re.fullmatch(r"https://github\.com/NassCT/(ie-recomp-engine|ie-recomp)/releases/download/[A-Za-z0-9._-]+/[A-Za-z0-9._-]+\.iekit", args.kit_url)):
        raise SystemExit("Download requires a pinned kit and an official release URL")

    # Verify overrides before changing any generated Android files.
    try:
        host_lib, sdl_aar, sdl_lib, native_metadata = stage_native_inputs(args, host, version)
    except (ValueError, KeyError, OSError, zipfile.BadZipFile) as exc:
        raise SystemExit(f"Invalid native staging inputs: {exc}") from exc

    package = MAIN / "java" / PACKAGE.replace(".", "/")
    package.mkdir(parents=True, exist_ok=True)
    # A finite set of host source files. Do not copy any build outputs or game data.
    names = ("DiagnosticReport GameActivity GameCatalog GameLaunchConfig KitDownload LauncherActivity "
             "ModuleBridge ModuleError ModuleManifest ModuleStore GameSession PcLink PhonePreparer PrepareKit RememberedCartridge "
             "PrepareService PrepareStatus SaveBackupManager ScanActivity CartridgeHash CartridgeVerificationOverlay PendingCartridgeFd PreparationNotices PreparationOrigin ModuleReplacement").split()
    for name in names:
        shutil.copyfile(need(origin / "java" / PACKAGE.replace(".", "/") / f"{name}.java"), package / f"{name}.java")
    # The compiler notification returns to the shared launcher, not the legacy library.
    replace(package / "PrepareService.java", [("new Intent(this, LauncherActivity.class)", "new Intent(this, MainActivity.class)")])
    shutil.copyfile(ROOT / "src-tauri/mobile/android/MobileHostPlugin.kt", package / "MobileHostPlugin.kt")
    shutil.copyfile(ROOT / "src-tauri/mobile/android/MobileCartridgeAccess.kt", package / "MobileCartridgeAccess.kt")
    shutil.copyfile(ROOT / "src-tauri/mobile/android/MobilePreparationGuard.kt", package / "MobilePreparationGuard.kt")

    # Keep the generated Tauri theme/provider; reuse the native host's translations
    # and project icon, and make the desktop launcher activity the sole entry point.
    for source in sorted((origin / "res").glob("values*/strings.xml")):
        target = MAIN / "res" / source.parent.name / "strings.xml"
        target.parent.mkdir(parents=True, exist_ok=True)
        xml = ET.parse(source)
        if source.parent.name == "values":
            ET.SubElement(xml.getroot(), "string", {"name": "main_activity_title"}).text = "Inazuma Eleven Recomp"
        xml.write(target, encoding="utf-8", xml_declaration=True)
    # Only launcher-owned drawable assets, never images extracted from a cartridge.
    for dirname in ("drawable", "mipmap-anydpi-v26", "mipmap-xxxhdpi"):
        for source in (origin / "res" / dirname).iterdir():
            dst = MAIN / "res" / dirname / source.name
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, dst)
    # Explicit system-backup allowlists from the native host. Do not copy the
    # whole resource tree, which would broaden the staged input set.
    for relative in ("xml/backup_rules.xml", "xml-v28/backup_rules.xml", "xml/data_extraction_rules.xml"):
        src = need(origin / "res" / relative)
        target = MAIN / "res" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, target)
    manifest_path = MAIN / "AndroidManifest.xml"
    manifest = ET.parse(manifest_path)
    native = ET.parse(origin / "AndroidManifest.xml").getroot()
    root = manifest.getroot()
    def key(node):
        return (node.tag, node.get(NS + "name"), node.get(NS + "glEsVersion"))
    existing = {key(node) for node in root}
    for node in native:
        if node.tag in ("uses-permission", "uses-feature") and key(node) not in existing:
            root.insert(0, node)
    application = root.find("application")
    native_app = native.find("application")
    application.attrib.update(native_app.attrib)
    application.set(NS + "usesCleartextTraffic", "false")
    components = {key(node) for node in application}
    for node in native_app:
        if node.tag not in ("activity", "service") or key(node) in components:
            continue
        node.set(NS + "exported", "false")
        for intent in node.findall("intent-filter"):
            node.remove(intent)
        application.append(node)
    # Dedicated update provider: only the verified APK download cache, not the
    # player's cartridge, module store or saves, is exposed to the installer.
    if not any(n.get(NS + "name") == "android.permission.REQUEST_INSTALL_PACKAGES" for n in root.findall("uses-permission")):
        root.insert(0, ET.Element("uses-permission", {NS + "name": "android.permission.REQUEST_INSTALL_PACKAGES"}))
    if not any(n.get(NS + "authorities") == "${applicationId}.updates" for n in application.findall("provider")):
        provider = ET.SubElement(application, "provider", {NS + "name": "io.github.nassct.ierecomp.UpdateFileProvider", NS + "authorities": "${applicationId}.updates", NS + "exported": "false", NS + "grantUriPermissions": "true"})
        ET.SubElement(provider, "meta-data", {NS + "name": "android.support.FILE_PROVIDER_PATHS", NS + "resource": "@xml/update_paths"})
    (MAIN / "res/xml/update_paths.xml").write_text('<paths xmlns:android="http://schemas.android.com/apk/res/android"><cache-path name="updates" path="ie-recomp-updates/" /></paths>')
    shutil.copyfile(ROOT / "src-tauri/mobile/android/UpdateFileProvider.kt", package / "UpdateFileProvider.kt")
    if not any(n.get(NS + "authorities") == "${applicationId}.share" for n in application.findall("provider")):
        provider = ET.SubElement(application, "provider", {NS + "name": "io.github.nassct.ierecomp.ShareFileProvider", NS + "authorities": "${applicationId}.share", NS + "exported": "false", NS + "grantUriPermissions": "true"})
        ET.SubElement(provider, "meta-data", {NS + "name": "android.support.FILE_PROVIDER_PATHS", NS + "resource": "@xml/share_paths"})
    (MAIN / "res/xml/share_paths.xml").write_text('<paths xmlns:android="http://schemas.android.com/apk/res/android"><cache-path name="shares" path="ie-recomp-share/" /></paths>')
    shutil.copyfile(ROOT / "src-tauri/mobile/android/ShareFileProvider.kt", package / "ShareFileProvider.kt")
    manifest.write(manifest_path, encoding="utf-8", xml_declaration=True)

    jni = MAIN / "jniLibs/arm64-v8a"
    libs = APP / "libs"
    jni.mkdir(parents=True, exist_ok=True)
    libs.mkdir(parents=True, exist_ok=True)
    for target, source in (("libie2_launcher_lib.so", args.launcher_lib),
                           ("libie_recomp_3ds_host.so", args.host3ds),):
        shutil.copyfile(need(source), jni / target)
    # Stage precisely the bytes verified before any generated project writes.
    (jni / "libie_recomp_host.so").write_bytes(host_lib)
    (libs / f"SDL3-{SDL_VERSION}.aar").write_bytes(sdl_aar)
    (jni / "libSDL3.so").write_bytes(sdl_lib)

    if args.embed_kit:
        assets = MAIN / "assets"
        assets.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(need(args.kit), assets / "preparation.iekit")
    elif (MAIN / "assets/preparation.iekit").exists():
        raise SystemExit("An embedded test kit is still staged. Use a fresh generated project or explicitly embed the correct pinned kit.")

    (PROJECT / "embedded-kit.sha256").write_text(kit_sha if args.embed_kit else "")

    # Build with the project's accepted SDK 35 toolchain. The newer Tauri CLI
    # generates a Gradle 9 / SDK 37 template; the generated source remains Tauri.
    replace(PROJECT / "build.gradle.kts", [("gradle:9.5.2", "gradle:8.7.3")])
    # Rust is cross-built explicitly by Cargo, so Gradle packages its real ELF,
    # with no second build nor alternative Java-based UI.
    app_build = f'''import org.jetbrains.kotlin.gradle.dsl.JvmTarget
plugins {{
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}}
android {{
    namespace = "{PACKAGE}"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    ndkVersion = "29.0.14206865"
    defaultConfig {{
        applicationId = "{PACKAGE}{'.preview' if args.preview else ''}"
        minSdk = 24
        targetSdk = 35
        versionCode = {args.version_code}
        versionName = "{args.version_name}"
        ndk {{ abiFilters.add("arm64-v8a") }}
        buildConfigField("String", "ENGINE_VERSION", "\\\"{version}\\\"")
        buildConfigField("String", "ENGINE_3DS_VERSION", "\\\"{args.engine3ds_version}\\\"")
        buildConfigField("String", "SDL3_VERSION", "\\\"3.4.18\\\"")
        buildConfigField("String", "KIT_SHA256", "\\\"{kit_sha}\\\"")
        buildConfigField("String", "KIT_URL", "\\\"{args.kit_url}\\\"")
        buildConfigField("boolean", "EMBEDDED_PREPARATION_KIT", "{str(args.embed_kit).lower()}")
        buildConfigField("int", "MODULE_ABI_VERSION", "1")
        buildConfigField("String", "TARGET_CPU_ABI", "\\\"arm64-v8a\\\"")
        buildConfigField("String", "HOST_APP_ID", "\\\"{PACKAGE}\\\"")
    }}
    buildFeatures {{ buildConfig = true }}
    buildTypes {{
        getByName("release") {{ isMinifyEnabled = false }}
    }}
    packaging {{ jniLibs {{ useLegacyPackaging = false }} }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }}
}}
kotlin {{ compilerOptions {{ jvmTarget = JvmTarget.JVM_1_8 }} }}
dependencies {{
    implementation(files("libs/SDL3-3.4.18.aar"))
    implementation("com.google.zxing:core:3.5.3")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.8.7")
}}
apply(from = file("tauri.build.gradle.kts"))
'''
    (APP / "build.gradle.kts").write_text(app_build)
    # The generated Rust Gradle plugin would build a second library and pull
    # an unnecessary Kotlin DSL plugin from the Gradle plugin portal. Keep it
    # intact outside the recognized buildSrc location for this staged build.
    buildsrc = PROJECT / "buildSrc"
    if buildsrc.exists():
        archived = PROJECT / "tauri-rust-buildsrc"
        if archived.exists():
            raise SystemExit("Generated buildSrc already archived; regenerate in a fresh project")
        buildsrc.rename(archived)
    replace(PROJECT / "gradle/wrapper/gradle-wrapper.properties", [("gradle-9.9.2-bin.zip", "gradle-8.11.1-bin.zip")])
    replace(PROJECT / "gradle.properties", [("org.gradle.configuration-cache=true", "org.gradle.configuration-cache=false"), ("android.builtInKotlin=false", ""), ("android.newDsl=false", "")])
    props = PROJECT / "gradle.properties"
    if "android.useAndroidX=true" not in props.read_text():
        with props.open("a") as out:
            out.write("\nandroid.useAndroidX=true\n")
    # Work from local copies of the locked Cargo libraries, not edits to the
    # registry nor a substitution of the Tauri implementation.
    settings = need(PROJECT / "tauri.settings.gradle")
    text = settings.read_text()
    for match in re.finditer(r"project\('(:[\w-]+)'\)\.projectDir = new File\(\"([^\"]+)\"\)", text):
        source = Path(match.group(2))
        dst = PROJECT / "sdk35-libraries" / match.group(1).lstrip(":")
        if source.resolve() != dst.resolve():
            shutil.copytree(source, dst, dirs_exist_ok=True, ignore=shutil.ignore_patterns("build", ".gradle"))
            text = text.replace(match.group(0), f"project('{match.group(1)}').projectDir = new File(rootDir, 'sdk35-libraries/{dst.name}')")
        replace(dst / "build.gradle.kts", [("compileSdk = 36", 'compileSdk = 35\n    buildToolsVersion = "35.0.0"')])
    settings.write_text(text)
    replace(APP / "tauri.build.gradle.kts", [("lifecycle-process:2.10.0", "lifecycle-process:2.8.7")])
    (PROJECT / "native-inputs.json").write_text(json.dumps(native_metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("Staged shared Android launcher (ARM64; game-free native libraries only)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", type=Path, required=True)
    parser.add_argument("--host-lib", type=Path, help="explicit verified game-free DS host artifact")
    parser.add_argument("--host-lib-sha256", help="expected exact DS host binary digest; required for external/explicit inputs")
    parser.add_argument("--host-lib-engine-version", help="verified DS artifact engine version; must match host VERSION")
    parser.add_argument("--sdl-aar", type=Path, help="explicit verified SDL3 AAR")
    parser.add_argument("--sdl-aar-sha256", help="expected exact AAR digest; required for external/explicit inputs")
    parser.add_argument("--host3ds", type=Path, required=True)
    parser.add_argument("--engine3ds-version", required=True)
    parser.add_argument("--launcher-lib", type=Path, required=True)
    parser.add_argument("--kit", type=Path)
    parser.add_argument("--kit-url", default="")
    parser.add_argument("--embed-kit", action="store_true", help="private game-free pinned kit in the preview APK")
    parser.add_argument("--preview", action="store_true")
    parser.add_argument("--version-code", type=int, required=True)
    parser.add_argument("--version-name", required=True)
    args = parser.parse_args()
    if not 0 < args.version_code < 2100000000 or not re.fullmatch(r"\d+\.\d+\.\d+", args.version_name):
        parser.error("Invalid Android package version")
    stage(args)
