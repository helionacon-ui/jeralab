#!/usr/bin/env python3
"""Rotating password for the JeraMath web build.

The password changes every 30 days and is derived from a secret seed (the GATE_SEED
environment variable, kept as a GitHub Actions secret — never in the repo). This script
writes apps/jeralab/gate.json with only the PBKDF2 hashes of the current and previous
period's password, so the public site never carries the password itself.

The matching reveal script (docs/gate/companion/gen_clave.py) uses the same seed and the
same derivation to show the owner the current password in a PRIVATE repo.

Run:  GATE_SEED="your secret phrase" python3 docs/gate/gen_gate.py
"""

import hashlib
import hmac
import json
import os
import time
from pathlib import Path

# Public, non-secret parameters. The salt is not a secret; the seed is.
SALT = b"jeramath-gate-v1"
ITERATIONS = 200_000
# Alphabet without easily confused characters (no i, l, o, 0, 1).
ALPHABET = "abcdefghjkmnpqrstuvwxyz23456789"
PERIOD_DAYS = 30
CODE_LEN = 10

OUT = Path(__file__).resolve().parents[2] / "apps" / "jeralab" / "gate.json"


def current_period(now: float | None = None) -> int:
    """The index of the 30-day period that `now` falls in, counted from the Unix epoch."""
    secs = int(now if now is not None else time.time())
    return (secs // 86400) // PERIOD_DAYS


def password_for(seed: str, period: int) -> str:
    """The password for a given period: deterministic from the secret seed."""
    raw = hmac.new(seed.encode(), str(period).encode(), hashlib.sha256).digest()
    return "".join(ALPHABET[b % len(ALPHABET)] for b in raw[:CODE_LEN])


def pbkdf2_hex(password: str) -> str:
    return hashlib.pbkdf2_hmac("sha256", password.encode(), SALT, ITERATIONS).hex()


def period_start_iso(period: int) -> str:
    secs = period * PERIOD_DAYS * 86400
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(secs))


def build(seed: str, now: float | None = None) -> dict:
    p = current_period(now)
    # Current and previous period so a rebuild near a boundary never locks anyone out.
    return {
        "v": 1,
        "iterations": ITERATIONS,
        "salt": SALT.hex(),
        "period": p,
        "period_start_utc": period_start_iso(p),
        "next_change_utc": period_start_iso(p + 1),
        "hashes": [pbkdf2_hex(password_for(seed, p)), pbkdf2_hex(password_for(seed, p - 1))],
    }


def main() -> None:
    seed = os.environ.get("GATE_SEED", "").strip()
    if not seed:
        raise SystemExit("GATE_SEED is not set; refusing to write gate.json without a seed.")
    data = build(seed)
    OUT.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    # The plaintext is printed only for a local run; in CI the logs are public, so CI must
    # never print it. The caller (workflow) keeps this quiet; see web.yml.
    if os.environ.get("GATE_SHOW") == "1":
        print("Contraseña actual:", password_for(seed, data["period"]))
        print("Cambia el:", data["next_change_utc"])
    print("Escrito", OUT)


if __name__ == "__main__":
    main()
