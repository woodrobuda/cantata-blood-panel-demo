# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
import json
import re
import threading
import urllib.error
import urllib.request
from pathlib import Path

import pytest

from blood_panel_demo import DISCLAIMER
from blood_panel_demo.__main__ import main
from blood_panel_demo.analytes import ANALYTES, MEASURED
from blood_panel_demo.glyphs import STATUS, Delta, Derived, Flag
from blood_panel_demo.panels import SAMPLE, load_panels
from blood_panel_demo.runtime import WORKSPACE_FILE, PanelPipeline, build_registry
from blood_panel_demo.server import start_server

ROOT = Path(__file__).resolve().parents[1]


def run():
    p = PanelPipeline(); p.run(load_panels("sample")); return p


def test_sample_is_synthetic_and_complete():
    v = load_panels("sample")
    assert {x["patient"] for x in v} == {"SYNTH-A", "SYNTH-B", "SYNTH-C"}
    assert all(set(x["values"]) == set(MEASURED) for x in v)
    assert len(v) == 14


def test_pipeline_deterministic_and_matches_direct_glyph_math():
    a, b = run().chart.snapshot(), run().chart.snapshot()
    assert a == b
    flag, delta, derived = Flag({"margin": 0.1}), Delta({"steady": 2}), Derived()
    last = {}
    for visit in load_panels("sample"):
        f = flag.step({"i": derived.step({"i": visit})["o"]})["o"]
        last[visit["patient"]] = (f, delta.step({"flags": f})["o"])
    snap = a["patients"]["SYNTH-B"][-1]["analytes"]
    f, d = last["SYNTH-B"]
    for code, rec in snap.items():
        assert rec["status"] == f["flags"][code]["status"] and rec["direction"] == d["deltas"][code]["direction"]


def test_flag_status_and_sex_specific_range():
    f = Flag()
    mk = lambda sex, hgb: {"patient": "P", "sex": sex, "date": "2025-01-01", "values": {"HGB": hgb}}
    assert f.step({"i": mk("F", 13.0)})["o"]["flags"]["HGB"]["status"] == STATUS[1]
    assert f.step({"i": mk("M", 13.0)})["o"]["flags"]["HGB"]["status"] == STATUS[0]
    assert f.step({"i": mk("F", 16.0)})["o"]["flags"]["HGB"]["status"] == STATUS[2]
    edge = f.step({"i": mk("F", 12.1)})["o"]["flags"]["HGB"]
    assert edge["status"] == STATUS[1] and edge["near_edge"]
    assert f.step({"i": mk("F", 12.0)})["o"]["flags"]["HGB"]["status"] == STATUS[1]   # limits are inclusive


def test_derived_values():
    v = Derived().step({"i": {"values": {"NA": 140, "CL": 103, "CO2": 25, "BUN": 14, "CREAT": 0.7}}})["o"]["values"]
    assert v["AGAP"] == 12 and v["BUNCR"] == pytest.approx(20.0)


def test_delta_trend_and_streak():
    snap = run().chart.snapshot()
    glu = [r["analytes"]["GLU"] for r in snap["patients"]["SYNTH-A"]]
    assert glu[0]["direction"] == "first visit" and glu[0]["pct"] is None
    assert glu[-1]["status"] == STATUS[2] and glu[-1]["direction"] == "up" and glu[-1]["streak"] >= 2
    k = [r["analytes"]["K"]["status"] for r in snap["patients"]["SYNTH-C"]]
    assert k == [STATUS[1], STATUS[1], STATUS[2], STATUS[1]]
    hgb = snap["patients"]["SYNTH-B"][-1]["analytes"]["HGB"]
    assert hgb["status"] == STATUS[0] and hgb["direction"] == "down"


def test_patients_do_not_leak_state():
    snap = run().chart.snapshot()
    for recs in snap["patients"].values():
        assert recs[0]["analytes"]["GLU"]["direction"] == "first visit"


