#!/usr/bin/env python3
"""Verify the frozen baseline metrics recorded in docs/migration/baseline.md.

Usage: python scripts/migration/check_baseline.py [--rev REV] [--json]

Exit code 0 means every metric matches the recorded baseline.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

DEFAULT_REV = "1305dab38b6bef7247ebd3dd4ea36f61e8356468"
REPO = Path(__file__).resolve().parents[2]

EXPECTED = {
    "tracked_files": 67,
    "go_files": 26,
    "go_lines_total": 6502,
    "go_files_no_generated": 25,
    "go_lines_no_generated": 5010,
    "go_files_no_tests": 23,
    "go_lines_no_tests": 4924,
    "frontend_tests": 6,
    "rust_tests": 6,
    "go_tests": 2,
    "tauri_commands": 7,
}


def git(*args: str) -> bytes:
    return subprocess.run(
        ["git", *args], cwd=REPO, check=True, capture_output=True
    ).stdout


def line_count(data: bytes) -> int:
    return data.count(b"\n") + (1 if data and not data.endswith(b"\n") else 0)


def measure(rev: str) -> dict[str, int]:
    names = git("ls-tree", "-r", "--name-only", rev).decode("utf-8").splitlines()
    go = [n for n in names if n.endswith(".go")]
    no_gen = [n for n in go if not n.endswith("internal/msg/replay.pb.go")]
    no_test = [n for n in no_gen if not n.endswith("_test.go")]

    def blob(name: str) -> bytes:
        return git("show", f"{rev}:{name}")

    go_tests = sum(
        len(re.findall(rb"^func Test", blob(n), re.MULTILINE))
        for n in go
        if n.endswith("_test.go")
    )
    rust_names = [n for n in names if n.startswith("src-tauri/src/") and n.endswith(".rs")]
    rust_tests = sum(blob(n).count(b"#[test]") for n in rust_names)
    frontend = blob("frontend/model.test.js")
    frontend_tests = len(
        re.findall(rb"^[ \t]*(?:test|it)\s*\(", frontend, re.MULTILINE)
    )
    tauri_commands = blob("src-tauri/src/main.rs").count(b"#[tauri::command]")

    return {
        "tracked_files": len(names),
        "go_files": len(go),
        "go_lines_total": sum(line_count(blob(n)) for n in go),
        "go_files_no_generated": len(no_gen),
        "go_lines_no_generated": sum(line_count(blob(n)) for n in no_gen),
        "go_files_no_tests": len(no_test),
        "go_lines_no_tests": sum(line_count(blob(n)) for n in no_test),
        "frontend_tests": frontend_tests,
        "rust_tests": rust_tests,
        "go_tests": go_tests,
        "tauri_commands": tauri_commands,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--rev", default=DEFAULT_REV)
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    try:
        actual = measure(args.rev)
    except subprocess.CalledProcessError as exc:
        print(f"git failed: {exc.stderr.decode(errors='replace')}", file=sys.stderr)
        return 2

    mismatches = {
        k: {"expected": v, "actual": actual.get(k)} for k, v in EXPECTED.items()
        if actual.get(k) != v
    }
    if args.json:
        print(json.dumps({"rev": args.rev, "actual": actual,
                          "mismatches": mismatches}, ensure_ascii=False, indent=2))
    else:
        for key, want in EXPECTED.items():
            got = actual.get(key)
            print(f"{key:24} {got!s:>6}  {'OK' if got == want else f'EXPECTED {want}'}")
        print(f"rev {args.rev}: {'ALL MATCH' if not mismatches else f'{len(mismatches)} MISMATCH'}")
    return 1 if mismatches else 0


if __name__ == "__main__":
    raise SystemExit(main())
