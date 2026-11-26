#!/usr/bin/env python3
"""Phase 1.4 Orchestrator: Isolated-Process Slint 1.19.1 (CPU software + GPU FemtoVG wgpu-30 + A11Y) Benchmark Suite."""

import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RESULTS_DIR = ROOT / "results"
RESULTS_DIR.mkdir(exist_ok=True)

RADV_ICD = "/usr/share/vulkan/icd.d/radeon_icd.json"
BIN = ROOT / "target/release/bench-slint"


def run_cmd(cmd, env=None):
    return subprocess.run(cmd, cwd=ROOT, env=env, text=True, capture_output=True, check=True)


def unique_crates(pkg, extra_args=None):
    cmd = ["cargo", "tree", "-p", pkg, "--prefix", "none"]
    if extra_args:
        cmd.extend(extra_args)
    out = run_cmd(cmd).stdout
    names = set()
    for line in out.splitlines():
        parts = line.strip().split()
        if len(parts) >= 2:
            names.add((parts[0], parts[1]))
    return len(names)


def binary_sizes(path: Path):
    raw = path.stat().st_size
    tmp = path.with_suffix(".stripped_tmp")
    shutil.copy2(path, tmp)
    subprocess.run(["strip", str(tmp)], check=True)
    stripped = tmp.stat().st_size
    tmp.unlink()
    return raw, stripped


def measure_cold_start(backend, env=None, runs=5):
    times_ms = []
    rss_mb = []
    for _ in range(runs):
        t0 = time.perf_counter()
        p = subprocess.run(
            [str(BIN), backend, "smoke"],
            cwd=ROOT,
            env=env,
            text=True,
            capture_output=True,
            check=True,
        )
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        times_ms.append(elapsed_ms)
        info = json.loads(p.stdout.strip().splitlines()[-1])
        rss_mb.append(float(info["peak_rss_mb"]))
    return round(statistics.median(times_ms), 2), round(statistics.median(rss_mb), 2)


def measure_b1_slint():
    # 1. Software-only Slint (MCU/embedded minimal footprint: zero wgpu, zero testing backend)
    run_cmd(["cargo", "build", "--release", "-p", "bench-slint", "--no-default-features"])
    sw_crates = unique_crates("bench-slint", ["--no-default-features"])
    sw_raw, sw_stripped = binary_sizes(BIN)
    sw_cold_ms, sw_rss_mb = measure_cold_start("cpu")

    # 2. Full GPU Slint (FemtoVGWGPURenderer on wgpu-30 + A11Y testing)
    run_cmd(["cargo", "build", "--release", "-p", "bench-slint"])
    gpu_crates = unique_crates("bench-slint")
    gpu_raw, gpu_stripped = binary_sizes(BIN)

    # Incremental rebuild (touch bench-slint/src/main.rs)
    src = ROOT / "bench-slint/src/main.rs"
    src.touch()
    t0 = time.perf_counter()
    run_cmd(["cargo", "build", "--release", "-p", "bench-slint"])
    rebuild_ms = round((time.perf_counter() - t0) * 1000.0, 1)

    radv_env = {**os.environ, "VK_DRIVER_FILES": RADV_ICD}
    gpu_cold_ms, gpu_rss_mb = measure_cold_start("gpu", env=radv_env)

    return {
        "slint_cpu_only": {
            "unique_crates": sw_crates,
            "raw_bytes": sw_raw,
            "stripped_bytes": sw_stripped,
            "cold_start_median_ms": sw_cold_ms,
            "cold_peak_rss_mb": sw_rss_mb,
        },
        "slint_gpu_full": {
            "unique_crates": gpu_crates,
            "raw_bytes": gpu_raw,
            "stripped_bytes": gpu_stripped,
            "incremental_rebuild_ms": rebuild_ms,
            "cold_start_median_ms": gpu_cold_ms,
            "cold_peak_rss_mb": gpu_rss_mb,
        },
    }


def run_isolated(backend, scenario, samples, extra_env=None):
    env = os.environ.copy()
    if extra_env:
        env.update(extra_env)
    p = run_cmd([str(BIN), backend, scenario, str(samples)], env=env)
    recs = []
    for line in p.stdout.splitlines():
        line = line.strip()
        if line.startswith("{"):
            recs.append(json.loads(line))
    return recs


def main():
    print("Measuring B1 Slint 1.19.1 footprint (software-only + full GPU wgpu-30)...", flush=True)
    b1 = measure_b1_slint()

    radv = {"VK_DRIVER_FILES": RADV_ICD}
    jobs = [
        ("cpu", "b2_input_100", 50, None),
        ("cpu", "b3_full_500", 30, None),
        ("gpu", "b3_full_500", 30, radv),
        ("cpu", "b3_full_2000", 20, None),
        ("gpu", "b3_full_2000", 20, radv),
        ("cpu", "b4_partial_500", 60, None),
        ("gpu", "b4_partial_500", 50, radv),
        ("cpu", "b4_partial_2000", 50, None),
        ("gpu", "b4_partial_2000", 40, radv),
        ("cpu", "b4_partial_5000", 40, None),
        ("gpu", "b4_partial_5000", 30, radv),
        ("cpu", "b5_vtable_100k", 40, None),
        ("gpu", "b5_vtable_100k", 40, radv),
        ("cpu", "b6_varlist_10k", 40, None),
        ("gpu", "b6_varlist_10k", 40, radv),
        ("cpu", "b7_editor_100k", 40, None),
        ("gpu", "b7_editor_100k", 40, radv),
        ("cpu", "b7_text_edit_1k", 20, None),
        ("a11y", "b8_a11y_100", 60, None),
        ("a11y", "b8_a11y_500", 40, None),
        ("cpu", "b9_springs_100", 50, None),
        ("gpu", "b9_springs_100", 50, radv),
        ("cpu", "b9_churn_500", 30, None),
        ("gpu", "b9_churn_500", 30, radv),
    ]

    records = []
    for backend, scenario, samples, env in jobs:
        print(f"  Running slint-{backend:<4} :: {scenario:<22} (n={samples})...", flush=True)
        recs = run_isolated(backend, scenario, samples, env)
        for r in recs:
            print(
                f"    -> {r['framework']:<24} {r['scenario']:<24} med={r['median_us']:8.1f} us"
                f" | p95={r['p95_us']:8.1f} us | allocs={r['allocs_per_iter']:7.1f}"
                f" | RSS={r['peak_rss_mb']:6.2f} MB",
                flush=True,
            )
        records.extend(recs)

    rustc_ver = run_cmd(["rustc", "--version"]).stdout.strip()
    out = {
        "meta": {
            "rustc": rustc_ver,
            "kernel": f"{platform.system()} {platform.release()} {platform.machine()}",
            "viewport": "1280x720",
            "slint_version": "slint 1.19.1 (SoftwareRenderer ReusedBuffer + FemtoVGWGPURenderer wgpu-30 + parley/skrifa)",
            "uicraft_baseline_file": "results/phase1_1_gpui.json",
        },
        "b1_slint_footprint": b1,
        "records": records,
    }
    out_path = RESULTS_DIR / "phase1_4_slint.json"
    out_path.write_text(json.dumps(out, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} Slint benchmark records to {out_path}", flush=True)


if __name__ == "__main__":
    sys.exit(main())
