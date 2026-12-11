#!/usr/bin/env bash
# The Linux launcher's media framework (docs/development.md, "Linux AppImage: the media
# framework"): the GStreamer plugins WebKitGTK needs to play audio, and the AppRun hook that makes
# it look for them inside the AppImage, never on the host. Without them a system with no
# GStreamer audio plugins where the bundled GStreamer looks (Fedora, Arch, SteamOS) saw the web
# view's process abort a few seconds after the start (0.1.31).
#
#   scripts/check-media-framework.sh dir <AppDir or squashfs-root>
#   scripts/check-media-framework.sh tar <IE-Recomp-X.Y.Z-Linux-x64.tar.xz>
#
# Used by scripts/catalog-package.sh linux (and so by the Linux job of version.yml).
set -euo pipefail

PLUGINS="coreelements typefindfunctions playback autodetect app audioconvert audioresample volume wavparse pulseaudio"
HOOK=apprun-hooks/linuxdeploy-plugin-gstreamer.sh
SCANNER=usr/lib/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner

die() { echo "check-media-framework: $*" >&2; exit 1; }

case "${1:-}" in
dir)
  root=${2:?folder}
  for p in $PLUGINS; do
    [ -f "$root/usr/lib/gstreamer-1.0/libgst$p.so" ] || die "$root: no GStreamer plugin $p (usr/lib/gstreamer-1.0/libgst$p.so)"
  done
  [ -f "$root/$SCANNER" ] || die "$root: no $SCANNER"
  [ -f "$root/$HOOK" ] || die "$root: no $HOOK"
  grep -q 'GST_PLUGIN_SYSTEM_PATH_1_0="${APPDIR}/usr/lib/gstreamer-1.0"' "$root/$HOOK" || die "$HOOK does not point GStreamer inside the AppImage"
  grep -q 'GST_PLUGIN_SCANNER_1_0="${APPDIR}/' "$root/$HOOK" || die "$HOOK does not set the plugin scanner inside the AppImage"
  grep -q 'export APPDIR="${APPDIR:-' "$root/$HOOK" || die "$HOOK does not find the AppDir of an unpacked AppImage (run with APPDIR unset)"
  grep -q "linuxdeploy-plugin-gstreamer.sh" "$root/AppRun" || die "AppRun does not run $HOOK"
  ;;
tar)
  tarball=${2:?tarball}
  list=$(tar -tJf "$tarball" | sed 's|^\./||')
  for f in $(for p in $PLUGINS; do echo "usr/lib/gstreamer-1.0/libgst$p.so"; done) "$SCANNER" "$HOOK" AppRun; do
    grep -qxF "$f" <<<"$list" || die "$tarball: no $f"
  done
  ;;
*)
  sed -n '2,12p' "$0" >&2
  exit 2
  ;;
esac
echo "Media framework: ${PLUGINS// /, }, plugin scanner and AppRun hook present (${2})"
