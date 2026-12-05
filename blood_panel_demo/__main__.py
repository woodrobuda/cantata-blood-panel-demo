# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""CLI: python -m blood_panel_demo [--csv FILE] [--patient ID] [--no-server] [--json]"""
from __future__ import annotations

import argparse
import json
import signal
import sys
import threading

from . import DISCLAIMER
from .panels import load_panels
from .runtime import PanelPipeline
from .server import start_server

MARK = {"below range": "v", "within range": " ", "above range": "^"}


def format_report(snap: dict, patient: str | None = None) -> str:
    out = [DISCLAIMER, ""]
    for pid, recs in snap["patients"].items():
        if patient and pid != patient:
            continue
        out.append(f"== {pid} ({recs[0]['sex']}), {len(recs)} synthetic visits ==")
        last = recs[-1]
        out.append(f"latest visit {last['date']}: " + ", ".join(f"{n} {s}" for s, n in last["summary"]["counts"].items()))
        for code, a in last["analytes"].items():
            m = snap["analytes"][code]
            arrow = {"up": "+", "down": "-"}.get(a["direction"], "=")
            d = "" if a["pct"] is None else f" ({arrow}{abs(a['pct']):.1f}% vs previous)"
            out.append(f"  {MARK[a['status']]} {m['name']:<28} {a['value']:>8.{m['decimals']}f} {m['unit']:<8} "
                       f"[{a['low']:g}-{a['high']:g}] {a['status']}{d}")
        out.append("")
    out.append("Not medical advice.")
    return "\n".join(out)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="blood_panel_demo",
                                 description="Educational synthetic blood-panel viewer on Cantata glyphs. NOT MEDICAL ADVICE.")
    ap.add_argument("--csv", default="sample", help="'sample' (built-in synthetic data) or a SYNTHETIC panel CSV. Never use real patient data.")
    ap.add_argument("--patient", help="limit the text report to one patient id")
    ap.add_argument("--port", type=int, default=8766, help="viewer port on 127.0.0.1")
    ap.add_argument("--no-server", action="store_true", help="print the text report and exit")
    ap.add_argument("--json", action="store_true", help="print the full analysis as JSON and exit")
    a = ap.parse_args(argv)
    try:
        visits = load_panels(a.csv)
        if a.patient and a.patient not in {v["patient"] for v in visits}:
            ap.error(f"unknown patient {a.patient!r}")
        pipe = PanelPipeline()
        pipe.run(visits)
    except ValueError as e:
        ap.error(str(e))
    if a.csv != "sample":
        print("WARNING: use synthetic data only; do not load real patient information.", file=sys.stderr)
    snap = pipe.chart.snapshot()
    if a.json:
        print(json.dumps(snap, indent=1)); return 0
    print(format_report(snap, a.patient))
    if a.no_server:
        return 0
    srv = start_server(snap, a.port)
    print(f"viewer: http://127.0.0.1:{srv.server_address[1]}/  (Ctrl-C to stop)")
    stop = threading.Event(); signal.signal(signal.SIGINT, lambda *_: stop.set())
    while not stop.is_set():
        stop.wait(0.5)
    srv.shutdown()
    return 0


if __name__ == "__main__":
    sys.exit(main())
