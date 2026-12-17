#!/usr/bin/env bash
# Build kaleidata-wasm and generate JS bindings for apps/web (see ADR-0002).
# Usage: scripts/build-wasm.sh [--dev]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out_dir="$root/apps/web/generated/wasm"
# Honors CARGO_TARGET_DIR; a target-dir set in .cargo/config.toml is not supported.
target_dir="${CARGO_TARGET_DIR:-$root/target}"
profile="release"
# Not an array: an empty array trips `set -u` on macOS's bash 3.2.
profile_flag="--release"
# Function names make up about 40% of the release .wasm. Drop them, and the
# producers section, from release builds; debug builds keep them for stack traces.
# Not an array, for the same reason as profile_flag.
bindgen_flags="--remove-name-section --remove-producers-section"
if [[ "${1:-}" == "--dev" ]]; then
  profile="debug"
  profile_flag=""
  bindgen_flags=""
fi

# wasm-bindgen-cli must match the wasm-bindgen crate version exactly.
expected="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/"/, "", $3); print $3; exit }' "$root/Cargo.lock")"
if [[ -z "$expected" ]]; then
  echo "Could not find the wasm-bindgen version in Cargo.lock." >&2
  exit 1
fi

bindgen="$(command -v wasm-bindgen || true)"
if [[ -z "$bindgen" && -x "${CARGO_HOME:-$HOME/.cargo}/bin/wasm-bindgen" ]]; then
  bindgen="${CARGO_HOME:-$HOME/.cargo}/bin/wasm-bindgen"
fi
if [[ -z "$bindgen" ]]; then
  echo "wasm-bindgen-cli is not installed. Run:" >&2
  echo "  cargo install wasm-bindgen-cli --version $expected --locked" >&2
  exit 1
fi

actual="$("$bindgen" --version | awk '{ print $2 }')"
if [[ "$actual" != "$expected" ]]; then
  echo "wasm-bindgen-cli $actual does not match wasm-bindgen $expected in Cargo.lock. Run:" >&2
  echo "  cargo install wasm-bindgen-cli --version $expected --locked --force" >&2
  exit 1
fi

cd "$root"
# shellcheck disable=SC2086 # profile_flag is intentionally unquoted so that "" expands to nothing.
cargo build --locked $profile_flag --target wasm32-unknown-unknown -p kaleidata-wasm

wasm="$target_dir/wasm32-unknown-unknown/$profile/kaleidata_wasm.wasm"
if [[ ! -f "$wasm" ]]; then
  echo "Build output not found: $wasm" >&2
  exit 1
fi

rm -rf "$out_dir"
# shellcheck disable=SC2086 # bindgen_flags is intentionally unquoted, as above.
"$bindgen" \
  --target web \
  $bindgen_flags \
  --out-dir "$out_dir" \
  --out-name kaleidata_wasm \
  "$wasm"
# Shipped with the web app; see apps/web/licenses-plugin.ts.
node "$root/apps/web/rust-licenses.ts" >"$out_dir/licenses.txt"
# Lets check-wasm-size.sh refuse to measure a debug build.
echo "$profile" >"$out_dir/profile"

echo "Generated bindings in apps/web/generated/wasm ($profile)."
