#!/usr/bin/env python3
"""Phase G5 Orchestrator: Isolated-Process After-Fix Benchmark Suite for UICraft (`results/phase1_after_fix.json`)."""

from __future__ import annotations

import json
import os
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target" / "release" / "bench_vs_gpui"
RESULTS_DIR = ROOT / "results"
OUT_JSON = RESULTS_DIR / "phase1_after_fix.json"
BEFORE_JSON = RESULTS_DIR / "phase1_1_gpui.json"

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
    subprocess.run(
        ["cargo", "build", "--release", "--bin", "bench-ui-core", "--bin", "bench-ui-lab", "--quiet"],
        cwd=ROOT,
        check=True,
    )

    for pkg in ["bench-ui-core", "bench-ui-lab"]:
        tree = run_cmd(["cargo", "tree", "-p", pkg, "--prefix", "none", "--edges", "normal"])
        crates = sorted({line.split()[0] for line in tree.splitlines() if line.strip()})
        raw_path = ROOT / "target" / "release" / pkg
        raw_bytes = raw_path.stat().st_size
        tmp = Path(f"/tmp/{pkg}_after_fix_strip")
        tmp.write_bytes(raw_path.read_bytes())
        subprocess.run(["strip", str(tmp)], check=False)
        stripped_bytes = tmp.stat().st_size
        tmp.unlink(missing_ok=True)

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

    cold_cases = [
        ("uicraft-core", [str(ROOT / "target" / "release" / "bench-ui-core")], None),
        ("uicraft-cpu", [str(ROOT / "target" / "release" / "bench-ui-lab"), "--software-only"], None),
        (
            "uicraft-gpu-radv",
            [str(ROOT / "target" / "release" / "bench-ui-lab")],
            {"VK_DRIVER_FILES": RADV_ICD} if Path(RADV_ICD).exists() else None,
        ),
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
        for _ in range(5):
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
        ("uicraft-cpu", "b2_input_100_into", 80, None, "uicraft-core"),
        ("uicraft-cpu", "b2_chord_100", 80, None, "uicraft-core"),
        # B3 Full Redraw (500 & 2,000)
        ("uicraft-cpu", "b3_full_500", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b3_full_500", 40, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b3_full_2000", 25, None, "uicraft-cpu"),
        ("uicraft-gpu", "b3_full_2000", 25, gpu_env, "uicraft-gpu-radv"),
        # B4 Partial Single-Widget Update (Legacy immediate + New Retained UnstyledTree)
        ("uicraft-cpu", "b4_partial_500", 60, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_500", 60, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b4_partial_500_retained", 60, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_500_retained", 60, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b4_partial_2000", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_2000", 40, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b4_partial_2000_retained", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_2000_retained", 40, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b4_partial_5000", 30, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_5000", 30, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b4_partial_5000_retained", 30, None, "uicraft-cpu"),
        ("uicraft-gpu", "b4_partial_5000_retained", 30, gpu_env, "uicraft-gpu-radv"),
        # B5 100k x 8 Virtual Table Scroll
        ("uicraft-cpu", "b5_vtable_100k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b5_vtable_100k", 50, gpu_env, "uicraft-gpu-radv"),
        # B6 10k Variable-Height List (Legacy + Official VirtualList Fenwick O(log N))
        ("uicraft-cpu", "b6_varlist_10k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b6_varlist_10k", 50, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b6_varlist_10k_virt", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b6_varlist_10k_virt", 50, gpu_env, "uicraft-gpu-radv"),
        # B7 100k-Line Code Editor
        ("uicraft-cpu", "b7_editor_100k", 50, None, "uicraft-cpu"),
        ("uicraft-gpu", "b7_editor_100k", 50, gpu_env, "uicraft-gpu-radv"),
        # B8 AccessKit + AI-Agent
        ("uicraft-cpu", "b8_a11y_100", 60, None, "uicraft-a11y"),
        ("uicraft-cpu", "b8_a11y_500", 40, None, "uicraft-a11y"),
        # B9 100 Springs + 500 Tree Churn
        ("uicraft-cpu", "b9_springs_100", 60, None, "uicraft-cpu"),
        ("uicraft-gpu", "b9_springs_100", 60, gpu_env, "uicraft-gpu-radv"),
        ("uicraft-cpu", "b9_churn_500", 40, None, "uicraft-cpu"),
        ("uicraft-gpu", "b9_churn_500", 40, gpu_env, "uicraft-gpu-radv"),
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
            "uicraft_version": "0.1.0-gapfix-g1-g4",
        },
        "b1_footprint": b1,
        "records": records,
    }
    OUT_JSON.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} after-fix records to {OUT_JSON}")

    if BEFORE_JSON.exists():
        before = json.loads(BEFORE_JSON.read_text(encoding="utf-8"))
        bmap = {(r["framework"], r["scenario"]): r for r in before["records"]}
        print("\n=== BEFORE vs AFTER SUMMARY (Exact Apples-to-Apples) ===")
        for r in records:
            key = (r["framework"], r["scenario"])
            if key in bmap:
                b = bmap[key]
                sp = b["median_us"] / max(r["median_us"], 0.001)
                rss_diff = r["peak_rss_mb"] - b["peak_rss_mb"]
                print(
                    f"  {r['framework']:<18} {r['scenario']:<24} "
                    f"{b['median_us']:8.1f} -> {r['median_us']:8.1f} us ({sp:5.2f}x) | "
                    f"allocs {b['allocs_per_iter']:7.1f} -> {r['allocs_per_iter']:7.1f} | "
                    f"RSS {b['peak_rss_mb']:5.1f} -> {r['peak_rss_mb']:5.1f} MB ({rss_diff:+5.1f})"
                )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