def test_param_validation():
    with pytest.raises(ValueError):
        Flag({"margin": 5})
    with pytest.raises(ValueError):
        Delta({"steady": -1})
    with pytest.raises(ValueError):
        Flag({"margin": True})


def test_workspace_rejects_foreign_glyphs(tmp_path):
    wk = tmp_path / "w.wk"
    wk.write_text(WORKSPACE_FILE.read_text() + "\nGlyph:DATAMANIP:kadd:9:0:0::kadd\n")
    with pytest.raises(ValueError):
        PanelPipeline(wk)


def test_registry_ops_not_callable_unbound():
    with pytest.raises(RuntimeError):
        build_registry().resolve("LABS", "lflag")({}, {})


HDR = "patient_id,sex,visit_date,analyte,value\n"


@pytest.mark.parametrize("body", [
    "bad id!,F,2025-01-01,HGB,13\n", "P1,X,2025-01-01,HGB,13\n", "P1,F,01/01/2025,HGB,13\n",
    "P1,F,2025-01-01,XYZ,13\n", "P1,F,2025-01-01,HGB,abc\n", "P1,F,2025-01-01,HGB,nan\n",
    "P1,F,2025-01-01,HGB,-1\n", "P1,F,2025-01-01,AGAP,5\n",            # derived values cannot be supplied
    "P1,F,2025-01-01,HGB,13\nP1,F,2025-01-01,HGB,14\n", "P1,F,2025-01-01,HGB,13\nP1,M,2025-02-01,HGB,14\n", ""])
def test_csv_validation(tmp_path, body):
    f = tmp_path / "x.csv"; f.write_text(HDR + body)
    with pytest.raises(ValueError):
        load_panels(f)


def test_csv_header_size_and_missing(tmp_path):
    f = tmp_path / "x.csv"; f.write_text("a,b\n1,2\n")
    with pytest.raises(ValueError):
        load_panels(f)
    f.write_text(HDR + "P1,F,2025-01-01,HGB,13\n" + "#" * 1_000_001)
    with pytest.raises(ValueError):
        load_panels(f)
    with pytest.raises(ValueError):
        load_panels(tmp_path / "missing.csv")


def test_server_localhost_only_and_read_only():
    srv = start_server(run().chart.snapshot(), port=0)
    try:
        host, port = srv.server_address
        assert host == "127.0.0.1"
        base = f"http://127.0.0.1:{port}"
        with urllib.request.urlopen(base + "/api/state") as r:
            data = json.loads(r.read())
            assert "default-src 'self'" in r.headers["Content-Security-Policy"] and "unsafe-inline" not in r.headers["Content-Security-Policy"]
        assert data["disclaimer"] == DISCLAIMER and len(data["patients"]) == 3
        with urllib.request.urlopen(base + "/") as r:
            page = r.read().decode()
            assert "NOT MEDICAL ADVICE" in page and "app.js" in page
        for bad in ("/../../etc/passwd", "/api/other"):
            with pytest.raises(urllib.error.HTTPError):
                urllib.request.urlopen(base + bad)
        with pytest.raises(urllib.error.HTTPError) as e:
            urllib.request.urlopen(urllib.request.Request(base + "/api/state", data=b"x", method="POST"))
        assert e.value.code in (501, 405)
    finally:
        srv.shutdown()


def test_cli_report_and_json(capsys):
    assert main(["--no-server"]) == 0
    out = capsys.readouterr().out
    assert "NOT MEDICAL ADVICE" in out and "SYNTH-B" in out and out.rstrip().endswith("Not medical advice.")
    assert main(["--json"]) == 0
    assert json.loads(capsys.readouterr().out)["patients"]["SYNTH-A"]
    assert main(["--no-server", "--patient", "SYNTH-C"]) == 0
    assert "SYNTH-A" not in capsys.readouterr().out


