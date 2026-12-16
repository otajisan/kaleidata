#!/usr/bin/env bash
# Fail if the release .wasm, gzipped, is over the size budget.
# Run after a release build (pnpm build:wasm). Usage: scripts/check-wasm-size.sh
set -euo pipefail

# Gzipped bytes. The .wasm is fetched before the first file can be read, so
# its size is start-up time (ADR-0001, ADR-0008). Raise the budget only on
# purpose, and say why in the PR (last raised in ADR-0012).
budget=130000

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
wasm="$root/apps/web/generated/wasm/kaleidata_wasm_bg.wasm"
if [[ ! -f "$wasm" ]]; then
  echo "Not found: apps/web/generated/wasm/kaleidata_wasm_bg.wasm. Run pnpm build:wasm first." >&2
  exit 1
fi

# The budget is for release builds; a debug build keeps names and is far larger.
profile="$(cat "$root/apps/web/generated/wasm/profile" 2>/dev/null || true)"
if [[ "$profile" != "release" ]]; then
  echo "apps/web/generated/wasm is not a release build. Run pnpm build:wasm (without --dev) first." >&2
  exit 1
fi

raw="$(wc -c <"$wasm" | tr -d ' ')"
gzipped="$(gzip -9 -n -c "$wasm" | wc -c | tr -d ' ')"
message="kaleidata_wasm_bg.wasm: $raw B, $gzipped B gzipped (budget $budget B)"
echo "$message"
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  echo "$message" >>"$GITHUB_STEP_SUMMARY"
fi

if ((gzipped > budget)); then
  echo "The WASM is over the size budget. Make it smaller, or raise the budget in scripts/check-wasm-size.sh and explain why in the PR." >&2
  exit 1
fi
