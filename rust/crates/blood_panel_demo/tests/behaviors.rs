// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Behaviors checked by the Python test suite.

use std::fs;
use std::process::Command;

use blood_panel_demo::analytes::{analyte, analytes, MEASURED};
use blood_panel_demo::glyphs::{Delta, Derived, Flag, Glyph, Source, STATUS};
use blood_panel_demo::panels::{load_panels, SAMPLE_CSV};
use blood_panel_demo::report::format_report;
use blood_panel_demo::runtime::{build_registry, workspace_file, PanelPipeline, WORKSPACE_TEXT};
use blood_panel_demo::server;
use blood_panel_demo::DISCLAIMER;
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};

fn run() -> PanelPipeline {
    let mut p = PanelPipeline::new().unwrap();
    p.run(&load_panels("sample").unwrap()).unwrap();
    p
}

fn mk(sex: &str, hgb: f64) -> Value {
    json!({"patient": "P", "sex": sex, "date": "2025-01-01", "values": {"HGB": hgb}})
}

fn step_flag(sex: &str, hgb: f64) -> Value {
    let mut f = Flag::new(Map::new()).unwrap();
    let mut inputs = IndexMap::new();
    inputs.insert("i".into(), mk(sex, hgb));
    f.step(&inputs).unwrap()["o"].clone()
}

#[test]
fn sample_is_synthetic_and_complete() {
    let v = load_panels("sample").unwrap();
    let ids: std::collections::BTreeSet<_> = v.iter().map(|x| x.patient.clone()).collect();
    assert_eq!(
        ids,
        ["SYNTH-A", "SYNTH-B", "SYNTH-C"]
            .into_iter()
            .map(str::to_string)
            .collect()
    );
    for visit in &v {
        let keys: std::collections::BTreeSet<_> = visit.values.keys().cloned().collect();
        let measured: std::collections::BTreeSet<_> =
            MEASURED.iter().map(|s| s.to_string()).collect();
        assert_eq!(keys, measured);
    }
    assert_eq!(v.len(), 14);
}

#[test]
fn pipeline_deterministic_and_matches_direct_glyph_math() {
    let a = run().snapshot();
    let b = run().snapshot();
    assert_eq!(a, b);
    let mut flag = Flag::new({
        let mut m = Map::new();
        m.insert("margin".into(), json!(0.1));
        m
    })
    .unwrap();
    let mut delta = Delta::new({
        let mut m = Map::new();
        m.insert("steady".into(), json!(2));
        m
    })
    .unwrap();
    let mut derived = Derived::new(Map::new());
    let mut last = None;
    for visit in load_panels("sample").unwrap() {
        let mut d_in = IndexMap::new();
        d_in.insert("i".into(), visit.to_value());
        let derived_out = derived.step(&d_in).unwrap()["o"].clone();
        let mut f_in = IndexMap::new();
        f_in.insert("i".into(), derived_out);
        let f = flag.step(&f_in).unwrap()["o"].clone();
        let mut del_in = IndexMap::new();
        del_in.insert("flags".into(), f.clone());
        let d = delta.step(&del_in).unwrap()["o"].clone();
        if visit.patient == "SYNTH-B" {
            last = Some((f, d));
        }
    }
    let snap = a["patients"]["SYNTH-B"].as_array().unwrap().last().unwrap()["analytes"]
        .as_object()
        .unwrap()
        .clone();
    let (f, d) = last.unwrap();
    for (code, rec) in snap {
        assert_eq!(rec["status"], f["flags"][&code]["status"]);
        assert_eq!(rec["direction"], d["deltas"][&code]["direction"]);
    }
}

