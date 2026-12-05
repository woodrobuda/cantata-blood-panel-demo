# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Stateful analysis glyphs (toolbox LABS). One *visit* per tick.

A visit is ``{"patient","sex","date","values":{code: number}}``.  Glyphs only
describe where a value sits relative to an illustrative reference range
(``below range`` / ``within range`` / ``above range``) and how it moved since
the previous visit.  They never interpret results medically.
NOT MEDICAL ADVICE.
"""
from __future__ import annotations

from collections import deque
from typing import Any

from .analytes import ANALYTES

STATUS = ("below range", "within range", "above range")
DIRECTIONS = ("up", "down", "steady", "first visit")
MAX_PATIENTS = 500


def _param(params: dict, key: str, default: float, lo: float, hi: float) -> float:
    v = params.get(key, default)
    if isinstance(v, bool) or not isinstance(v, (int, float)) or not lo <= v <= hi:
        raise ValueError(f"-{key} must be a number between {lo} and {hi}")
    return float(v)


class Glyph:
    inputs: tuple[str, ...] = ("i",)
    outputs: tuple[str, ...] = ("o",)

    def __init__(self, params: dict[str, Any] | None = None):
        self.params = dict(params or {})

    def step(self, inputs: dict[str, Any]) -> dict[str, Any]:  # pragma: no cover
        raise NotImplementedError


class Source(Glyph):
    """Bound by the runner; emits the visit loaded for this tick."""
    inputs = ()

    def __init__(self, params=None):
        super().__init__(params)
        self.current: dict | None = None

    def step(self, inputs):
        if self.current is None:
            raise RuntimeError("source has no visit loaded")
        return {"o": self.current}


class Derived(Glyph):
    """Add derived indices to the visit: anion gap (Na - Cl - CO2) and BUN:creatinine ratio."""

    def step(self, inputs):
        visit = inputs["i"]
        v = dict(visit["values"])
        if all(k in v for k in ("NA", "CL", "CO2")):
            v["AGAP"] = v["NA"] - v["CL"] - v["CO2"]
        if "BUN" in v and v.get("CREAT"):
            v["BUNCR"] = v["BUN"] / v["CREAT"]
        return {"o": {**visit, "values": v}}


class Flag(Glyph):
    """Compare each value with its reference range (sex-specific where the range is).

    Output per analyte: status, ``pos`` (0 = low limit, 1 = high limit; outside
    the range it goes below 0 / above 1) and ``near_edge`` (within range but inside
    the ``-margin`` fraction of the range width from a limit).
    """

    def __init__(self, params=None):
        super().__init__(params)
        self.margin = _param(self.params, "margin", 0.10, 0.0, 0.5)

    def step(self, inputs):
        visit = inputs["i"]
        flags: dict[str, dict] = {}
        for code, val in visit["values"].items():
            a = ANALYTES[code]
            lo, hi = a.range_for(visit["sex"])
            width = hi - lo
            pos = (val - lo) / width
            if val < lo:
                status = STATUS[0]
            elif val > hi:
                status = STATUS[2]
            else:
                status = STATUS[1]
            flags[code] = {"value": val, "low": lo, "high": hi, "status": status,
                           "pos": pos, "near_edge": status == STATUS[1] and (pos < self.margin or pos > 1 - self.margin)}
        return {"o": {"patient": visit["patient"], "sex": visit["sex"], "date": visit["date"], "flags": flags}}


class Delta(Glyph):
    """Change since the same patient's previous visit; ``-steady`` is the % band treated as no change.

    Also counts consecutive visits outside the range per analyte (``streak``).
    """
    inputs = ("flags",)

    def __init__(self, params=None):
        super().__init__(params)
        self.steady = _param(self.params, "steady", 2.0, 0.0, 50.0)
        self.prev: dict[str, dict[str, dict]] = {}

    def step(self, inputs):
        f = inputs["flags"]
        pid = f["patient"]
        if pid not in self.prev and len(self.prev) >= MAX_PATIENTS:
            raise ValueError("too many patients")
        before = self.prev.get(pid, {})
        out: dict[str, dict] = {}
        for code, cur in f["flags"].items():
            p = before.get(code)
            outside = cur["status"] != STATUS[1]
            if p is None:
                out[code] = {"change": None, "pct": None, "direction": DIRECTIONS[3],
                             "streak": 1 if outside else 0}
                continue
            change = cur["value"] - p["value"]
            pct = 100.0 * change / p["value"] if p["value"] else 0.0
            direction = DIRECTIONS[2] if abs(pct) <= self.steady else (DIRECTIONS[0] if change > 0 else DIRECTIONS[1])
            streak = (p["streak"] + 1) if outside else 0
            out[code] = {"change": change, "pct": pct, "direction": direction, "streak": streak}
        self.prev[pid] = {c: {"value": f["flags"][c]["value"], "streak": out[c]["streak"]} for c in out}
        return {"o": {"patient": pid, "date": f["date"], "deltas": out}}


class Summary(Glyph):
    """Counts per status and the list of analytes outside range, for one visit."""
    inputs = ("flags", "deltas")

    def step(self, inputs):
        flags, deltas = inputs["flags"], inputs["deltas"]
        counts = {s: 0 for s in STATUS}
        outside = []
        for code, fl in flags["flags"].items():
            counts[fl["status"]] += 1
            if fl["status"] != STATUS[1]:
                outside.append({"code": code, "status": fl["status"], "streak": deltas["deltas"][code]["streak"]})
        return {"o": {"counts": counts, "outside": outside, "total": len(flags["flags"])}}


class ChartSink(Glyph):
    """Collect per-visit records for the UI (bounded)."""
    inputs = ("visit", "flags", "deltas", "summary")
    outputs = ()

    def __init__(self, params=None):
        super().__init__(params)
        self.maxlen = int(_param(self.params, "maxlen", 2000, 1, 20000))
        self.records: deque = deque(maxlen=self.maxlen)

    def step(self, inputs):
        v, f, d, s = (inputs[k] for k in ("visit", "flags", "deltas", "summary"))
        self.records.append({
            "patient": v["patient"], "sex": v["sex"], "date": v["date"],
            "analytes": {c: {**f["flags"][c], **d["deltas"][c]} for c in f["flags"]},
            "summary": s,
        })
        return {}

    def snapshot(self) -> dict:
        patients: dict[str, list] = {}
        for r in self.records:
            patients.setdefault(r["patient"], []).append(r)
        meta = {c: {"name": a.name, "unit": a.unit, "group": a.group, "decimals": a.decimals,
                    "derived": a.derived} for c, a in ANALYTES.items()}
        from . import DISCLAIMER
        return {"disclaimer": DISCLAIMER, "analytes": meta, "patients": patients}


GLYPHS: dict[str, type[Glyph]] = {
    "lsource": Source, "lderived": Derived, "lflag": Flag, "ldelta": Delta,
    "lsummary": Summary, "lchart": ChartSink,
}
