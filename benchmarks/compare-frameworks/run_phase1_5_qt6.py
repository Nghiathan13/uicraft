#!/usr/bin/env python3
"""Phase 1.5 Orchestrator: Isolated-Process Qt 6.12.1 (Qt Widgets CPU + Qt Quick Vulkan GPU) Benchmark Suite."""

import glob
import json
import os
import platform
import shlex
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
QT_DIR = ROOT / "bench-qt6"
BUILD_DIR = QT_DIR / "build"
BUILD_DIR.mkdir(parents=True, exist_ok=True)
RESULTS_DIR = ROOT / "results"
RESULTS_DIR.mkdir(exist_ok=True)

RADV_ICD = "/usr/share/vulkan/icd.d/radeon_icd.json"
BIN_WIDGETS = BUILD_DIR / "bench_qt6_widgets"
BIN_QUICK = BUILD_DIR / "bench_qt6_quick"


def run_cmd(cmd, env=None, cwd=ROOT):
    return subprocess.run(cmd, cwd=cwd, env=env, text=True, capture_output=True, check=True)


def pkg_flags(pkgs):
    cflags = shlex.split(run_cmd(["pkg-config", "--cflags"] + pkgs).stdout)
    libs = shlex.split(run_cmd(["pkg-config", "--libs"] + pkgs).stdout)
    return cflags, libs


def build_qt6():
    # Detect private QtGui rhi include dir (for QRhi offscreen GPU texture)
    rhi_dirs = sorted(glob.glob("/usr/include/qt6/QtGui/*/QtGui"))
    extra_rhi_inc = []
    if rhi_dirs:
        extra_rhi_inc = [f"-I{Path(rhi_dirs[-1]).parent}", f"-I{rhi_dirs[-1]}"]

    # 1. Build Qt 6 Widgets binary
    w_cflags, w_libs = pkg_flags(["Qt6Core", "Qt6Gui", "Qt6Widgets"])
    t0 = time.perf_counter()
    run_cmd(
        ["g++", "-O3", "-std=c++20", "-DNDEBUG", "-fPIC", str(QT_DIR / "bench_qt6_widgets.cpp"),
         "-o", str(BIN_WIDGETS)]
        + w_cflags
        + w_libs
    )
    w_build_ms = round((time.perf_counter() - t0) * 1000.0, 1)

    # 2. Run moc + build Qt 6 Quick Vulkan binary
    moc_out = BUILD_DIR / "bench_qt6_quick.moc"
    run_cmd(["/usr/lib/qt6/moc", str(QT_DIR / "bench_qt6_quick.cpp"), "-o", str(moc_out)])
    q_cflags, q_libs = pkg_flags(["Qt6Core", "Qt6Gui", "Qt6Qml", "Qt6Quick"])
    t1 = time.perf_counter()
    run_cmd(
        ["g++", "-O3", "-std=c++20", "-DNDEBUG", "-fPIC", f"-I{BUILD_DIR}",
         str(QT_DIR / "bench_qt6_quick.cpp"), "-o", str(BIN_QUICK)]
        + extra_rhi_inc
        + q_cflags
        + q_libs
    )
    q_build_ms = round((time.perf_counter() - t1) * 1000.0, 1)
    return w_build_ms, q_build_ms


def binary_and_qt_so_sizes(bin_path: Path):
    raw = bin_path.stat().st_size
    tmp = bin_path.with_suffix(".stripped_tmp")
    shutil.copy2(bin_path, tmp)
    subprocess.run(["strip", str(tmp)], check=True)
    stripped = tmp.stat().st_size
    tmp.unlink()

    # Sum size of required libQt6*.so shared libraries reported by ldd (transparent dynamic-link footprint)
    ldd_out = run_cmd(["ldd", str(bin_path)]).stdout
    qt_so_bytes = 0
    qt_so_count = 0
    seen = set()
    for line in ldd_out.splitlines():
        if "libQt6" in line and "=>" in line:
            parts = line.split("=>", 1)[1].strip().split()
            if parts and os.path.exists(parts[0]):
                real = os.path.realpath(parts[0])
                if real not in seen:
                    seen.add(real)
                    qt_so_bytes += os.path.getsize(real)
                    qt_so_count += 1
    return raw, stripped, qt_so_count, qt_so_bytes


def measure_cold_start(bin_path: Path, env, runs=5):
    times_ms = []
    rss_mb = []
    for _ in range(runs):
        t0 = time.perf_counter()
        p = subprocess.run([str(bin_path), "smoke"], cwd=ROOT, env=env, text=True, capture_output=True, check=True)
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        times_ms.append(elapsed_ms)
        info = json.loads(p.stdout.strip().splitlines()[-1])
        rss_mb.append(float(info["peak_rss_mb"]))
    return round(statistics.median(times_ms), 2), round(statistics.median(rss_mb), 2)


def run_isolated(bin_path: Path, scenario, samples, env):
    p = run_cmd([str(bin_path), scenario, str(samples)], env=env)
    recs = []
    for line in p.stdout.splitlines():
        line = line.strip()
        if line.startswith("{"):
            recs.append(json.loads(line))
    return recs


