#!/usr/bin/env bash
# Measures the time and the peak memory of `kaleidata analyze` on synthetic
# CSV files (#100). The files are written to a temporary directory and removed.
#
# Usage: scripts/measure-cli.sh [rows ...]   (default: 100000 1000000)
# KALEIDATA_BIN=<path> measures that binary instead of a fresh release build,
# such as the musl build that the releases ship.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Before changing directory, so that a path relative to the caller works.
if [[ -n "${KALEIDATA_BIN:-}" && "$KALEIDATA_BIN" != /* ]]; then
  KALEIDATA_BIN="$PWD/$KALEIDATA_BIN"
fi
cd "$root"
if (($# == 0)); then
  set -- 100000 1000000
fi
for rows in "$@"; do
  if [[ ! "$rows" =~ ^[1-9][0-9]*$ ]]; then
    echo "Not a number of rows: $rows" >&2
    exit 1
  fi
done

# Peak memory needs the time command of the system, not the shell keyword.
case "$(uname -s)" in
  Darwin) time_args=(-l) ;;
  Linux) time_args=(-f '%e %M') ;;
  *)
    echo "Measuring needs macOS or Linux." >&2
    exit 1
    ;;
esac
if [[ ! -x /usr/bin/time ]]; then
  echo "Not found: /usr/bin/time (on Debian and Ubuntu, install the time package)." >&2
  exit 1
fi

# The release profile is the one that is shipped (opt-level "s", see Cargo.toml).
cargo build --release --locked -p kaleidata-cli --example synth --quiet
synth="$root/target/release/examples/synth"
if [[ -n "${KALEIDATA_BIN:-}" ]]; then
  bin="$KALEIDATA_BIN"
else
  cargo build --release --locked -p kaleidata-cli --quiet
  bin="$root/target/release/kaleidata"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Relative to the repository, so that results can be pasted without a home directory.
echo "binary: ${bin#"$root/"} ($(uname -s) $(uname -m))"
printf '%10s %10s %9s %10s %7s\n' rows 'input MB' seconds 'peak MB' 'peak/in'
for rows in "$@"; do
  "$synth" "$rows" >"$work/data.csv"
  bytes="$(wc -c <"$work/data.csv" | tr -d ' ')"
  if ! /usr/bin/time "${time_args[@]}" "$bin" analyze "$work/data.csv" -o "$work/out.json" 2>"$work/time.txt"; then
    cat "$work/time.txt" >&2
    exit 1
  fi
  if [[ "$(uname -s)" == Darwin ]]; then
    seconds="$(awk '/ real /{print $1; exit}' "$work/time.txt")"
    peak="$(awk '/maximum resident set size/{print $1; exit}' "$work/time.txt")"
  else
    read -r seconds kilobytes <"$work/time.txt"
    peak=$((kilobytes * 1024))
  fi
  awk -v rows="$rows" -v bytes="$bytes" -v seconds="$seconds" -v peak="$peak" 'BEGIN {
    printf "%10d %10.1f %9.2f %10.1f %7.1f\n", rows, bytes / 1e6, seconds, peak / 1e6, peak / bytes
  }'
done