#[test]
fn flag_status_and_sex_specific_range() {
    assert_eq!(step_flag("F", 13.0)["flags"]["HGB"]["status"], STATUS[1]);
    assert_eq!(step_flag("M", 13.0)["flags"]["HGB"]["status"], STATUS[0]);
    assert_eq!(step_flag("F", 16.0)["flags"]["HGB"]["status"], STATUS[2]);
    let edge = step_flag("F", 12.1);
    assert_eq!(edge["flags"]["HGB"]["status"], STATUS[1]);
    assert_eq!(edge["flags"]["HGB"]["near_edge"], true);
    assert_eq!(step_flag("F", 12.0)["flags"]["HGB"]["status"], STATUS[1]);
}

#[test]
fn derived_values() {
    let mut derived = Derived::new(Map::new());
    let mut inputs = IndexMap::new();
    inputs.insert(
        "i".into(),
        json!({"values": {"NA": 140, "CL": 103, "CO2": 25, "BUN": 14, "CREAT": 0.7}}),
    );
    let v = derived.step(&inputs).unwrap()["o"]["values"].clone();
    assert_eq!(v["AGAP"].as_f64().unwrap(), 12.0);
    assert!((v["BUNCR"].as_f64().unwrap() - 20.0).abs() < 1e-9);
}

