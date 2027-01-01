#!/usr/bin/env python3
"""The parts of the Windows compiler a game needs: src-tauri/src/toolchain_parts.txt (roadmap 2.7.d).

  python3 scripts/toolchain-parts.py llvm-mingw-20260922-ucrt-x86_64.zip

The archive of toolchain.txt (the engines' kits) is 190 MB: compilers' libraries for three other
processors, a debugger, Python... The launcher asks the same server for these ranges of it alone,
checks each one, and unpacks the files that are whole in them. Run again when the kits pin another
archive; until then the launcher downloads it whole, as before. To add a file, take its line off
LEFT. The result: the archive's SHA-256 and size, then "<first byte> <end> <SHA-256>" a part.
"""
import hashlib
import re
import sys
import zipfile
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "src" / "toolchain_parts.txt"
# Never used by a preparation: C, C++ and resources (windres) for 64-bit Windows, linked with lld.
LEFT = re.compile(r"""^[^/]+/(
    (aarch64|armv7|i686|arm64ec)-w64-mingw32/ | python/ | busybox/ | share/ | x86_64-w64-mingw32/share/
  | include/[^/]+\.idl$ | lib/clang/[^/]+/(bin|share)/
  | lib/clang/[^/]+/lib/(?!windows/libclang_rt\.builtins-x86_64\.a$)
  | lib/(?!clang/)
  | bin/( (aarch64|armv7|i686|arm64ec)- | .*(lldb|clangd|clang-tidy|clang-format|scan-deps|scan-build|libpython|asan|libomp|widl|uwp)
        | llvm-(cov|ml|objdump|pdbutil|profdata|readelf|readobj|symbolizer|cxxfilt|size|strings|lib|nm|addr2line)\.exe$ | mingw32-make )
)""", re.X)
GAP = 1 << 20   # Two ranges this close are one: a request costs as much as what it would save.
MOST = 12 << 20  # A part cut short starts again: no part is long.


def parts(archive: Path) -> list[tuple[int, int]]:
    size = archive.stat().st_size
    with zipfile.ZipFile(archive) as z:
        items = sorted(z.infolist(), key=lambda i: i.header_offset)
        starts = [i.header_offset for i in items] + [z.start_dir]
    wanted = [(a, b) for i, a, b in zip(items, starts, starts[1:]) if not LEFT.match(i.filename)]
    wanted.append((starts[-1], size))
    joined: list[list[int]] = []
    for a, b in wanted:
        if joined and a - joined[-1][1] <= GAP:
            joined[-1][1] = b
        else:
            joined.append([a, b])
    return [(x, min(x + MOST, b)) for a, b in joined for x in range(a, b, MOST)]


def main() -> int:
    archive = Path(sys.argv[1])
    data = archive.read_bytes()
    found = parts(archive)
    lines = [f"{hashlib.sha256(data).hexdigest()} {len(data)}"]
    lines += [f"{a} {b} {hashlib.sha256(data[a:b]).hexdigest()}" for a, b in found]
    OUT.write_text("\n".join(lines) + "\n", newline="\n")
    print(f"{len(found)} parts, {sum(b - a for a, b in found) / 1e6:.1f} MB of {len(data) / 1e6:.1f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
