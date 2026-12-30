#!/usr/bin/env bash
# Optional Linux JVM smoke; no Android build, no cartridge or game assets.
# HOST_ENGINE_ROOT: checkout including ModuleStore's exact replacement guard.
# KOTLIN_COMPILER_CP: local compiler + runtime jars (Kotlin 2.2.10).
# KOTLIN_STDLIB: corresponding kotlin-stdlib jar. JAVA_HOME or PATH provides JDK.
set -euo pipefail
: "${HOST_ENGINE_ROOT:?set HOST_ENGINE_ROOT}"
: "${KOTLIN_COMPILER_CP:?set KOTLIN_COMPILER_CP}"
: "${KOTLIN_STDLIB:?set KOTLIN_STDLIB}"
root="$(cd "$(dirname "$0")/.." && pwd)"
src="$HOST_ENGINE_ROOT/android/app/src/main/java/io/github/nassct/ierecomp"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes" "$work/private-fixture"
names=(ModuleManifest ModuleStore GameLaunchConfig PrepareKit PreparationNotices PreparationOrigin PhonePreparer ModuleReplacement GameSession GameCatalog PrepareStatus)
sources=()
for name in "${names[@]}"; do sources+=("$src/$name.java"); done
javac --release 8 -encoding UTF-8 -Xlint:all,-options -Werror -d "$work/classes" "${sources[@]}" "$root/scripts/tests/android/system/Os.java"
java -Xmx512m -cp "$KOTLIN_COMPILER_CP" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler \
  -no-stdlib -no-reflect -jvm-target 1.8 -classpath "$work/classes:$KOTLIN_STDLIB" -d "$work/classes" \
  "$root/src-tauri/mobile/android/MobilePreparationGuard.kt" "$root/scripts/tests/MobilePreparationGuardSmoke.kt"
java -Xmx128m --add-opens java.base/java.io=ALL-UNNAMED -cp "$work/classes:$KOTLIN_STDLIB" \
  io.github.nassct.ierecomp.MobilePreparationGuardSmoke "$work/private-fixture"
