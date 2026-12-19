# Developer specification

**NOT MEDICAL ADVICE.** This is an educational software demo. It uses only synthetic (made-up) lab values and illustrative reference ranges. It does not diagnose, screen for, or treat anything. Never load real patient data.

Copyright 2026 Roy Woods. Apache-2.0.

## 1. Goals and non-goals

Goals: a small, readable example of a Cantata glyph network that flags and trends synthetic lab panels, with tests and conservative wording.
Non-goals: clinical use, validation, real-data handling, treatment suggestions.

## 2. Architecture

```
CSV -> panels.load_panels -> visits[] -> PanelPipeline.push(visit)  (one workspace pass per visit)
        lsource -> lderived -> lflag -> ldelta -> lsummary -> lchart -> snapshot -> {viewer, text, json}
                                 |         |                    ^
                                 +---------+--------------------+
```

| Module | Responsibility |
|---|---|
| `runtime.py` | Parse `lab_panel.wk`, register LABS glyphs, bind stateful instances, run once per visit |
| `glyphs.py` | The six glyph kinds |
| `analytes.py` | Analyte catalogue and illustrative sex-specific ranges |
| `panels.py` | CSV loading and validation |
| `server.py` | Read-only 127.0.0.1 viewer |
| `__main__.py` | CLI |
| `static/` | Viewer assets (no CDN, no inline script or style) |

The Python package imports the public `khoros-cantata-python` library and does not modify it.

### Rust port

Python in `blood_panel_demo/` is the reference and stays in place. The Rust workspace in `rust/` is a translation of that package.

| path | role |
|---|---|
| `rust/crates/blood_panel_demo` | library: analytes, glyphs, workspace runtime, reports, axum viewer |
| `rust/crates/blood_panel_demo-cli` | binary `blood_panel_demo` with the same flags as `__main__.py` |
| `rust/crates/ai_access` | shared read-only AI layer: OpenAI-compatible backend, mock backend, MCP, loopback chat |
| `rust/crates/blood_panel_demo-ai` | adapter: panel narration, chart explanation, fixture labels |
| `rust/crates/parity` | compares Rust output to `rust/goldens/expected.json` and writes `docs/PARITY_REPORT.md` |
| `rust/scripts/gen_goldens.py` | regenerates those goldens from Python |

The viewer keeps `blood_panel_demo/static/` HTML, CSS and JavaScript. Glyph registration uses toolbox `LABS` and the same port lists as Python `glyphs.py`. Workspace wiring follows `lab_panel.wk`: `lsource.o -> lderived.i`, `lderived.o` fans out to `lflag.i` and `lchart.visit`, `lflag.o` fans out to `ldelta.flags`, `lsummary.flags` and `lchart.flags`, `ldelta.o -> lsummary.deltas` and `lchart.deltas`, `lsummary.o -> lchart.summary`.

The `source_commit` parity row runs `git diff --quiet <sha> HEAD -- blood_panel_demo tests scripts/generate_fixtures.py pyproject.toml`. HEAD itself is not required to equal the recorded SHA. CI checks out with `fetch-depth: 0`. No git tag is created. The Rust job deletes `rust/target` before the Python tree scan so build artifacts are not read.

### AI layer

AI is advisory and read-only. A human approves every draft. There are no write or execute tools. The backend is OpenAI-compatible; a local model URL is the default. The cargo feature `ai` is off by default. With AI off, nothing AI-related starts or listens. Tests use a mock backend and do not open a network connection to a model.

MCP read tools: `list_panels`, `get_panel`, `glyph_wiring`, `chart_data`, `narrate_panel`, `explain_chart`, `fixture_labels`. Features: (1) narrate the visualized synthetic panel and the glyph path that produced it; (2) explain chart elements, series, and fixture labels, keeping educational / not-medical-advice wording.

## 3. Workspace file (`.wk`)

```
Glyph:LABS:lsource:1:40:160::lsource
Connection:1:o:2:i
```

`PanelPipeline` requires exactly one `lsource` and one `lchart`. Foreign toolbox glyphs are rejected. Glyph parameters such as `-margin 0.1` and `-steady 2` are parsed from the command text and never passed to a shell.

## 4. Data model

Visit: `{"patient", "sex", "date", "values": {code: float}}`.
After `lderived`: adds `AGAP = Na - Cl - CO2` and `BUNCR = BUN / CREAT` when the inputs are present.
After `lflag`: `flags {code: {value, low, high, status, pos, near_edge}}` where status is one of `below range`, `within range`, `above range` (limits inclusive) and `pos` is 0 at the low limit and 1 at the high limit.
After `ldelta`: change, percent, direction (`up` / `down` / `steady` / `first visit`) and streak. The steady band is ±2%.

## 5. Interfaces

* CLI: see the user manual. Text and JSON reports always include the notice.
* Viewer: `GET /`, `/app.js`, `/style.css`, `/api/state`. Everything else is 404; other methods are rejected.

## 6. Testing strategy

* `tests/test_demo.py`: sample completeness, glyph math, flags, derived values, deltas, CSV validation, CLI, server hardening, wording guards, fixture generator, secret and private-marker scans.
* Rust: `cargo test` ports those behaviours, including the fixture generator check.
* CI: GitHub Actions runs Python 3.11, 3.12 and 3.13, `cargo fmt`, `clippy -D warnings`, `cargo test`, the parity harness, golden `--check`, and a security scan (`cargo audit`, `cargo deny`, `pip-audit`).

## 7. Documentation build

`docs/USER_MANUAL.docx` is generated from `docs/USER_MANUAL.md` by `python scripts/build_manual_docx.py` (needs `python-docx`).

## 8. Known limitations

Illustrative ranges; adult textbook-style numbers; no unit conversion; no clinical validation.