def main():
    print("Building Qt 6.12.1 Widgets & Quick (Vulkan QRhi) C++20 benchmarks...", flush=True)
    w_build_ms, q_build_ms = build_qt6()

    base_env = {**os.environ, "QT_QPA_PLATFORM": "offscreen"}
    # QQuickRenderControl renders offscreen to QRhiTexture without showing any window,
    # using Wayland/EGL OpenGL context on the AMD Radeon GPU.
    gpu_env = {**os.environ, "QT_QPA_PLATFORM": "wayland"}

    print("Measuring B1 Qt 6.12.1 footprint (binary + required libQt6*.so + cold start)...", flush=True)
    w_raw, w_strip, w_so_n, w_so_bytes = binary_and_qt_so_sizes(BIN_WIDGETS)
    w_cold_ms, w_rss_mb = measure_cold_start(BIN_WIDGETS, base_env)

    q_raw, q_strip, q_so_n, q_so_bytes = binary_and_qt_so_sizes(BIN_QUICK)
    q_smoke = json.loads(run_cmd([str(BIN_QUICK), "smoke"], env=gpu_env).stdout.strip().splitlines()[-1])
    q_cold_ms, q_rss_mb = measure_cold_start(BIN_QUICK, gpu_env)

    b1 = {
        "qt6_widgets_cpu": {
            "raw_bytes": w_raw,
            "stripped_bytes": w_strip,
            "qt_shared_libs_count": w_so_n,
            "qt_shared_libs_bytes": w_so_bytes,
            "compile_ms": w_build_ms,
            "cold_start_median_ms": w_cold_ms,
            "cold_peak_rss_mb": w_rss_mb,
        },
        "qt6_quick_gpu": {
            "raw_bytes": q_raw,
            "stripped_bytes": q_strip,
            "qt_shared_libs_count": q_so_n,
            "qt_shared_libs_bytes": q_so_bytes,
            "compile_ms": q_build_ms,
            "cold_start_median_ms": q_cold_ms,
            "cold_peak_rss_mb": q_rss_mb,
            "rhi_backend": q_smoke.get("rhi_backend", ""),
            "gpu_device": q_smoke.get("gpu_device", ""),
        },
    }

    jobs = [
        (BIN_WIDGETS, "widgets", "b2_input_100", 50, base_env),
        (BIN_WIDGETS, "widgets", "b3_full_500", 30, base_env),
        (BIN_QUICK,   "quick",   "b3_full_500", 30, gpu_env),
        (BIN_WIDGETS, "widgets", "b3_full_2000", 20, base_env),
        (BIN_QUICK,   "quick",   "b3_full_2000", 20, gpu_env),
        (BIN_WIDGETS, "widgets", "b4_partial_500", 60, base_env),
        (BIN_QUICK,   "quick",   "b4_partial_500", 50, gpu_env),
        (BIN_WIDGETS, "widgets", "b4_partial_2000", 50, base_env),
        (BIN_QUICK,   "quick",   "b4_partial_2000", 40, gpu_env),
        (BIN_WIDGETS, "widgets", "b4_partial_5000", 40, base_env),
        (BIN_QUICK,   "quick",   "b4_partial_5000", 30, gpu_env),
        (BIN_WIDGETS, "widgets", "b5_vtable_100k", 40, base_env),
        (BIN_QUICK,   "quick",   "b5_vtable_100k", 40, gpu_env),
        (BIN_WIDGETS, "widgets", "b6_varlist_10k", 40, base_env),
        (BIN_QUICK,   "quick",   "b6_varlist_10k", 40, gpu_env),
        (BIN_WIDGETS, "widgets", "b7_editor_100k", 40, base_env),
        (BIN_QUICK,   "quick",   "b7_editor_100k", 40, gpu_env),
        (BIN_WIDGETS, "widgets", "b8_a11y_100", 60, base_env),
        (BIN_WIDGETS, "widgets", "b8_a11y_500", 40, base_env),
        (BIN_WIDGETS, "widgets", "b9_springs_100", 50, base_env),
        (BIN_QUICK,   "quick",   "b9_springs_100", 50, gpu_env),
        (BIN_WIDGETS, "widgets", "b9_churn_500", 30, base_env),
        (BIN_QUICK,   "quick",   "b9_churn_500", 30, gpu_env),
    ]

    records = []
    for bin_path, label, scenario, samples, env in jobs:
        print(f"  Running qt6-{label:<7} :: {scenario:<20} (n={samples})...", flush=True)
        recs = run_isolated(bin_path, scenario, samples, env)
        for r in recs:
            print(
                f"    -> {r['framework']:<18} {r['scenario']:<24} med={r['median_us']:8.1f} us"
                f" | p95={r['p95_us']:8.1f} us | allocs={r['allocs_per_iter']:7.1f}"
                f" | RSS={r['peak_rss_mb']:6.2f} MB",
                flush=True,
            )
        records.extend(recs)

    qmake_ver = run_cmd(["qmake6", "--version"]).stdout.strip().replace("\n", " | ")
    gxx_ver = run_cmd(["g++", "--version"]).stdout.splitlines()[0].strip()
    out = {
        "meta": {
            "gxx": gxx_ver,
            "qt_version": qmake_ver,
            "kernel": f"{platform.system()} {platform.release()} {platform.machine()}",
            "viewport": "1280x720",
            "uicraft_baseline_file": "results/phase1_1_gpui.json",
        },
        "b1_qt6_footprint": b1,
        "records": records,
    }
    out_path = RESULTS_DIR / "phase1_5_qt6.json"
    out_path.write_text(json.dumps(out, indent=2), encoding="utf-8")
    print(f"\nSaved {len(records)} Qt 6 benchmark records to {out_path}", flush=True)


if __name__ == "__main__":
    sys.exit(main())
