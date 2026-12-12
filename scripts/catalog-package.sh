#!/usr/bin/env bash
# The portable archives for the game catalogs, Quiver Launcher and RecompLauncher
# (docs/development.md, "Game catalogs"; roadmap 2.7.b and 6.1). Used by
# .github/workflows/version.yml, and by hand to try an archive before a release.
#
#   scripts/catalog-package.sh kit <windows|linux|macos> <dir>
#       The game kit of the latest game-v* release of NassCT/ie-recomp, checked against the
#       release's checksums, unpacked into <dir>/sdk. Prints the kit's version.
#   scripts/catalog-package.sh windows <X.Y.Z> <launcher.exe> <sdk dir> <out dir>
#       <out dir>/IE-Recomp-X.Y.Z-Windows-x64.zip: IE-Recomp.exe, sdk/, recomplauncher.json.
#   scripts/catalog-package.sh linux <X.Y.Z> <AppImage> <out dir>
#       The AppImage (packed with sdk/ and recomplauncher.json at its root) as
#       <out dir>/IE-Recomp-X.Y.Z-Linux-x64.AppImage, and the same folder unpacked as
#       <out dir>/IE-Recomp-X.Y.Z-Linux-x64.tar.xz. Both are refused without GStreamer's plugins
#       and their AppRun hook (scripts/check-media-framework.sh).
#   scripts/catalog-package.sh macos <X.Y.Z> <app> <sdk dir> <out dir>
#       <out dir>/IE-Recomp-X.Y.Z-macOS-universal.zip: IE-Recomp.app, sdk/ and recomplauncher.json
#       beside it (the kit stays outside the app, whose ad-hoc signature covers its content).
#       On a Mac (ditto keeps the app's links, modes and signature).
#
# The names never contain "Launcher" (the catalogs' file pattern is IE-Recomp-*-Windows-x64.zip,
# and must not take the installer) and only the version changes from one release to the next.
set -euo pipefail

REPO=NassCT/ie-recomp
ROOT=$(cd "$(dirname "$0")/.." && pwd)
# PYTHON: the interpreter, when python3 is not the right one (the Windows runner has "python").
PY=${PYTHON:-$(command -v python3 || command -v python)}

die() { echo "catalog-package: $*" >&2; exit 1; }

# unzip <zip> <dir>: unpacked into <dir>, without the archive's common top folder.
unzip_flat() {
  "$PY" - "$1" "$2" <<'EOF'
import os, shutil, sys, zipfile
src, dest = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(src) as z:
    names = [n for n in z.namelist() if n.strip("/")]
    tops = {n.split("/")[0] for n in names}
    strip = len(tops) == 1 and all("/" in n for n in names)
    for info in z.infolist():
        rel = info.filename.split("/", 1)[1] if strip else info.filename
        if not rel or rel.endswith("/"):
            continue
        out = os.path.join(dest, *rel.split("/"))
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with z.open(info) as r, open(out, "wb") as w:
            shutil.copyfileobj(r, w)
        mode = info.external_attr >> 16
        if mode & 0o111:
            os.chmod(out, 0o755)
EOF
}

sha256() { "$PY" -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"; }

case "${1:-}" in
kit)
  os=${2:?windows or linux}; dir=${3:?folder}
  case "$os" in windows) new="-Windows-x64.zip"; old="-windows.zip";; linux) new="-Linux-x64.zip"; old="-linux.zip";; macos) new="-macOS-universal.zip"; old="-macos.zip";; *) die "unknown system $os";; esac
  mkdir -p "$dir"
  # The latest published kit (no draft, no pre-release): what the launcher's own update takes.
  gh api "repos/$REPO/releases?per_page=100" > "$dir/releases.json"
  # tr: Python on Windows ends its line with \r, which would stay on the last URL.
  read -r tag url name sums < <("$PY" - "$dir/releases.json" "$new" "$old" <<'EOF' | tr -d '\r'
import json, sys
rels, new, old = json.load(open(sys.argv[1], encoding="utf-8")), sys.argv[2], sys.argv[3]
for r in rels:
    if not r["tag_name"].startswith("game-v") or r["draft"] or r["prerelease"]:
        continue
    assets = {a["name"]: a["browser_download_url"] for a in r["assets"]}
    kit = next((n for n in assets if n.startswith("IE-Recomp-Game-Kit-") and n.endswith(new)), None) \
        or next((n for n in assets if n.startswith("ie-recomp-kit-") and n.endswith(old)), None)
    sums = next((n for n in assets if n.endswith("-SHA256.txt")), None) or ("sha256sums.txt" if "sha256sums.txt" in assets else None)
    if kit and sums:
        print(r["tag_name"], assets[kit], kit, assets[sums])
        break
EOF
) || true
  [ -n "${tag:-}" ] || die "no published game kit for $os"
  curl -fsSL --retry 3 -o "$dir/$name" "$url"
  curl -fsSL --retry 3 -o "$dir/sums.txt" "$sums"
  want=$(tr -d '\r' < "$dir/sums.txt" | awk -v n="$name" '{f=$2; sub(/^\*/, "", f)} f == n {print $1}')
  [ -n "$want" ] || die "$name is not in the release's checksums"
  [ "$(sha256 "$dir/$name")" = "$want" ] || die "$name: wrong SHA-256"
  rm -rf "$dir/sdk"
  unzip_flat "$dir/$name" "$dir/sdk"
  [ -f "$dir/sdk/version.txt" ] || die "$name has no version.txt"
  rm -f "$dir/$name" "$dir/sums.txt" "$dir/releases.json"
  echo "$(tr -d '\r\n' < "$dir/sdk/version.txt") ($tag)"
  ;;

