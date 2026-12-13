#!/usr/bin/env python3
"""Shows the current JeraMath web password inside THIS (private) repo.

It uses the same secret seed (the GATE_SEED secret) and the same 30-day derivation as the
public site's gate, so the password written here is exactly the one that unlocks the web app.
It writes CLAVE-ACTUAL.md; open that file on GitHub to read the current password.

Keep this repository PRIVATE: it reveals the password in plain text.
"""

import hashlib
import hmac
import os
import time
from pathlib import Path

# Must match docs/gate/gen_gate.py in the public JeraMath repo.
ALPHABET = "abcdefghjkmnpqrstuvwxyz23456789"
PERIOD_DAYS = 30
CODE_LEN = 10


def current_period(now: float | None = None) -> int:
    secs = int(now if now is not None else time.time())
    return (secs // 86400) // PERIOD_DAYS


def password_for(seed: str, period: int) -> str:
    raw = hmac.new(seed.encode(), str(period).encode(), hashlib.sha256).digest()
    return "".join(ALPHABET[b % len(ALPHABET)] for b in raw[:CODE_LEN])


def iso(period: int) -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(period * PERIOD_DAYS * 86400))


def main() -> None:
    seed = os.environ.get("GATE_SEED", "").strip()
    if not seed:
        raise SystemExit("GATE_SEED no está definido (añádelo como secret del repositorio).")
    p = current_period()
    pw = password_for(seed, p)
    prev = password_for(seed, p - 1)
    text = (
        "# Contraseña actual de JeraMath (web)\n\n"
        f"## {pw}\n\n"
        f"- Cambia el **{iso(p + 1)}** (UTC).\n"
        f"- La anterior (`{prev}`) sigue valiendo hasta esa fecha.\n"
        f"- Periodo: {p}\n\n"
        "_Se actualiza sola. Mantén este repositorio PRIVADO._\n"
    )
    Path("CLAVE-ACTUAL.md").write_text(text, encoding="utf-8")
    print("Escrito CLAVE-ACTUAL.md")


if __name__ == "__main__":
    main()
