#!/usr/bin/env python3
"""Phase 1.1 Orchestrator: Isolated-Process Comprehensive Benchmark (`UICraft` vs `gpui-ce 0.3.0`)."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target" / "release" / "bench_vs_gpui"
RESULTS_DIR = ROOT / "results"
OUT_JSON = RESULTS_DIR / "phase1_1_gpui.json"

RADV_ICD = "/usr/share/vulkan/icd.d/radeon_icd.json"
NVIDIA_ICD = "/usr/share/vulkan/icd.d/nvidia_icd.json"


def run_cmd(cmd: list[str], env: dict[str, str] | None = None) -> str:
    merged = os.environ.copy()
    if env:
        merged.update(env)
    proc = subprocess.run(cmd, cwd=ROOT, env=merged, capture_output=True, text=True, check=True)
    return proc.stdout


def measure_footprint() -> dict:
    footprint: dict[str, dict] = {}
    subprocess.run(["cargo", "build", "--release", "--bins", "--quiet"], cwd=ROOT, check=True)

    for pkg in ["bench-ui-core", "bench-ui-lab", "bench-gpui"]:
        tree = run_cmd(["cargo", "tree", "-p", pkg, "--prefix", "none", "--edges", "normal"])
        crates = sorted({line.split()[0] for line in tree.splitlines() if line.strip()})
        raw_path = ROOT / "target" / "release" / pkg
        raw_bytes = raw_path.stat().st_size
        tmp = Path(f"/tmp/{pkg}_phase11_strip")
        tmp.write_bytes(raw_path.read_bytes())
        subprocess.run(["strip", str(tmp)], check=False)
        stripped_bytes = tmp.stat().st_size
        tmp.unlink(missing_ok=True)

        # Incremental rebuild time
        main_rs = ROOT / pkg / "src" / "main.rs"
        main_rs.touch()
        t0 = time.perf_counter()
        subprocess.run(["cargo", "build", "--release", "--bin", pkg, "--quiet"], cwd=ROOT, check=True)
        inc_ms = (time.perf_counter() - t0) * 1000.0

        footprint[pkg] = {
            "unique_crates": len(crates),
            "raw_bytes": raw_bytes,
            "stripped_bytes": stripped_bytes,
            "incremental_rebuild_ms": round(inc_ms, 1),
        }

    # Cold-start TTFF + Peak RSS via os.wait4 (5 runs median)
    cold_cases = [
        ("uicraft-core", [str(ROOT / "target" / "release" / "bench-ui-core")], None),
        ("uicraft-cpu", [str(ROOT / "target" / "release" / "bench-ui-lab"), "--software-only"], None),
        (
            "uicraft-gpu-radv",
            [str(ROOT / "target" / "release" / "bench-ui-lab")],
            {"VK_DRIVER_FILES": RADV_ICD} if Path(RADV_ICD).exists() else None,
        ),
        ("gpui-testapp", [str(ROOT / "target" / "release" / "bench-gpui")], None),
    ]
    if Path(NVIDIA_ICD).exists():
        cold_cases.append(
            (
                "uicraft-gpu-rtx",
                [str(ROOT / "target" / "release" / "bench-ui-lab")],
                {"VK_DRIVER_FILES": NVIDIA_ICD},
            )
        )

    cold_start: dict[str, dict] = {}
    for name, cmd, env in cold_cases:
        times_ms = []
        rss_mb_vals = []
        merged = os.environ.copy()
        if env:
            merged.update(env)
        for _ in range(3):
            t0 = time.perf_counter()
            p = subprocess.Popen(cmd, cwd=ROOT, env=merged, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            _, status, ru = os.wait4(p.pid, 0)
            elapsed = (time.perf_counter() - t0) * 1000.0
            if os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0:
                times_ms.append(elapsed)
                rss_mb_vals.append(ru.ru_maxrss / 1024.0)
        if times_ms:
            times_ms.sort()
            rss_mb_vals.sort()
            cold_start[name] = {
                "cold_start_median_ms": round(times_ms[len(times_ms) // 2], 2),
                "peak_rss_mb": round(rss_mb_vals[len(rss_mb_vals) // 2], 2),
            }

    return {"packages": footprint, "cold_start": cold_start}


def main() -> int:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    print("Building bench_vs_gpui (--release)...")
    subprocess.run(["cargo", "build", "--release", "--bin", "bench_vs_gpui"], cwd=ROOT, check=True)

    print("Measuring B1 footprint & cold-start...")
    b1 = measure_footprint()

    gpu_env = {"VK_DRIVER_FILES": RADV_ICD} if Path(RADV_ICD).exists() else None

    jobs: list[tuple[str, str, int, dict[str, str] | None, str]] = [
        # B2
        ("uicraft-cpu", "b2_input_100", 80, None, "uicraft-core"),
        ("uicraft-cpu", "b2_chord_100", 80, None, "uicraft-core"),
        ("gpui", "b2_input_100", 30, None, "gpui"),
        ("gpui", "b2_chord_100", 30, None, "gpui"),
        # B3 Full Redraw (500 & 2,000)
        ("uicraft-cpu", "b3_full_500", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b3_full_500", 40, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b3_full_500", 40, None, "gpui"),
        ("uicraft-cpu", "b3_full_2000", 25, None, "uicraft-cpu"),
        ("uicraft-gpu", "b3_full_2000", 25, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b3_full_2000", 25, None, "gpui"),
        # B4 Partial Single-Widget Update (500 / 2,000 / 5,000)
        ("uicraft-cpu", "b4_partial_500", 60, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_500", 60, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b4_partial_500_naive", 30, None, "gpui-naive"),
        ("gpui", "b4_partial_500_retained", 60, None, "gpui-retained"),
        ("uicraft-cpu", "b4_partial_2000", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_2000", 40, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b4_partial_2000_naive", 20, None, "gpui-naive"),
        ("gpui", "b4_partial_2000_retained", 40, None, "gpui-retained"),
        ("uicraft-cpu", "b4_partial_5000", 30, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_5000", 30, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b4_partial_5000_naive", 12, None, "gpui-naive"),
        ("gpui", "b4_partial_5000_retained", 30, None, "gpui-retained"),
        # B5 100k x 8 Virtual Table Scroll
        ("uicraft-cpu", "b5_vtable_100k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b5_vtable_100k", 50, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b5_vtable_100k", 50, None, "gpui"),
        # B6 10k Variable-Height List
        ("uicraft-cpu", "b6_varlist_10k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b6_varlist_10k", 50, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b6_varlist_10k", 50, None, "gpui"),
        # B7 100k-Line Code Editor
        ("uicraft-cpu", "b7_editor_100k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b7_editor_100k", 50, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b7_editor_100k_div", 50, None, "gpui-div"),
        ("gpui", "b7_editor_100k_canvas", 50, None, "gpui-canvas"),
        # B8 AccessKit + AI-Agent
        ("uicraft-cpu", "b8_a11y_100", 60, None, "uicraft-a11y"),
        ("gpui", "b8_a11y_100", 60, None, "gpui-a11y"),
        ("uicraft-cpu", "b8_a11y_500", 40, None, "uicraft-a11y"),
        ("gpui", "b8_a11y_500", 40, None, "gpui-a11y"),
        # B9 100 Springs + 500 Tree Churn
        ("uicraft-cpu", "b9_springs_100", 60, None, "uicraft-cpu"),
        ("uicraft-gpu", "b9_springs_100", 60, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b9_springs_100", 60, None, "gpui"),
        ("uicraft-cpu", "b9_churn_500", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b9_churn_500", 40, gpu_env, "uicraft-gpu-radv"),
        ("gpui", "b9_churn_500", 40, None, "gpui"),
    ]

    records: list[dict] = []
    for target, scenario, samples, env, label in jobs:
        print(f"  Running {label:<18} :: {scenario:<28} (n={samples})...", flush=True)
        stdout = run_cmd([str(BIN), target, scenario, str(samples)], env=env)
        for line in stdout.splitlines():
            line = line.strip()
            if not line.startswith("{"):
                continue
            rec = json.loads(line)
            if target == "uicraft-gpu" and gpu_env:
                rec["framework"] = "uicraft-gpu-radv"
            records.append(rec)
            print(
                f"    -> {rec['framework']:<22} {rec['scenario']:<26} "
                f"med={rec['median_us']:8.1f} us | p95={rec['p95_us']:8.1f} us | "
                f"allocs={rec['allocs_per_iter']:7.1f} | RSS={rec['peak_rss_mb']:6.2f} MB",
                flush=True,
            )

    payload = {
        "meta": {
            "rustc": run_cmd(["rustc", "--version"]).strip(),
            "kernel": run_cmd(["uname", "-srm"]).strip(),
            "viewport": "1280x720",
            "gpui_version": "gpui-ce 0.3.0",
            "uicraft_version": "0.1.0",
        },
        "b1_footprint": b1,
        "records": records,
    }
    OUT_JSON.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} benchmark records to {OUT_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
