<!-- Copyright 2026 Roy Woods -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Parity report

**NOT MEDICAL ADVICE.** This is an educational software demo. It uses only synthetic (made-up) lab values and illustrative reference ranges. It does not diagnose, screen for, or treat anything, and nothing it shows should inform a health decision. Never load real patient data into it. Talk to a qualified clinician about real lab results.

Python in `blood_panel_demo` is the reference. Golden outputs were generated from that package by `rust/scripts/gen_goldens.py`. The Python source commit is `291517af0a67eb5cf03730165df943d98d180475`. No git tag was created. The `source_commit` row passes when the Python sources are unchanged between that commit and HEAD, including on a pull-request merge ref.

Reports and notices are exact. JSON values use an absolute tolerance of `1e-9` for floating fields.

| case | status | note |
|---|---|---|
| `source_commit` | match | Python sources unchanged since 291517af0a67eb5cf03730165df943d98d180475 (blood_panel_demo, tests, scripts/generate_fixtures.py, pyproject.toml) |
| `snapshot.sample` | match | exact |
| `panels.sample` | match | exact |
| `report.text` | match | exact |
| `report.text.synth_c` | match | exact |
| `derived.sample` | match | exact |
| `csv.0` | match | error contains line |
| `csv.1` | match | error contains line |
| `csv.2` | match | error contains line |
| `csv.3` | match | error contains line |
| `csv.4` | match | error contains line |
| `csv.5` | match | error contains no data |
| `cli.text` | match | exact |
| `cli.json` | match | exact |
| `cli.patient` | match | exact |
| `cli.help` | match | exact |
| `cli.custom_csv` | match | exact |
| `cli.unknown_patient` | match | exact |
| `cli.missing_csv` | match | exact |
| `http.state` | match | exact |
| `http.index` | match | exact |
| `http.appjs` | match | exact |
| `http.missing` | match | exact |

**Summary:** 23 match, 0 gap, 0 fail, 23 rows.

## Test-mapping coverage

Every Python test is covered by a Rust unit test, a golden case, or both. Parametrized cases are listed once per function with the case count.

| Python test | Rust coverage |
|---|---|
| `tests/test_demo.py::test_sample_is_synthetic_and_complete` | unit test `sample_is_synthetic_and_complete`; golden `panels.sample` |
| `tests/test_demo.py::test_pipeline_deterministic_and_matches_direct_glyph_math` | unit test `pipeline_deterministic_and_matches_direct_glyph_math`; golden `snapshot.sample` |
| `tests/test_demo.py::test_flag_status_and_sex_specific_range` | unit test `flag_status_and_sex_specific_range` |
| `tests/test_demo.py::test_derived_values` | unit test `derived_values`; golden `derived.sample` |
| `tests/test_demo.py::test_delta_trend_and_streak` | unit test `delta_trend_and_streak` |
| `tests/test_demo.py::test_patients_do_not_leak_state` | unit test `patients_do_not_leak_state` |
| `tests/test_demo.py::test_param_validation` | unit test `param_validation` |
| `tests/test_demo.py::test_workspace_rejects_foreign_glyphs` | unit test `workspace_rejects_foreign_glyphs` |
| `tests/test_demo.py::test_registry_ops_not_callable_unbound` | unit test `registry_ops_not_callable_unbound` |
| `tests/test_demo.py::test_csv_validation (11 cases)` | unit test `csv_validation`; goldens `csv.*` |
| `tests/test_demo.py::test_csv_header_size_and_missing` | unit test `csv_header_size_and_missing` |
| `tests/test_demo.py::test_server_localhost_only_and_read_only` | unit test `server_localhost_only_and_read_only`; goldens `http.state`, `http.index`, `http.appjs`, `http.missing` |
| `tests/test_demo.py::test_cli_report_and_json` | CLI unit test `cli_report_and_json`; goldens `cli.text`, `cli.json`, `cli.patient` |
| `tests/test_demo.py::test_cli_rejects_bad_input` | CLI unit test `cli_rejects_bad_input`; goldens `cli.missing_csv`, `cli.unknown_patient` |
| `tests/test_demo.py::test_cli_custom_csv_warns` | CLI golden `cli.custom_csv` |
| `tests/test_demo.py::test_outputs_use_no_diagnostic_language` | unit test `outputs_use_no_diagnostic_language` |
| `tests/test_demo.py::test_disclaimer_present_in_readme_ui_and_cli` | unit test `disclaimer_present`; CLI unit test `help_has_notice` |
| `tests/test_demo.py::test_no_network_client_code_or_secrets` | Python runtime sources unchanged; Python test still runs |
| `tests/test_demo.py::test_fixture_ids_are_obviously_fake_and_unidentifying` | unit test `fixture_ids_are_obviously_fake_and_unidentifying` |
| `tests/test_demo.py::test_fixture_generator_reproduces_committed_csv` | unit test `fixture_generator_reproduces_committed_csv` |
| `tests/test_demo.py::test_no_private_track_markers` | Python test still runs over the whole tree |
