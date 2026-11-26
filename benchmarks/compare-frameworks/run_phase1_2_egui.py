#!/usr/bin/env python3
"""Phase 1.2 Orchestrator: Isolated-Process Comprehensive Benchmark (`egui 0.37.0` vs `UICraft`)."""

from __future__ import annotations

import json
import os
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target" / "release" / "bench_vs_egui"
RESULTS_DIR = ROOT / "results"
OUT_JSON = RESULTS_DIR / "phase1_2_egui.json"


def run_cmd(cmd: list[str]) -> str:
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True)
    return proc.stdout


def measure_egui_footprint() -> dict:
    subprocess.run(["cargo", "build", "--release", "--bin", "bench-egui", "--quiet"], cwd=ROOT, check=True)
    tree = run_cmd(["cargo", "tree", "-p", "bench-egui", "--prefix", "none", "--edges", "normal"])
    crates = sorted({line.split()[0] for line in tree.splitlines() if line.strip()})
    raw_path = ROOT / "target" / "release" / "bench-egui"
    raw_bytes = raw_path.stat().st_size
    tmp = Path("/tmp/bench-egui_phase12_strip")
    tmp.write_bytes(raw_path.read_bytes())
    subprocess.run(["strip", str(tmp)], check=False)
    stripped_bytes = tmp.stat().st_size
    tmp.unlink(missing_ok=True)

    main_rs = ROOT / "bench-egui" / "src" / "main.rs"
    main_rs.touch()
    t0 = time.perf_counter()
    subprocess.run(["cargo", "build", "--release", "--bin", "bench-egui", "--quiet"], cwd=ROOT, check=True)
    inc_ms = (time.perf_counter() - t0) * 1000.0

    times_ms = []
    rss_vals = []
    for _ in range(3):
        t0 = time.perf_counter()
        p = subprocess.Popen([str(raw_path)], cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        _, status, ru = os.wait4(p.pid, 0)
        elapsed = (time.perf_counter() - t0) * 1000.0
        if os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0:
            times_ms.append(elapsed)
            rss_vals.append(ru.ru_maxrss / 1024.0)
    times_ms.sort()
    rss_vals.sort()
    return {
        "unique_crates": len(crates),
        "raw_bytes": raw_bytes,
        "stripped_bytes": stripped_bytes,
        "incremental_rebuild_ms": round(inc_ms, 1),
        "cold_start_median_ms": round(times_ms[len(times_ms) // 2], 2),
        "cold_peak_rss_mb": round(rss_vals[len(rss_vals) // 2], 2),
    }


def main() -> int:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    print("Building bench_vs_egui (--release)...")
    subprocess.run(["cargo", "build", "--release", "--bin", "bench_vs_egui"], cwd=ROOT, check=True)

    print("Measuring B1 egui footprint & cold-start...")
    b1 = measure_egui_footprint()

    jobs: list[tuple[str, int]] = [
        ("b2_input_100", 40),
        ("b2_shortcut_100", 60),
        ("b3_full_500", 50),
        ("b3_full_2000", 30),
        ("b4_partial_500", 60),
        ("b4_partial_2000", 30),
        ("b4_partial_5000", 20),
        ("b5_vtable_100k", 60),
        ("b6_varlist_10k", 60),
        ("b7_editor_100k", 60),
        ("b7_textedit_1k", 20),
        ("b8_a11y_100", 60),
        ("b8_a11y_500", 40),
        ("b9_springs_100", 60),
        ("b9_churn_500", 50),
    ]

    records: list[dict] = []
    for scenario, samples in jobs:
        print(f"  Running egui :: {scenario:<24} (n={samples})...", flush=True)
        stdout = run_cmd([str(BIN), scenario, str(samples)])
        for line in stdout.splitlines():
            line = line.strip()
            if not line.startswith("{"):
                continue
            rec = json.loads(line)
            records.append(rec)
            print(
                f"    -> {rec['framework']:<18} {rec['scenario']:<26} "
                f"med={rec['median_us']:8.1f} us | p95={rec['p95_us']:8.1f} us | "
                f"allocs={rec['allocs_per_iter']:7.1f} | RSS={rec['peak_rss_mb']:6.2f} MB",
                flush=True,
            )

    payload = {
        "meta": {
            "rustc": run_cmd(["rustc", "--version"]).strip(),
            "kernel": run_cmd(["uname", "-srm"]).strip(),
            "viewport": "1280x720",
            "egui_version": "egui 0.37.0 (epaint 0.37.0: harfrust + skrifa + vello_cpu)",
            "uicraft_baseline_file": "results/phase1_1_gpui.json",
        },
        "b1_egui_footprint": b1,
        "records": records,
    }
    OUT_JSON.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} egui benchmark records to {OUT_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
