# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Write rust/goldens/expected.json from the Python reference.

The source commit is the latest commit that touched the Python sources. No git
tags are created.
"""

from __future__ import annotations

import argparse
import io
import json
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from blood_panel_demo.__main__ import format_report, main as py_main  # noqa: E402
from blood_panel_demo.panels import load_panels  # noqa: E402
from blood_panel_demo.runtime import PanelPipeline  # noqa: E402
from blood_panel_demo.server import start_server  # noqa: E402

OUT = ROOT / "rust" / "goldens" / "expected.json"
PYTHON_PATHS = [
    "blood_panel_demo",
    "tests",
    "scripts/generate_fixtures.py",
    "pyproject.toml",
]


def source_commit() -> str:
    return subprocess.check_output(
        ["git", "log", "-1", "--format=%H", "--", *PYTHON_PATHS],
        cwd=ROOT,
        text=True,
    ).strip()


def snap():
    p = PanelPipeline()
    p.run(load_panels("sample"))
    return p.chart.snapshot()


def capture_cli(argv):
    buf, err = io.StringIO(), io.StringIO()
    old_out, old_err = sys.stdout, sys.stderr
    sys.stdout, sys.stderr = buf, err
    code = 0
    try:
        try:
            code = py_main(argv)
        except SystemExit as e:
            code = int(e.code) if isinstance(e.code, int) else 1
    finally:
        sys.stdout, sys.stderr = old_out, old_err
    return {"code": code, "stdout": buf.getvalue(), "stderr": err.getvalue()}


def http_get(base, path):
    try:
        with urllib.request.urlopen(base + path) as r:
            return r.status, r.read().decode(), dict(r.headers)
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode(), dict(e.headers)


def build() -> dict:
    s = snap()
    cases = []

    def add(case):
        cases.append(case)

    add({"id": "snapshot.sample", "op": "snapshot", "expect": s})
    add({"id": "panels.sample", "op": "panels", "expect": [
        {"patient": v["patient"], "sex": v["sex"], "date": v["date"], "values": v["values"]}
        for v in load_panels("sample")
    ]})
    add({"id": "report.text", "op": "report_text", "expect": format_report(s)})
    add({
        "id": "report.text.synth_c",
        "op": "report_text",
        "patient": "SYNTH-C",
        "expect": format_report(s, "SYNTH-C"),
    })
    add({
        "id": "derived.sample",
        "op": "derived",
        "values": {"NA": 140, "CL": 103, "CO2": 25, "BUN": 14, "CREAT": 0.7},
        "expect": {"AGAP": 12.0, "BUNCR": 20.0},
    })

    hdr = "patient_id,sex,visit_date,analyte,value\n"
    for i, body in enumerate([
        "bad id!,F,2025-01-01,HGB,13\n",
        "P1,X,2025-01-01,HGB,13\n",
        "P1,F,01/01/2025,HGB,13\n",
        "P1,F,2025-01-01,XYZ,13\n",
        "P1,F,2025-01-01,AGAP,5\n",
        "",
    ]):
        add({
            "id": f"csv.{i}",
            "op": "csv_error",
            "body": hdr + body,
            "expect_error": "line" if body else "no data",
        })

    text = capture_cli(["--no-server"])
    add({
        "id": "cli.text",
        "op": "cli",
        "args": ["--no-server"],
        "expect_code": 0,
        "expect_contains": ["NOT MEDICAL ADVICE", "SYNTH-B"],
        "expect_stdout": text["stdout"],
    })
    js = capture_cli(["--json"])
    add({
        "id": "cli.json",
        "op": "cli_json",
        "args": ["--json"],
        "expect_code": 0,
        "expect": json.loads(js["stdout"]),
    })
    filt = capture_cli(["--no-server", "--patient", "SYNTH-C"])
    add({
        "id": "cli.patient",
        "op": "cli",
        "args": ["--no-server", "--patient", "SYNTH-C"],
        "expect_code": 0,
        "expect_stdout": filt["stdout"],
    })
    help_out = capture_cli(["--help"])
    add({
        "id": "cli.help",
        "op": "cli",
        "args": ["--help"],
        "expect_code": 0,
        "expect_contains": ["NOT MEDICAL ADVICE"],
    })
    with tempfile.TemporaryDirectory() as td:
        custom = Path(td) / "x.csv"
        custom.write_text(hdr + "P1,F,2025-01-01,HGB,13\n")
        custom_out = capture_cli(["--csv", str(custom), "--no-server"])
        add({
            "id": "cli.custom_csv",
            "op": "cli_custom",
            "body": custom.read_text(),
            "expect_code": 0,
            "expect_contains": ["synthetic data only"],
            "expect_stdout": custom_out["stdout"],
        })
    add({
        "id": "cli.unknown_patient",
        "op": "cli",
        "args": ["--patient", "REAL-PERSON", "--no-server"],
        "expect_code": 2,
        "expect_contains": ["unknown patient"],
    })
    add({
        "id": "cli.missing_csv",
        "op": "cli",
        "args": ["--csv", "/no/such/file.csv", "--no-server"],
        "expect_code": 2,
        "expect_contains": ["cannot read"],
    })

    srv = start_server(s, port=0)
    try:
        host, port = srv.server_address
        base = f"http://127.0.0.1:{port}"
        st, body, headers = http_get(base, "/api/state")
        add({
            "id": "http.state",
            "op": "http",
            "path": "/api/state",
            "expect_status": st,
            "expect": json.loads(body),
            "expect_json": True,
        })
        st, body, headers = http_get(base, "/")
        add({
            "id": "http.index",
            "op": "http",
            "path": "/",
            "expect_status": st,
            "expect_contains": ["NOT MEDICAL ADVICE", "app.js"],
        })
        st, body, headers = http_get(base, "/app.js")
        add({
            "id": "http.appjs",
            "op": "http",
            "path": "/app.js",
            "expect_status": st,
            "expect_contains": ["textContent"],
        })
        st, _, _ = http_get(base, "/api/other")
        add({
            "id": "http.missing",
            "op": "http",
            "path": "/api/other",
            "expect_status": st,
        })
    finally:
        srv.shutdown()

    return {
        "copyright": "Copyright 2026 Roy Woods",
        "source_commit": source_commit(),
        "cases": cases,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    doc = build()
    text = json.dumps(doc, indent=2) + "\n"
    if args.check:
        current = OUT.read_text() if OUT.exists() else ""
        if current != text:
            print("goldens are stale; run rust/scripts/gen_goldens.py", file=sys.stderr)
            return 1
        print(f"goldens match Python at {doc['source_commit']} ({len(doc['cases'])} cases)")
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text)
    print(f"wrote {OUT} ({len(doc['cases'])} cases) from {doc['source_commit']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