def test_cli_rejects_bad_input(tmp_path):
    with pytest.raises(SystemExit):
        main(["--csv", str(tmp_path / "nope.csv"), "--no-server"])
    with pytest.raises(SystemExit):
        main(["--patient", "REAL-PERSON", "--no-server"])


def test_cli_custom_csv_warns(tmp_path, capsys):
    f = tmp_path / "x.csv"; f.write_text(HDR + "P1,F,2025-01-01,HGB,13\n")
    assert main(["--csv", str(f), "--no-server"]) == 0
    assert "synthetic data only" in capsys.readouterr().err


# ---- publication safety / language guards -------------------------------------------------

FORBIDDEN = re.compile(r"\b(diagnos(is|e|es|ed)|you have|disease|cancer|anemi|diabet|kidney failure|treat(ment)? with|abnormal|critical|prescrib)", re.I)


def test_outputs_use_no_diagnostic_language():
    snap = json.dumps(run().chart.snapshot(), ensure_ascii=False).replace(DISCLAIMER, "")
    assert not FORBIDDEN.search(snap)
    ui = " ".join((ROOT / "blood_panel_demo/static" / n).read_text() for n in ("index.html", "app.js"))
    assert not FORBIDDEN.search(re.sub(r"does not diagnose[^.]*\.", "", ui))
    for a in ANALYTES.values():
        assert not FORBIDDEN.search(a.name)


def test_disclaimer_present_in_readme_ui_and_cli():
    assert re.search(r"not medical advice", (ROOT / "README.md").read_text(), re.I)
    assert "NOT MEDICAL ADVICE" in (ROOT / "blood_panel_demo/static/index.html").read_text()
    assert "NOT MEDICAL ADVICE" in DISCLAIMER


def test_no_network_client_code_or_secrets():
    src = "\n".join(p.read_text() for p in (ROOT / "blood_panel_demo").rglob("*.py"))
    for word in ("urllib.request", "import requests", "import socket", "http.client", "subprocess", "os.system", "eval(", "exec(", "innerHTML"):
        assert word not in src
    assert "innerHTML" not in (ROOT / "blood_panel_demo/static/app.js").read_text()
    blob = "\n".join(p.read_text(errors="ignore") for p in ROOT.rglob("*")
                     if p.is_file() and ".git/" not in str(p) and ".venv" not in p.parts and p.suffix not in {".pyc"} and "__pycache__" not in p.parts
                     and p.name != "test_demo.py")
    assert not re.search(r"(AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{20,}|gho_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY|api[_-]?key\s*[:=]\s*\S{8,})", blob, re.I)


def test_fixture_ids_are_obviously_fake_and_unidentifying():
    text = SAMPLE.read_text()
    assert set(re.findall(r"^(\S+?),", text, re.M)) == {"patient_id", "SYNTH-A", "SYNTH-B", "SYNTH-C"}
    assert not re.search(r"@|\d{3}-\d{2}-\d{4}", text)    # no emails / SSN-like strings
    assert set(l.split(",")[1] for l in text.splitlines()[1:]) <= {"F", "M"}


def test_fixture_generator_reproduces_committed_csv(tmp_path, monkeypatch):
    import importlib.util
    spec = importlib.util.spec_from_file_location("gen", ROOT / "scripts/generate_fixtures.py")
    gen = importlib.util.module_from_spec(spec); spec.loader.exec_module(gen)
    out = tmp_path / "o.csv"; monkeypatch.setattr(gen, "OUT", out); gen.main()
    assert out.read_text() == SAMPLE.read_text()


def test_no_private_track_markers():
    """The public repo must not bundle private/old-source-derived code or reference private tracks."""
    for p in ROOT.rglob("*"):
        if p.is_file() and ".venv" not in p.parts and ".git" not in p.parts and "__pycache__" not in p.parts and p.name != "test_demo.py":
            t = p.read_text(errors="ignore").lower()
            for w in ("_scratch", "funet", "khoros-src", "/workspace/", "sapphire", "cleanroom"):
                assert w not in t, (p, w)
