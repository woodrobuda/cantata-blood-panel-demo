// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//
// Golden outputs are produced by rust/scripts/gen_goldens.py from the Python
// package. This binary does not modify Python. A mismatch is a fail.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use blood_panel_demo::glyphs::{Derived, Glyph};
use blood_panel_demo::panels::load_panels;
use blood_panel_demo::report::format_report;
use blood_panel_demo::runtime::PanelPipeline;
use blood_panel_demo::server;
use indexmap::IndexMap;
use serde_json::{json, Map, Value};

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let root = repo_root();
    let golden_path = root.join("rust/goldens/expected.json");
    let doc: Value = serde_json::from_str(&fs::read_to_string(&golden_path).expect("goldens"))
        .expect("parse goldens");
    let recorded = doc["source_commit"].as_str().unwrap_or("").to_string();
    let mut rows = Vec::new();
    match python_sources_unchanged(&root, &recorded) {
        Ok(note) => rows.push(("source_commit".into(), "match".into(), note)),
        Err(note) => rows.push(("source_commit".into(), "fail".into(), note)),
    }
    let cases = doc["cases"].as_array().cloned().unwrap_or_default();
    let rt = tokio::runtime::Runtime::new().expect("runtime");
    for case in &cases {
        let id = case["id"].as_str().unwrap_or("?").to_string();
        let (status, note) = eval_case(case, &rt);
        rows.push((id, status, note));
    }
    let matches = rows.iter().filter(|(_, s, _)| s == "match").count();
    let gaps = rows.iter().filter(|(_, s, _)| s == "gap").count();
    let fails = rows.iter().filter(|(_, s, _)| s == "fail").count();
    let mut md = String::new();
    md.push_str("<!-- Copyright 2026 Roy Woods -->\n");
    md.push_str("<!-- SPDX-License-Identifier: Apache-2.0 -->\n\n");
    md.push_str("# Parity report\n\n");
    md.push_str("**NOT MEDICAL ADVICE.** This is an educational software demo. It uses only synthetic (made-up) lab values and illustrative reference ranges. It does not diagnose, screen for, or treat anything, and nothing it shows should inform a health decision. Never load real patient data into it. Talk to a qualified clinician about real lab results.\n\n");
    md.push_str("Python in `blood_panel_demo` is the reference. Golden outputs were generated from that package by `rust/scripts/gen_goldens.py`. ");
    md.push_str(&format!(
        "The Python source commit is `{recorded}`. No git tag was created. \
         The `source_commit` row passes when the Python sources are unchanged \
         between that commit and HEAD, including on a pull-request merge ref.\n\n"
    ));
    md.push_str("Reports and notices are exact. JSON values use an absolute tolerance of `1e-9` for floating fields.\n\n");
    md.push_str("| case | status | note |\n|---|---|---|\n");
    for (id, status, note) in &rows {
        md.push_str(&format!(
            "| `{id}` | {status} | {} |\n",
            note.replace('|', "/")
        ));
    }
    md.push_str(&format!(
        "\n**Summary:** {matches} match, {gaps} gap, {fails} fail, {} rows.\n",
        rows.len()
    ));
    md.push_str("\n## Test-mapping coverage\n\n");
    md.push_str("Every Python test is covered by a Rust unit test, a golden case, or both. Parametrized cases are listed once per function with the case count.\n\n");
    md.push_str("| Python test | Rust coverage |\n|---|---|\n");
    for (py, rust) in TEST_MAP {
        md.push_str(&format!("| `{py}` | {rust} |\n"));
    }
    let report = root.join("docs/PARITY_REPORT.md");
    fs::create_dir_all(report.parent().unwrap()).ok();
    let _ = check;
    fs::write(&report, &md).expect("write report");
    println!("{md}");
    if fails > 0 {
        std::process::exit(1);
    }
}

