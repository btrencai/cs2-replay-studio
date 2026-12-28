#!/usr/bin/env python3
"""Level-1 comparison of two migration outputs (plan section 7).

Exit codes: 0 = same, 1 = different, 2 = usage/read error.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def first_difference(a: bytes, b: bytes) -> dict | None:
    if a == b:
        return None
    n = min(len(a), len(b))
    block = 1 << 20
    i = 0
    while i < n and a[i : i + block] == b[i : i + block]:
        i += block
    while i < n and a[i] == b[i]:
        i += 1
    return {
        "offset": i,
        "go_hex": a[i : i + 16].hex(),
        "rust_hex": b[i : i + 16].hex(),
        "reason": "length" if i == n else "bytes",
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("go_file")
    ap.add_argument("rust_file")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    try:
        a = Path(args.go_file).read_bytes()
        b = Path(args.rust_file).read_bytes()
    except OSError as exc:
        print(f"read failed: {exc}")
        return 2

    diff = first_difference(a, b)
    result = {
        "schema": "migration-diff-v1",
        "go": {"path": args.go_file, "bytes": len(a), "sha256": sha256(a)},
        "rust": {"path": args.rust_file, "bytes": len(b), "sha256": sha256(b)},
        "same": diff is None,
        "first_diff": diff,
    }
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if diff is None else 1


if __name__ == "__main__":
    raise SystemExit(main())
