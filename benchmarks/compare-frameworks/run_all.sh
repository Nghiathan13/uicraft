#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

echo "============================================================"
echo "1. ENVIRONMENT"
echo "============================================================"
rustc --version
cargo --version
uname -srm
lscpu | grep -E 'Model name|CPU\(s\):' | head -n 2 || true

echo ""
echo "============================================================"
echo "2. DEPENDENCY FOOTPRINT (unique crates per package)"
echo "============================================================"
for pkg in bench-ui-core bench-ui-lab bench-egui bench-gpui; do
    count=$(cargo tree -p "$pkg" --prefix none --edges normal | awk '{print $1}' | sort -u | wc -l)
    a11y=$(cargo tree -p "$pkg" --prefix none --edges normal | grep -i accesskit | head -n 1 || echo "none")
    printf "%-15s : %4s crates | accesskit: %s\n" "$pkg" "$count" "$a11y"
done

echo ""
echo "============================================================"
echo "3. RELEASE BINARY SIZES (raw & stripped)"
echo "============================================================"
cargo build --release --bins --quiet
for bin in bench-ui-core bench-ui-lab bench-egui bench-gpui; do
    raw_bytes=$(stat -c%s "target/release/$bin")
    cp "target/release/$bin" "/tmp/${bin}_stripped"
    strip "/tmp/${bin}_stripped" 2>/dev/null || true
    strip_bytes=$(stat -c%s "/tmp/${bin}_stripped")
    rm -f "/tmp/${bin}_stripped"
    raw_mb=$(awk "BEGIN {printf \"%.2f\", $raw_bytes / 1048576}")
    strip_mb=$(awk "BEGIN {printf \"%.2f\", $strip_bytes / 1048576}")
    printf "%-15s : %7s MB (raw) | %7s MB (stripped)\n" "$bin" "$raw_mb" "$strip_mb"
done

echo ""
echo "============================================================"
echo "4. INCREMENTAL REBUILD TIME (touch main.rs -> cargo build --release)"
echo "============================================================"
for bin in bench-ui-core bench-ui-lab bench-egui bench-gpui; do
    touch "$bin/src/main.rs"
    t0=$(date +%s%N)
    cargo build --release --bin "$bin" --quiet
    t1=$(date +%s%N)
    ms=$(( (t1 - t0) / 1000000 ))
    printf "%-15s : %5d ms\n" "$bin" "$ms"
done

echo ""
echo "============================================================"
echo "4.5 PEAK RAM (ru_maxrss via os.wait4)"
echo "============================================================"
python3 -c '
import os, subprocess
cases = [
    ("bench-ui-core", ["./target/release/bench-ui-core"]),
    ("bench-ui-lab (SW)", ["./target/release/bench-ui-lab", "--software-only"]),
    ("bench-ui-lab (GPU)", ["./target/release/bench-ui-lab"]),
    ("bench-egui (headless)", ["./target/release/bench-egui"]),
    ("bench-gpui (TestCtx)", ["./target/release/bench-gpui"]),
]
for label, cmd in cases:
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    _, _, ru = os.wait4(p.pid, 0)
    kb = ru.ru_maxrss
    print(f"{label:<24}: {kb:8d} KB ({kb/1024:6.2f} MB Peak RSS)")
'

echo ""
echo "============================================================"
echo "5. CRITERION BENCHMARKS (steady-state)"
echo "============================================================"
cargo bench -p bench-suite --bench frameworks