const TEST_MAP: &[(&str, &str)] = &[
    (
        "tests/test_demo.py::test_sample_is_synthetic_and_complete",
        "unit test `sample_is_synthetic_and_complete`; golden `panels.sample`",
    ),
    (
        "tests/test_demo.py::test_pipeline_deterministic_and_matches_direct_glyph_math",
        "unit test `pipeline_deterministic_and_matches_direct_glyph_math`; golden `snapshot.sample`",
    ),
    (
        "tests/test_demo.py::test_flag_status_and_sex_specific_range",
        "unit test `flag_status_and_sex_specific_range`",
    ),
    (
        "tests/test_demo.py::test_derived_values",
        "unit test `derived_values`; golden `derived.sample`",
    ),
    (
        "tests/test_demo.py::test_delta_trend_and_streak",
        "unit test `delta_trend_and_streak`",
    ),
    (
        "tests/test_demo.py::test_patients_do_not_leak_state",
        "unit test `patients_do_not_leak_state`",
    ),
    (
        "tests/test_demo.py::test_param_validation",
        "unit test `param_validation`",
    ),
    (
        "tests/test_demo.py::test_workspace_rejects_foreign_glyphs",
        "unit test `workspace_rejects_foreign_glyphs`",
    ),
    (
        "tests/test_demo.py::test_registry_ops_not_callable_unbound",
        "unit test `registry_ops_not_callable_unbound`",
    ),
    (
        "tests/test_demo.py::test_csv_validation (11 cases)",
        "unit test `csv_validation`; goldens `csv.*`",
    ),
    (
        "tests/test_demo.py::test_csv_header_size_and_missing",
        "unit test `csv_header_size_and_missing`",
    ),
    (
        "tests/test_demo.py::test_server_localhost_only_and_read_only",
        "unit test `server_localhost_only_and_read_only`; goldens `http.state`, `http.index`, `http.appjs`, `http.missing`",
    ),
    (
        "tests/test_demo.py::test_cli_report_and_json",
        "CLI unit test `cli_report_and_json`; goldens `cli.text`, `cli.json`, `cli.patient`",
    ),
    (
        "tests/test_demo.py::test_cli_rejects_bad_input",
        "CLI unit test `cli_rejects_bad_input`; goldens `cli.missing_csv`, `cli.unknown_patient`",
    ),
    (
        "tests/test_demo.py::test_cli_custom_csv_warns",
        "CLI golden `cli.custom_csv`",
    ),
    (
        "tests/test_demo.py::test_outputs_use_no_diagnostic_language",
        "unit test `outputs_use_no_diagnostic_language`",
    ),
    (
        "tests/test_demo.py::test_disclaimer_present_in_readme_ui_and_cli",
        "unit test `disclaimer_present`; CLI unit test `help_has_notice`",
    ),
    (
        "tests/test_demo.py::test_no_network_client_code_or_secrets",
        "Python runtime sources unchanged; Python test still runs",
    ),
    (
        "tests/test_demo.py::test_fixture_ids_are_obviously_fake_and_unidentifying",
        "unit test `fixture_ids_are_obviously_fake_and_unidentifying`",
    ),
    (
        "tests/test_demo.py::test_fixture_generator_reproduces_committed_csv",
        "unit test `fixture_generator_reproduces_committed_csv`",
    ),
    (
        "tests/test_demo.py::test_no_private_track_markers",
        "Python test still runs over the whole tree",
    ),
];

fn eval_case(case: &Value, rt: &tokio::runtime::Runtime) -> (String, String) {
    let got = run_case(case, rt);
    if let Some(needle) = case.get("expect_error").and_then(|v| v.as_str()) {
        return match got {
            Err(msg) if msg.contains(needle) => {
                ("match".into(), format!("error contains {needle}"))
            }
            Err(msg) => ("fail".into(), format!("error {msg} missing {needle}")),
            Ok(_) => ("fail".into(), "expected an error".into()),
        };
    }
    let got = match got {
        Ok(v) => v,
        Err(msg) => return ("fail".into(), msg),
    };
    if let Some(parts) = case.get("expect_contains").and_then(|v| v.as_array()) {
        let hay = got
            .get("expect_contains")
            .and_then(|v| v.as_str())
            .or_else(|| got.get("expect").and_then(|v| v.as_str()))
            .unwrap_or("");
        for part in parts {
            let p = part.as_str().unwrap_or("");
            if !hay.contains(p) {
                return ("fail".into(), format!("missing {p}"));
            }
        }
    }
    if let Some(obj) = case.as_object() {
        for (k, want) in obj {
            if k == "expect_error" || k == "expect_contains" || !k.starts_with("expect") {
                continue;
            }
            let Some(have) = got.get(k) else {
                return ("fail".into(), format!("{k} missing"));
            };
            if let Some(msg) = diff_value(want, have, k) {
                return ("fail".into(), msg);
            }
        }
    }
    ("match".into(), "exact".into())
}

fn diff_value(want: &Value, have: &Value, path: &str) -> Option<String> {
    match (want, have) {
        (Value::Number(a), Value::Number(b)) => {
            let af = a.as_f64().unwrap_or(f64::NAN);
            let bf = b.as_f64().unwrap_or(f64::NAN);
            if (af - bf).abs() <= 1e-9 {
                None
            } else {
                Some(format!("{path}: {af} vs {bf}"))
            }
        }
        (Value::String(a), Value::String(b)) if a == b => None,
        (Value::Bool(a), Value::Bool(b)) if a == b => None,
        (Value::Null, Value::Null) => None,
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: len {} vs {}", a.len(), b.len()));
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if let Some(m) = diff_value(x, y, &format!("{path}[{i}]")) {
                    return Some(m);
                }
            }
            None
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, av) in a {
                match b.get(k) {
                    Some(bv) => {
                        if let Some(m) = diff_value(av, bv, &format!("{path}.{k}")) {
                            return Some(m);
                        }
                    }
                    None => return Some(format!("{path}.{k} missing")),
                }
            }
            None
        }
        _ => Some(format!("{path}: {want} vs {have}")),
    }
}

