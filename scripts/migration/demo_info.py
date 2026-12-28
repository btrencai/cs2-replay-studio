#!/usr/bin/env python3
"""Print demo identity via the baseline source2.exe protocol (local use only).

Usage: python scripts/migration/demo_info.py [--exe PATH] demo.dem [...]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
import subprocess
from pathlib import Path

# The frozen baseline Go codec copy (local only; after stage 8 the Go tree is gone).
DEFAULT_EXE = Path(__file__).resolve().parents[2] / ".work" / "baseline" / "source2.exe"


def inspect(exe: Path, data: bytes) -> dict:
    proc = subprocess.Popen(
        [str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE
    )
    assert proc.stdin and proc.stdout
    proc.stdin.write(struct.pack("<Q", len(data)))
    proc.stdin.write(data)
    proc.stdin.close()
    info = None
    error = None
    for line in proc.stdout:
        try:
            msg = json.loads(line)
        except Exception:
            continue
        if msg.get("error"):
            error = msg["error"]
            break
        if "info" in msg:
            info = msg["info"]
            break
    proc.wait(timeout=30)
    if error:
        raise RuntimeError(error)
    if info is None:
        raise RuntimeError("no info returned")
    return info


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("demos", nargs="+")
    ap.add_argument("--exe", default=str(DEFAULT_EXE))
    args = ap.parse_args()

    for name in args.demos:
        data = Path(name).read_bytes()
        info = inspect(Path(args.exe), data)
        players = info.get("players", [])
        out = {
            "file": name,
            "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
            "map": info.get("map"),
            "patch": info.get("patch"),
            "player_count": len(players),
        }
        print(json.dumps(out, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
