# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Load and validate synthetic panel CSVs (long format: patient_id,sex,visit_date,analyte,value)."""
from __future__ import annotations

import csv
import math
import re
from datetime import date
from pathlib import Path

from .analytes import MAX_VALUE, MEASURED, SEXES

SAMPLE = Path(__file__).resolve().parent / "data" / "synthetic_panels.csv"
FIELDS = ("patient_id", "sex", "visit_date", "analyte", "value")
MAX_BYTES = 1_000_000
MAX_ROWS = 20_000
_PID = re.compile(r"^[A-Za-z0-9_-]{1,32}$")


def load_panels(path: str | Path = "sample") -> list[dict]:
    """Return visits sorted by (patient, date): {"patient","sex","date","values":{code: float}}."""
    p = SAMPLE if str(path) == "sample" else Path(path)
    try:
        if p.stat().st_size > MAX_BYTES:
            raise ValueError(f"{p.name}: file larger than {MAX_BYTES} bytes")
        fh = p.open(newline="", encoding="utf-8")
    except OSError as e:
        raise ValueError(f"cannot read {p}: {e.strerror}") from None
    visits: dict[tuple[str, str], dict] = {}
    sexes: dict[str, str] = {}
    with fh:
        rd = csv.DictReader(fh)
        if tuple(rd.fieldnames or ()) != FIELDS:
            raise ValueError(f"CSV header must be exactly: {','.join(FIELDS)}")
        for n, row in enumerate(rd, start=2):
            if n > MAX_ROWS:
                raise ValueError(f"more than {MAX_ROWS} rows")
            pid, sex, d, code, raw = (row[f] or "" for f in FIELDS)
            if not _PID.match(pid):
                raise ValueError(f"line {n}: bad patient_id")
            if sex not in SEXES:
                raise ValueError(f"line {n}: sex must be one of {SEXES}")
            if sexes.setdefault(pid, sex) != sex:
                raise ValueError(f"line {n}: sex changes for {pid}")
            try:
                date.fromisoformat(d)
            except ValueError:
                raise ValueError(f"line {n}: visit_date must be YYYY-MM-DD") from None
            if code not in MEASURED:
                raise ValueError(f"line {n}: unknown analyte {code[:12]!r}")
            try:
                v = float(raw)
            except ValueError:
                raise ValueError(f"line {n}: value is not a number") from None
            if not math.isfinite(v) or not 0 <= v <= MAX_VALUE:
                raise ValueError(f"line {n}: value out of bounds")
            vis = visits.setdefault((pid, d), {"patient": pid, "sex": sex, "date": d, "values": {}})
            if code in vis["values"]:
                raise ValueError(f"line {n}: duplicate {code} for {pid} {d}")
            vis["values"][code] = v
    if not visits:
        raise ValueError("no data rows")
    return [visits[k] for k in sorted(visits)]
