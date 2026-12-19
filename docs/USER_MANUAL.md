# User manual: cantata-blood-panel-demo

**NOT MEDICAL ADVICE.** This is an educational software demo. It uses only synthetic (made-up) lab values and illustrative reference ranges. It does not diagnose, screen for, or treat anything, and nothing it shows should inform a health decision. Never load real patient data into it. Talk to a qualified clinician about real lab results.

Copyright 2026 Roy Woods. Apache License 2.0.

## 1. What this is

A teaching program that shows how a Cantata glyph network can move synthetic lab numbers through a small pipeline and display where each value sits relative to an illustrative reference range, plus how it moved between visits.

It uses **fictional patients with made-up values**. It is not a clinical tool. Status wording is always descriptive (`below range`, `within range`, `above range`).

## 2. Installing and starting

You need Python 3.11 or newer for the reference implementation.

1. Download or clone the repository.
2. `python3 -m venv .venv`
3. `.venv/bin/pip install pytest "khoros-cantata-python @ git+https://github.com/woodrobuda/khoros-cantata-python.git"`
4. `.venv/bin/pip install -e . --no-deps`
5. `.venv/bin/python -m blood_panel_demo` prints a text report and starts the viewer at `http://127.0.0.1:8766/` (only reachable from your own computer). Press Ctrl-C to stop.

Useful options:

| Option | Meaning |
|---|---|
| `--no-server` | print the report and exit |
| `--patient SYNTH-B` | only that patient |
| `--json` | full analysis as JSON |
| `--csv FILE` | your own **synthetic** panel file (see section 6) |
| `--port N` | viewer port |

### Rust port

The same program is also available as a Rust binary. Python remains the reference implementation.

```bash
cargo build --manifest-path rust/Cargo.toml --release
./rust/target/release/blood_panel_demo --no-server
./rust/target/release/blood_panel_demo
```

The Rust CLI accepts the same flags as `python -m blood_panel_demo`. The viewer still serves the same `static/` HTML, CSS and JavaScript.

## 3. Reading the viewer

* **Banner (top of every page, repeated in the footer)**: the notice. It is never hidden.
* **Patient and Visit selectors**: choose a fictional patient and visit date.
* **Summary line**: how many values are below, within and above their illustrative reference range.
* **Panel table**: every analyte with a range bar (shaded band = range, dot = value), status in words, change versus the previous visit, and a sparkline of position across visits.
* **Near edge of range**: the value is within range but close to a limit.

## 4. Roles and workflows

### 4.1 Educator or workshop leader
*Goal: show how a glyph network can flag and trend synthetic values without interpreting them.*
1. Open the viewer and select `SYNTH-A`. Read the latest visit aloud: most values within range, glucose above range after drifting up.
2. Select `SYNTH-B` and step through visits: hemoglobin drifts down and ends below range.
3. Select `SYNTH-C`: potassium is within range except for one visit above range.
4. Discussion prompts: What does "above range" tell you, and what does it not tell you? Why must a teaching demo never be used for a health decision?

### 4.2 Student (health informatics, data science, computing)
*Goal: follow one visit through the glyphs and test your own synthetic CSVs.*
1. Read the glyph table in the README: `lsource`, `lderived`, `lflag`, `ldelta`, `lsummary`, `lchart`.
2. Copy the sample CSV, change a value, run with `--csv`, and see which status changes.
3. Use `--json` to inspect the snapshot and compare it with the viewer.
4. Exercise: pick a value that sits exactly on a limit and predict the status; limits are inclusive.

### 4.3 Developer or integrator
*Goal: reuse the glyph pipeline or inspect the Rust port.*
1. Read `docs/DEVELOPER_SPEC.md` (architecture, workspace wiring, test strategy).
2. Python remains the reference in `blood_panel_demo/`. The Rust workspace lives in `rust/`.
3. Run `pytest -q` and `cargo test --manifest-path rust/Cargo.toml`.
4. To rewire the pipeline, edit `blood_panel_demo/data/lab_panel.wk` (the file is validated on load).

