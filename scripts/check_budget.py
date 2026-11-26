#!/usr/bin/env python3
"""Enforce UICraft architectural dependency budgets, SKILL.md size, API boundaries, and CLI binary size."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def run_json(cmd: list[str]) -> dict:
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True)
    return json.loads(proc.stdout)


def main() -> int:
    budget = json.loads((ROOT / "size-budget.json").read_text(encoding="utf-8"))
    failures: list[str] = []

    # 1. Crate runtime dependency budgets
    meta = run_json(["cargo", "metadata", "--no-deps", "--format-version", "1"])
    pkgs = {p["name"]: p for p in meta["packages"]}

    print("=== Crate Runtime Dependency Budgets ===")
    for crate_name, spec in budget["crate_runtime_deps"].items():
        pkg = pkgs.get(crate_name)
        if pkg is None:
            failures.append(f"Missing workspace crate `{crate_name}`")
            continue
        runtime_deps = sorted(
            d["name"] for d in pkg["dependencies"] if d.get("kind") is None
        )
        max_deps = spec["max"]
        allowed = set(spec["allowed"])
        unexpected = [d for d in runtime_deps if d not in allowed]
        ok = len(runtime_deps) <= max_deps and not unexpected
        status = "PASS" if ok else "FAIL"
        print(f"  [{status}] {crate_name:<20} runtime_deps={len(runtime_deps)}/{max_deps} ({runtime_deps})")
        if len(runtime_deps) > max_deps:
            failures.append(
                f"{crate_name}: has {len(runtime_deps)} runtime deps (max {max_deps}): {runtime_deps}"
            )
        if unexpected:
            failures.append(
                f"{crate_name}: unexpected runtime deps {unexpected} (allowed: {sorted(allowed)})"
            )

    # 2. Agent SKILL.md size & mirror sync budget
    print("\n=== Agent SKILL.md Budget ===")
    skill_spec = budget["skill_md"]
    contents: list[str] = []
    for rel in skill_spec["paths"]:
        p = ROOT / rel
        if not p.is_file():
            failures.append(f"Missing skill file `{rel}`")
            continue
        text = p.read_text(encoding="utf-8")
        contents.append(text)
        words = len(text.split())
        nbytes = len(text.encode("utf-8"))
        ok = words <= skill_spec["max_words"] and nbytes <= skill_spec["max_bytes"]
        status = "PASS" if ok else "FAIL"
        print(
            f"  [{status}] {rel:<34} {words}/{skill_spec['max_words']} words, {nbytes}/{skill_spec['max_bytes']} bytes"
        )
        if words > skill_spec["max_words"]:
            failures.append(f"{rel}: {words} words exceeds max_words {skill_spec['max_words']}")
        if nbytes > skill_spec["max_bytes"]:
            failures.append(f"{rel}: {nbytes} bytes exceeds max_bytes {skill_spec['max_bytes']}")

    if skill_spec.get("require_identical") and len(contents) >= 2:
        if any(c != contents[0] for c in contents[1:]):
            failures.append("SKILL.md copies are out of sync between docs/SKILL.md and .agents/skills/uicraft/SKILL.md")
        else:
            print("  [PASS] All SKILL.md mirrors are byte-for-byte identical")

    # 3. Public API leakage guards
    print("\n=== Public API Boundary Guards ===")
    for rule in budget["public_api_guards"]["forbid_patterns"]:
        rel = rule["file"]
        text = (ROOT / rel).read_text(encoding="utf-8")
        found = rule["pattern"] in text
        status = "FAIL" if found else "PASS"
        print(f"  [{status}] {rel} forbids `{rule['pattern']}`")
        if found:
            failures.append(f"{rel}: forbidden pattern `{rule['pattern']}` found ({rule['reason']})")

    # 4. Spec traceability headers (`//! Spec: ...`) across all behaviors & primitives
    spec_cfg = budget.get("spec_headers")
    if spec_cfg:
        print("\n=== Spec Header Traceability ===")
        prefix = spec_cfg["prefix"]
        excluded = set(spec_cfg.get("exclude", []))
        checked = 0
        missing_spec: list[str] = []
        for rel_dir in spec_cfg["dirs"]:
            dir_path = ROOT / rel_dir
            for rs_file in sorted(dir_path.glob("*.rs")):
                if rs_file.name in excluded:
                    continue
                checked += 1
                head_lines = rs_file.read_text(encoding="utf-8").splitlines()[:20]
                has_spec = any(
                    line.startswith(prefix) and len(line[len(prefix) :].strip()) >= 3
                    for line in head_lines
                )
                if not has_spec:
                    missing_spec.append(str(rs_file.relative_to(ROOT)))
        if missing_spec:
            for rel in missing_spec:
                print(f"  [FAIL] {rel} missing `{prefix} <Primary Spec>` header")
                failures.append(f"{rel}: missing `{prefix} <Primary Spec>` header in top 20 lines")
        else:
            print(f"  [PASS] All {checked}/{checked} behavior & primitive modules declare `{prefix}`")

    # 5. Release binary size check for zero-dep uicraft-cli
    if "--check-cli-binary" in sys.argv:
        print("\n=== Release CLI Binary Size Budget ===")
        subprocess.run(
            ["cargo", "build", "--release", "-p", "uicraft-cli"],
            cwd=ROOT,
            check=True,
        )
        exe = "uicraft.exe" if os.name == "nt" else "uicraft"
        bin_path = ROOT / "target" / "release" / exe
        size = bin_path.stat().st_size
        limit = budget["binary_size_bytes"]["uicraft_cli_release_max"]
        ok = size <= limit
        status = "PASS" if ok else "FAIL"
        print(f"  [{status}] {bin_path.name}: {size:,} / {limit:,} bytes ({size / 1024:.1f} KiB)")
        if not ok:
            failures.append(f"{bin_path.name}: {size} bytes exceeds budget {limit} bytes")

    if failures:
        print("\nBudget check FAILED:", file=sys.stderr)
        for msg in failures:
            print(f"  - {msg}", file=sys.stderr)
        return 1

    print("\nAll UICraft budgets and invariants PASSED.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
