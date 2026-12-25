#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
target=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --locked --release --target "$target"
target_dir=$(cd "${CARGO_TARGET_DIR:-target}" && pwd)
# The GNU target links the loader dynamically. MSVC includes it statically.
loader=$(cargo metadata --format-version 1 --offline --locked --filter-platform "$target" | python3 -c '
import json, sys
from pathlib import Path
package, = (p for p in json.load(sys.stdin)["packages"] if p["name"] == "webview2-com-sys")
print(Path(package["manifest_path"]).parent / "x64" / "WebView2Loader.dll")
')
mkdir -p dist
python3 packaging/notices.py "$target" > "$target_dir/ThirdParty.txt"
makensis "-DVERSION=$version" "-DBIN=$target_dir/$target/release/simlecraft.exe" \
    "-DWEBVIEW_LOADER=$loader" "-DNOTICES=$target_dir/ThirdParty.txt" packaging/windows.nsi