### 4.4 Data reviewer or QA engineer
*Goal: confirm the demo is safe to share and behaves as documented.*
1. Run `pytest -q`; review `tests/test_demo.py` for the notice, no-network, no-secrets and synthetic-data guards.
2. Run `cargo run --manifest-path rust/Cargo.toml -p parity -- --check` and confirm 0 gap / 0 fail.
3. Verify the notice appears in the README, UI, CLI and this manual.
4. Confirm patient ids are obviously fictional (`SYNTH-A/B/C`).

### 4.5 Clinician or subject-matter reviewer (as a reviewer of the teaching content only)
*Goal: comment on whether the teaching wording is reasonable for a classroom.*
1. Read the viewer and the text report. Status is always "below / within / above range".
2. Open an issue on the repository with suggested corrections. This project does not accept real patient data and cannot be used clinically.

### 4.6 Administrator
*Goal: decide whether the optional advisory layer may run, and keep it off unless a local model is ready.*
1. Leave the default build as it is. The `ai` cargo feature is off, `BLOOD_PANEL_DEMO_AI` is unset, and nothing AI-related starts or listens.
2. If you choose to enable it, build with `--features ai`, set `BLOOD_PANEL_DEMO_AI=on`, point `BLOOD_PANEL_DEMO_AI_BASE_URL` at a local OpenAI-compatible server, and set `BLOOD_PANEL_DEMO_AI_HTTP_TOKEN`. The chat page and MCP endpoint bind to loopback only.
3. Review every draft yourself. The advisor cannot write files, change glyphs, or run a hidden pipeline.
4. To turn it off again, unset `BLOOD_PANEL_DEMO_AI` or set it to `off`, or rebuild without `--features ai`.

## 4A. Workflows

### Run a classroom demonstration
1. Start the Python viewer or the Rust viewer.
2. Walk through `SYNTH-A`, `SYNTH-B` and `SYNTH-C` as in section 4.1.
3. Read the notice at the top and bottom of the page.

### Check a synthetic CSV before a run
1. Prepare a CSV with the header in section 6. Never use real patient data.
2. Run `--csv` with `--no-server` and read the report.

### Narrate a panel with the advisor
1. Enable AI only after a person has approved that choice (section 4.6).
2. `blood_panel_demo ai narrate SYNTH-A` returns a draft that describes the visualized synthetic panel and the glyph path that produced it.
3. `blood_panel_demo ai explain SYNTH-B` returns a draft that explains chart elements, series, and fixture labels.
4. A person decides whether to keep, edit or discard the draft.

### Turn the advisor off
Any one of these is enough: build without `--features ai`; leave `BLOOD_PANEL_DEMO_AI` unset or set it to `off`; or use a config file with `"enabled": false`. With AI off, the viewer and reports behave as they do without the advisor.

## 5. Glyphs at a glance

| Glyph | What it does |
|---|---|
| `lsource` | Emits one visit per pass |
| `lderived` | Adds anion gap and BUN:creatinine ratio |
| `lflag` | Compares each value with its illustrative range |
| `ldelta` | Change since the previous visit and consecutive visits outside range |
| `lsummary` | Counts per status |
| `lchart` | Collects records for the viewer |

## 6. Using your own synthetic data

CSV with this exact header: `patient_id,sex,visit_date,analyte,value`.

* `patient_id`: letters, digits, `_`, `-`, up to 32 characters.
* `sex`: `F` or `M` (used only to pick the illustrative range).
* `visit_date`: `YYYY-MM-DD`. `analyte`: a measured code such as `HGB`, `K`, `GLU` (see `blood_panel_demo/analytes.py`; derived values such as `AGAP` and `BUNCR` are computed and cannot be supplied).
* `value`: a number in the analyte's unit shown in the viewer.

**Do not use real patient information.** The program warns you, but it cannot tell the difference.

## 7. Limits and troubleshooting

* "unknown analyte" or "value out of bounds": check the code and unit against `analytes.py`.
* Viewer port in use: pass `--port`.
* Reference ranges are illustrative; real interpretation needs context that this program does not have.

**NOT MEDICAL ADVICE.** Synthetic data only. Not a diagnostic device. Talk to a qualified clinician about real lab results.