#[test]
fn delta_trend_and_streak() {
    let snap = run().snapshot();
    let glu: Vec<_> = snap["patients"]["SYNTH-A"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["analytes"]["GLU"].clone())
        .collect();
    assert_eq!(glu[0]["direction"], "first visit");
    assert!(glu[0]["pct"].is_null());
    let last = glu.last().unwrap();
    assert_eq!(last["status"], STATUS[2]);
    assert_eq!(last["direction"], "up");
    assert!(last["streak"].as_i64().unwrap() >= 2);
    let k: Vec<_> = snap["patients"]["SYNTH-C"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["analytes"]["K"]["status"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(k, vec![STATUS[1], STATUS[1], STATUS[2], STATUS[1]]);
    let hgb = &snap["patients"]["SYNTH-B"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["analytes"]["HGB"];
    assert_eq!(hgb["status"], STATUS[0]);
    assert_eq!(hgb["direction"], "down");
}

#[test]
fn patients_do_not_leak_state() {
    let snap = run().snapshot();
    for recs in snap["patients"].as_object().unwrap().values() {
        assert_eq!(recs[0]["analytes"]["GLU"]["direction"], "first visit");
    }
}

#[test]
fn param_validation() {
    let mut m = Map::new();
    m.insert("margin".into(), json!(5));
    assert!(Flag::new(m).is_err());
    let mut m = Map::new();
    m.insert("steady".into(), json!(-1));
    assert!(Delta::new(m).is_err());
    let mut m = Map::new();
    m.insert("margin".into(), json!(true));
    assert!(Flag::new(m).is_err());
}

#[test]
fn workspace_rejects_foreign_glyphs() {
    let dir = std::env::temp_dir().join(format!("bpd-wk-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let wk = dir.join("w.wk");
    fs::write(
        &wk,
        format!("{WORKSPACE_TEXT}\nGlyph:DATAMANIP:kadd:9:0:0::kadd\n"),
    )
    .unwrap();
    assert!(PanelPipeline::from_path(&wk).is_err());
}

#[test]
fn registry_ops_not_callable_unbound() {
    let err = build_registry().call_unbound("LABS", "lflag").unwrap_err();
    assert!(err.contains("must be bound"), "{err}");
}

const HDR: &str = "patient_id,sex,visit_date,analyte,value\n";

#[test]
fn csv_validation() {
    let bodies = [
        "bad id!,F,2025-01-01,HGB,13\n",
        "P1,X,2025-01-01,HGB,13\n",
        "P1,F,01/01/2025,HGB,13\n",
        "P1,F,2025-01-01,XYZ,13\n",
        "P1,F,2025-01-01,HGB,abc\n",
        "P1,F,2025-01-01,HGB,nan\n",
        "P1,F,2025-01-01,HGB,-1\n",
        "P1,F,2025-01-01,AGAP,5\n",
        "P1,F,2025-01-01,HGB,13\nP1,F,2025-01-01,HGB,14\n",
        "P1,F,2025-01-01,HGB,13\nP1,M,2025-02-01,HGB,14\n",
        "",
    ];
    for body in bodies {
        let dir =
            std::env::temp_dir().join(format!("bpd-csv-{}-{}", std::process::id(), body.len()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.csv");
        fs::write(&f, format!("{HDR}{body}")).unwrap();
        assert!(load_panels(f.to_str().unwrap()).is_err(), "{body}");
    }
}

#[test]
fn csv_header_size_and_missing() {
    let dir = std::env::temp_dir().join(format!("bpd-hdr-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let f = dir.join("x.csv");
    fs::write(&f, "a,b\n1,2\n").unwrap();
    assert!(load_panels(f.to_str().unwrap()).is_err());
    fs::write(
        &f,
        format!("{HDR}P1,F,2025-01-01,HGB,13\n{}", "#".repeat(1_000_001)),
    )
    .unwrap();
    assert!(load_panels(f.to_str().unwrap()).is_err());
    assert!(load_panels(dir.join("missing.csv").to_str().unwrap()).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn server_localhost_only_and_read_only() {
    let snap = run().snapshot();
    let addr = server::serve(snap, 0).await.unwrap();
    assert_eq!(addr.ip().to_string(), "127.0.0.1");
    let base = format!("http://127.0.0.1:{}", addr.port());
    reqwest_get(&base).await;
}

async fn reqwest_get(base: &str) -> () {
    // Use a tiny std HTTP client to avoid adding reqwest to the library crate.
    let url = format!("{base}/api/state");
    let body = http_get(&url).unwrap();
    let json_body = decode_http_body(&body.0, &body.1);
    let data: Value = serde_json::from_str(&json_body).unwrap();
    assert!(body.0.contains("default-src 'self'"));
    assert!(!body.0.contains("unsafe-inline"));
    assert_eq!(data["disclaimer"], DISCLAIMER);
    assert_eq!(data["patients"].as_object().unwrap().len(), 3);
    let page = http_get(&format!("{base}/")).unwrap();
    let page_body = decode_http_body(&page.0, &page.1);
    assert!(page_body.contains("NOT MEDICAL ADVICE"));
    assert!(page_body.contains("app.js"));
    for bad in ["/../../etc/passwd", "/api/other"] {
        let resp = http_status(&format!("{base}{bad}")).unwrap();
        assert!(resp >= 400, "{bad} {resp}");
    }
    let post = http_post(&format!("{base}/api/state")).unwrap();
    assert!(post == 405 || post == 501, "{post}");
}

fn decode_http_body(head: &str, body: &str) -> String {
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = String::new();
        let mut rest = body;
        while let Some((size_line, after)) = rest.split_once("\r\n") {
            let size = usize::from_str_radix(size_line.trim(), 16).unwrap_or(0);
            if size == 0 {
                break;
            }
            if after.len() < size {
                out.push_str(after);
                break;
            }
            out.push_str(&after[..size]);
            rest = after[size..].strip_prefix("\r\n").unwrap_or(&after[size..]);
        }
        out
    } else {
        body.to_string()
    }
}

fn http_get(url: &str) -> Result<(String, String), String> {
    let parsed = url.strip_prefix("http://").unwrap();
    let (hostport, path) = parsed.split_once('/').unwrap_or((parsed, ""));
    let path = if path.is_empty() {
        "/".to_string()
    } else {
        format!("/{path}")
    };
    let mut stream = std::net::TcpStream::connect(hostport).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();
    stream
        .set_write_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();
    use std::io::{Read, Write};
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    Ok((head.to_string(), body.to_string()))
}

fn http_status(url: &str) -> Result<u16, String> {
    let (head, _) = http_get(url)?;
    let code = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(code)
}

fn http_post(url: &str) -> Result<u16, String> {
    let parsed = url.strip_prefix("http://").unwrap();
    let (hostport, path) = parsed.split_once('/').unwrap();
    let path = format!("/{path}");
    let mut stream = std::net::TcpStream::connect(hostport).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();
    use std::io::{Read, Write};
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {hostport}\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx"
    )
    .unwrap();
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let buf = String::from_utf8_lossy(&buf);
    let code = buf
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(code)
}

#[test]
fn cli_report_wording_from_library() {
    let snap = run().snapshot();
    let out = format_report(&snap, None);
    assert!(out.contains("NOT MEDICAL ADVICE"));
    assert!(out.contains("SYNTH-B"));
    assert!(out.trim_end().ends_with("Not medical advice."));
    let filtered = format_report(&snap, Some("SYNTH-C"));
    assert!(!filtered.contains("SYNTH-A"));
}

#[test]
fn outputs_use_no_diagnostic_language() {
    let snap = serde_json::to_string(&run().snapshot())
        .unwrap()
        .replace(DISCLAIMER, "");
    let forbidden = Regex::new(
        r"(?i)\b(diagnos(is|e|es|ed)|you have|disease|cancer|anemi|diabet|kidney failure|treat(ment)? with|abnormal|critical|prescrib)",
    )
    .unwrap();
    assert!(!forbidden.is_match(&snap), "{snap}");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let ui = format!(
        "{} {}",
        fs::read_to_string(root.join("blood_panel_demo/static/index.html")).unwrap(),
        fs::read_to_string(root.join("blood_panel_demo/static/app.js")).unwrap()
    );
    let stripped = Regex::new(r"does not diagnose[^.]*\.")
        .unwrap()
        .replace_all(&ui, "");
    assert!(!forbidden.is_match(&stripped));
    for a in analytes().values() {
        assert!(!forbidden.is_match(a.name));
    }
}

#[test]
fn disclaimer_present() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    assert!(Regex::new(r"(?i)not medical advice")
        .unwrap()
        .is_match(&readme));
    let ui = fs::read_to_string(root.join("blood_panel_demo/static/index.html")).unwrap();
    assert!(ui.contains("NOT MEDICAL ADVICE"));
    assert!(DISCLAIMER.contains("NOT MEDICAL ADVICE"));
}

#[test]
fn fixture_ids_are_obviously_fake_and_unidentifying() {
    let text = SAMPLE_CSV;
    let ids: std::collections::BTreeSet<_> = Regex::new(r"(?m)^(\S+?),")
        .unwrap()
        .captures_iter(text)
        .map(|c| c[1].to_string())
        .collect();
    assert_eq!(
        ids,
        ["patient_id", "SYNTH-A", "SYNTH-B", "SYNTH-C"]
            .into_iter()
            .map(str::to_string)
            .collect()
    );
    assert!(!Regex::new(r"@|\d{3}-\d{2}-\d{4}").unwrap().is_match(text));
}

#[test]
fn fixture_generator_reproduces_committed_csv() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = std::env::temp_dir().join(format!("bpd-fix-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let out = dir.join("o.csv");
    let script = format!(
        "import importlib.util, pathlib\n\
         spec = importlib.util.spec_from_file_location('gen', r'{}')\n\
         gen = importlib.util.module_from_spec(spec); spec.loader.exec_module(gen)\n\
         gen.OUT = pathlib.Path(r'{}'); gen.main()\n",
        root.join("scripts/generate_fixtures.py").display(),
        out.display()
    );
    let status = Command::new("python3")
        .arg("-c")
        .arg(script)
        .status()
        .expect("python3");
    assert!(status.success());
    assert_eq!(fs::read_to_string(&out).unwrap(), SAMPLE_CSV);
}

#[test]
fn workspace_file_exists() {
    assert!(workspace_file().exists());
    let _ = Source::new(Map::new());
    let _ = analyte("HGB");
}
