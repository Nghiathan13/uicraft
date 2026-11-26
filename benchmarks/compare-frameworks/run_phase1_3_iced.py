#!/usr/bin/env python3
"""Phase 1.3 Orchestrator: Isolated-Process Apples-to-Apples Benchmark (`iced 0.14.0` CPU & GPU vs `UICraft`)."""

from __future__ import annotations

import json
import os
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target" / "release" / "bench-iced"
RESULTS_DIR = ROOT / "results"
OUT_JSON = RESULTS_DIR / "phase1_3_iced.json"
RADV_ICD = "/usr/share/vulkan/icd.d/radeon_icd.json"


def run_cmd(cmd: list[str], env: dict[str, str] | None = None) -> str:
    merged = os.environ.copy()
    if env:
        merged.update(env)
    proc = subprocess.run(cmd, cwd=ROOT, env=merged, capture_output=True, text=True, check=True)
    return proc.stdout


def measure_footprint() -> dict:
    # 1. Software-only (no wgpu)
    subprocess.run(
        ["cargo", "build", "--release", "-p", "bench-iced", "--no-default-features", "--quiet"],
        cwd=ROOT,
        check=True,
    )
    sw_tree = run_cmd(
        ["cargo", "tree", "-p", "bench-iced", "--no-default-features", "--prefix", "none", "--edges", "normal"]
    )
    sw_crates = len({line.split()[0] for line in sw_tree.splitlines() if line.strip()})
    sw_raw = BIN.stat().st_size
    tmp = Path("/tmp/bench-iced-sw-strip")
    tmp.write_bytes(BIN.read_bytes())
    subprocess.run(["strip", str(tmp)], check=False)
    sw_stripped = tmp.stat().st_size
    tmp.unlink(missing_ok=True)

    # Cold start CPU
    sw_times, sw_rss = [], []
    for _ in range(3):
        t0 = time.perf_counter()
        p = subprocess.Popen([str(BIN), "cpu", "smoke"], cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        _, status, ru = os.wait4(p.pid, 0)
        el = (time.perf_counter() - t0) * 1000.0
        if os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0:
            sw_times.append(el)
            sw_rss.append(ru.ru_maxrss / 1024.0)
    sw_times.sort()
    sw_rss.sort()

    # 2. Full (wgpu + tiny-skia)
    subprocess.run(["cargo", "build", "--release", "-p", "bench-iced", "--quiet"], cwd=ROOT, check=True)
    gpu_tree = run_cmd(["cargo", "tree", "-p", "bench-iced", "--prefix", "none", "--edges", "normal"])
    gpu_crates = len({line.split()[0] for line in gpu_tree.splitlines() if line.strip()})
    gpu_raw = BIN.stat().st_size
    tmp = Path("/tmp/bench-iced-gpu-strip")
    tmp.write_bytes(BIN.read_bytes())
    subprocess.run(["strip", str(tmp)], check=False)
    gpu_stripped = tmp.stat().st_size
    tmp.unlink(missing_ok=True)

    # Incremental rebuild time
    (ROOT / "bench-iced" / "src" / "main.rs").touch()
    t0 = time.perf_counter()
    subprocess.run(["cargo", "build", "--release", "-p", "bench-iced", "--quiet"], cwd=ROOT, check=True)
    inc_ms = (time.perf_counter() - t0) * 1000.0

    # Cold start GPU (RADV)
    gpu_env = os.environ.copy()
    if Path(RADV_ICD).exists():
        gpu_env["VK_DRIVER_FILES"] = RADV_ICD
    gpu_times, gpu_rss = [], []
    for _ in range(3):
        t0 = time.perf_counter()
        p = subprocess.Popen([str(BIN), "gpu", "smoke"], cwd=ROOT, env=gpu_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        _, status, ru = os.wait4(p.pid, 0)
        el = (time.perf_counter() - t0) * 1000.0
        if os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0:
            gpu_times.append(el)
            gpu_rss.append(ru.ru_maxrss / 1024.0)
    gpu_times.sort()
    gpu_rss.sort()

    return {
        "iced_cpu_only": {
            "unique_crates": sw_crates,
            "raw_bytes": sw_raw,
            "stripped_bytes": sw_stripped,
            "cold_start_median_ms": round(sw_times[len(sw_times) // 2], 2),
            "cold_peak_rss_mb": round(sw_rss[len(sw_rss) // 2], 2),
        },
        "iced_gpu_full": {
            "unique_crates": gpu_crates,
            "raw_bytes": gpu_raw,
            "stripped_bytes": gpu_stripped,
            "incremental_rebuild_ms": round(inc_ms, 1),
            "cold_start_median_ms": round(gpu_times[len(gpu_times) // 2], 2),
            "cold_peak_rss_mb": round(gpu_rss[len(gpu_rss) // 2], 2),
        },
    }


def main() -> int:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    print("Measuring B1 iced 0.14 footprint (software-only + full GPU)...")
    b1 = measure_footprint()

    gpu_env = {"VK_DRIVER_FILES": RADV_ICD} if Path(RADV_ICD).exists() else None

    jobs: list[tuple[str, str, int, dict[str, str] | None]] = [
        # B2
        ("cpu", "b2_input_100", 40, None),
        # B3 Full Redraw (500 & 2,000)
        ("cpu", "b3_full_500", 30, None),
        ("gpu", "b3_full_500", 30, gpu_env),
        ("cpu", "b3_full_2000", 20, None),
        ("gpu", "b3_full_2000", 20, gpu_env),
        # B4 Partial Single-Widget Update (500 / 2,000 / 5,000 — naive & lazy!)
        ("cpu", "b4_partial_500_naive", 50, None),
        ("cpu", "b4_partial_500_lazy", 50, None),
        ("gpu", "b4_partial_500_naive", 40, gpu_env),
        ("gpu", "b4_partial_500_lazy", 40, gpu_env),
        ("cpu", "b4_partial_2000_naive", 30, None),
        ("cpu", "b4_partial_2000_lazy", 30, None),
        ("gpu", "b4_partial_2000_naive", 25, gpu_env),
        ("gpu", "b4_partial_2000_lazy", 25, gpu_env),
        ("cpu", "b4_partial_5000_naive", 15, None),
        ("cpu", "b4_partial_5000_lazy", 20, None),
        ("gpu", "b4_partial_5000_lazy", 15, gpu_env),
        # B5 100k x 8 Virtual Table Scroll
        ("cpu", "b5_vtable_100k", 40, None),
        ("gpu", "b5_vtable_100k", 40, gpu_env),
        # B6 10k Variable-Height List
        ("cpu", "b6_varlist_10k", 40, None),
        ("gpu", "b6_varlist_10k", 40, gpu_env),
        # B7 100k Code Editor + text_editor 1k Probe
        ("cpu", "b7_editor_100k", 40, None),
        ("gpu", "b7_editor_100k", 40, gpu_env),
        ("cpu", "b7_text_editor_1k", 20, None),
        # B9 100 Springs + 500 Tree Churn
        ("cpu", "b9_springs_100", 50, None),
        ("gpu", "b9_springs_100", 50, gpu_env),
        ("cpu", "b9_churn_500", 30, None),
        ("gpu", "b9_churn_500", 30, gpu_env),
    ]

    records: list[dict] = []
    for backend, scenario, samples, env in jobs:
        print(f"  Running iced-{backend:<3} :: {scenario:<26} (n={samples})...", flush=True)
        stdout = run_cmd([str(BIN), backend, scenario, str(samples)], env=env)
        for line in stdout.splitlines():
            line = line.strip()
            if not line.startswith("{"):
                continue
            rec = json.loads(line)
            records.append(rec)
            print(
                f"    -> {rec['framework']:<24} {rec['scenario']:<26} "
                f"med={rec['median_us']:8.1f} us | p95={rec['p95_us']:8.1f} us | "
                f"allocs={rec['allocs_per_iter']:7.1f} | RSS={rec['peak_rss_mb']:6.2f} MB",
                flush=True,
            )

    payload = {
        "meta": {
            "rustc": run_cmd(["rustc", "--version"]).strip(),
            "kernel": run_cmd(["uname", "-srm"]).strip(),
            "viewport": "1280x720",
            "iced_version": "iced 0.14.0 (iced_tiny_skia 0.14.1 + iced_wgpu 0.14.0 + cosmic-text 0.15.0)",
            "uicraft_baseline_file": "results/phase1_1_gpui.json",
        },
        "b1_iced_footprint": b1,
        "records": records,
    }
    OUT_JSON.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} iced benchmark records to {OUT_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