windows)
  v=${2:?version}; exe=${3:?launcher.exe}; sdk=${4:?sdk folder}; out=${5:?out folder}
  [ -f "$sdk/version.txt" ] || die "$sdk is not a kit"
  mkdir -p "$out"
  name="IE-Recomp-$v-Windows-x64.zip"
  stage="$out/stage"
  rm -rf "$stage" "${out:?}/$name"
  mkdir -p "$stage"
  cp "$exe" "$stage/IE-Recomp.exe"
  cp -R "$sdk" "$stage/sdk"
  cp "$ROOT/recomplauncher.json" "$stage/"
  # Everything at the top of the zip, recomplauncher.json beside the program. Relative paths:
  # the Windows runner's Python does not read the shell's /d/... paths.
  cd "$out"
  "$PY" - stage "$name" <<'EOF'
import os, sys, zipfile
stage, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for base, dirs, files in os.walk(stage):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(base, f)
            z.write(p, os.path.relpath(p, stage).replace(os.sep, "/"))
EOF
  rm -rf stage
  echo "$out/$name"
  ;;

linux)
  v=${2:?version}; appimage=${3:?AppImage}; out=${4:?out folder}
  mkdir -p "$out"
  out=$(cd "$out" && pwd)
  work=$(mktemp -d)
  cp "$appimage" "$work/app.AppImage" && chmod +x "$work/app.AppImage"
  # Unpacked the way the catalogs install it (no FUSE needed).
  (cd "$work" && ./app.AppImage --appimage-extract >/dev/null)
  root="$work/squashfs-root"
  [ -f "$root/recomplauncher.json" ] || die "the AppImage has no recomplauncher.json at its root"
  [ -f "$root/sdk/version.txt" ] || die "the AppImage has no sdk/ at its root"
  [ -x "$root/AppRun" ] || die "the AppImage has no AppRun"
  # GStreamer's plugins and their AppRun hook (WebKitGTK's audio; scripts/check-media-framework.sh).
  "$ROOT/scripts/check-media-framework.sh" dir "$root"
  cp "$work/app.AppImage" "$out/IE-Recomp-$v-Linux-x64.AppImage"
  tar -C "$root" --owner=0 --group=0 --numeric-owner -cJf "$out/IE-Recomp-$v-Linux-x64.tar.xz" .
  "$ROOT/scripts/check-media-framework.sh" tar "$out/IE-Recomp-$v-Linux-x64.tar.xz"
  rm -rf "$work"
  ls -1 "$out"/IE-Recomp-"$v"-Linux-x64.*
  ;;

macos)
  v=${2:?version}; app=${3:?app}; sdk=${4:?sdk folder}; out=${5:?out folder}
  [ -f "$sdk/version.txt" ] || die "$sdk is not a kit"
  [ -d "$app/Contents/MacOS" ] || die "$app is not a Mac app"
  mkdir -p "$out"
  out=$(cd "$out" && pwd)
  name="IE-Recomp-$v-macOS-universal.zip"
  stage=$(mktemp -d)
  ditto "$app" "$stage/IE-Recomp.app"
  codesign --verify --deep --strict "$stage/IE-Recomp.app" || die "the app's signature does not hold"
  ditto "$sdk" "$stage/sdk"
  cp "$ROOT/recomplauncher.json" "$stage/"
  rm -f "$out/$name"
  # The folder's content at the top of the zip, recomplauncher.json beside the app.
  (cd "$stage" && ditto -c -k --norsrc . "$out/$name")
  rm -rf "$stage"
  echo "$out/$name"
  ;;

*)
  sed -n '2,24p' "$0" >&2
  exit 2
  ;;
esac