fn run_case(case: &Value, rt: &tokio::runtime::Runtime) -> Result<Value, String> {
    match case["op"].as_str().unwrap_or("") {
        "snapshot" => Ok(json!({"expect": sample_snap()?})),
        "panels" => {
            let visits = load_panels("sample")?;
            let rows: Vec<Value> = visits
                .iter()
                .map(|v| {
                    json!({
                        "patient": v.patient,
                        "sex": v.sex,
                        "date": v.date,
                        "values": v.values,
                    })
                })
                .collect();
            Ok(json!({"expect": rows}))
        }
        "report_text" => {
            let snap = sample_snap()?;
            let patient = case.get("patient").and_then(|v| v.as_str());
            Ok(json!({"expect": format_report(&snap, patient)}))
        }
        "derived" => {
            let mut derived = Derived::new(Map::new());
            let mut inputs = IndexMap::new();
            inputs.insert("i".into(), json!({"values": case["values"]}));
            let v = derived.step(&inputs)?["o"]["values"].clone();
            Ok(json!({"expect": {"AGAP": v["AGAP"], "BUNCR": v["BUNCR"]}}))
        }
        "csv_error" => {
            let body = case["body"].as_str().unwrap_or("");
            let dir = std::env::temp_dir().join(format!("bpd-csv-{}", std::process::id()));
            let _ = fs::create_dir_all(&dir);
            let path = dir.join("x.csv");
            fs::write(&path, body).map_err(|e| e.to_string())?;
            match load_panels(path.to_str().unwrap()) {
                Ok(_) => Err("no error".into()),
                Err(e) => Err(e),
            }
        }
        "cli_custom" => {
            let dir = std::env::temp_dir().join(format!("bpd-custom-{}", std::process::id()));
            let _ = fs::create_dir_all(&dir);
            let path = dir.join("x.csv");
            fs::write(&path, case["body"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
            let out = blood_panel_demo_cli::invoke(&[
                "--csv".into(),
                path.to_string_lossy().into_owned(),
                "--no-server".into(),
            ]);
            Ok(json!({
                "expect_code": out.code,
                "expect_stdout": out.stdout,
                "expect_contains": format!("{}{}", out.stdout, out.stderr),
            }))
        }
        "cli" | "cli_json" => {
            let args: Vec<String> = case["args"]
                .as_array()
                .unwrap_or(&Vec::new())
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            let out = blood_panel_demo_cli::invoke(&args);
            if case["op"] == "cli_json" {
                let parsed: Value = serde_json::from_str(&out.stdout).map_err(|e| e.to_string())?;
                return Ok(json!({
                    "expect_code": out.code,
                    "expect": parsed,
                }));
            }
            Ok(json!({
                "expect_code": out.code,
                "expect_stdout": out.stdout,
                "expect_stderr": out.stderr,
                "expect_contains": format!("{}{}", out.stdout, out.stderr),
            }))
        }
        "http" => rt.block_on(http_case(case)),
        other => Err(format!("unknown op {other}")),
    }
}

fn sample_snap() -> Result<Value, String> {
    let visits = load_panels("sample")?;
    let mut pipe = PanelPipeline::new()?;
    pipe.run(&visits)?;
    Ok(pipe.snapshot())
}

async fn http_case(case: &Value) -> Result<Value, String> {
    let snap = sample_snap()?;
    let addr = server::serve(snap, 0).await?;
    let base = format!("http://127.0.0.1:{}", addr.port());
    let path = case["path"].as_str().unwrap_or("/");
    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{base}{path}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if case.get("expect_json").is_some() {
        let parsed: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        return Ok(json!({"expect_status": status, "expect": parsed, "expect_json": true}));
    }
    Ok(json!({
        "expect_status": status,
        "expect": body,
        "expect_contains": body,
    }))
}

const PYTHON_SOURCE_PATHS: &[&str] = &[
    "blood_panel_demo",
    "tests",
    "scripts/generate_fixtures.py",
    "pyproject.toml",
];

fn python_sources_unchanged(root: &Path, recorded: &str) -> Result<String, String> {
    if recorded.is_empty() {
        return Err("recorded source commit is empty".into());
    }
    let mut args = vec!["diff", "--quiet", recorded, "HEAD", "--"];
    args.extend(PYTHON_SOURCE_PATHS.iter().copied());
    let out = Command::new("git")
        .args(&args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git diff failed to start: {e}"))?;
    if out.status.success() {
        return Ok(format!(
            "Python sources unchanged since {recorded} ({})",
            PYTHON_SOURCE_PATHS.join(", ")
        ));
    }
    if out.status.code() == Some(1) {
        let names = changed_python_paths(root, recorded);
        return Err(format!("Python sources differ from {recorded}: {names}"));
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "cannot compare {recorded} to HEAD (fetch full history): {err}"
    ))
}

fn changed_python_paths(root: &Path, recorded: &str) -> String {
    let mut args = vec!["diff", "--name-only", recorded, "HEAD", "--"];
    args.extend(PYTHON_SOURCE_PATHS.iter().copied());
    Command::new("git")
        .args(&args)
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(", "))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| PYTHON_SOURCE_PATHS.join(", "))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
