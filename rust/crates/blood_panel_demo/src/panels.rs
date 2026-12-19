// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Load and validate synthetic panel CSVs (long format: patient_id,sex,visit_date,analyte,value).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};

use crate::analytes::{MAX_VALUE, MEASURED, SEXES};

pub const SAMPLE_CSV: &str = include_str!("../../../../blood_panel_demo/data/synthetic_panels.csv");
pub const FIELDS: [&str; 5] = ["patient_id", "sex", "visit_date", "analyte", "value"];
pub const MAX_BYTES: u64 = 1_000_000;
pub const MAX_ROWS: usize = 20_000;

#[derive(Clone, Debug)]
pub struct Visit {
    pub patient: String,
    pub sex: String,
    pub date: String,
    pub values: IndexMap<String, f64>,
}

impl Visit {
    pub fn to_value(&self) -> Value {
        let mut vals = Map::new();
        for (k, v) in &self.values {
            vals.insert(k.clone(), json!(v));
        }
        json!({
            "patient": self.patient,
            "sex": self.sex,
            "date": self.date,
            "values": vals,
        })
    }
}

fn pid_ok(pid: &str) -> bool {
    Regex::new(r"^[A-Za-z0-9_-]{1,32}$")
        .expect("pid")
        .is_match(pid)
}

fn iso_date(d: &str) -> bool {
    // Python 3.11+ date.fromisoformat accepts YYYY-MM-DD and YYYYMMDD.
    if let Some(c) = Regex::new(r"^(\d{4})-(\d{2})-(\d{2})$")
        .expect("date")
        .captures(d)
    {
        return valid_ymd(&c[1], &c[2], &c[3]);
    }
    if let Some(c) = Regex::new(r"^(\d{4})(\d{2})(\d{2})$")
        .expect("compact")
        .captures(d)
    {
        return valid_ymd(&c[1], &c[2], &c[3]);
    }
    false
}

fn valid_ymd(y: &str, m: &str, day: &str) -> bool {
    let y: i32 = y.parse().unwrap_or(0);
    let m: u32 = m.parse().unwrap_or(0);
    let day: u32 = day.parse().unwrap_or(0);
    if !(1..=12).contains(&m) || day == 0 {
        return false;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mdays = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    day <= mdays[(m - 1) as usize]
}

pub fn sample_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../blood_panel_demo/data/synthetic_panels.csv")
}

pub fn load_panels(path: &str) -> Result<Vec<Visit>, String> {
    if path == "sample" {
        return parse_csv_text(SAMPLE_CSV, "synthetic_panels.csv");
    }
    let p = Path::new(path);
    let meta = fs::metadata(p).map_err(|e| {
        let strerror = match e.kind() {
            std::io::ErrorKind::NotFound => "No such file or directory",
            std::io::ErrorKind::PermissionDenied => "Permission denied",
            _ => "I/O error",
        };
        format!("cannot read {}: {strerror}", p.display())
    })?;
    if meta.len() > MAX_BYTES {
        return Err(format!(
            "{}: file larger than {MAX_BYTES} bytes",
            p.file_name().and_then(|s| s.to_str()).unwrap_or(path)
        ));
    }
    let text = fs::read_to_string(p).map_err(|e| {
        let strerror = match e.kind() {
            std::io::ErrorKind::NotFound => "No such file or directory",
            std::io::ErrorKind::PermissionDenied => "Permission denied",
            _ => "I/O error",
        };
        format!("cannot read {}: {strerror}", p.display())
    })?;
    parse_csv_text(
        &text,
        p.file_name().and_then(|s| s.to_str()).unwrap_or(path),
    )
}

fn parse_csv_text(text: &str, _name: &str) -> Result<Vec<Visit>, String> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = rdr
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    if headers != FIELDS {
        return Err(format!("CSV header must be exactly: {}", FIELDS.join(",")));
    }
    let mut visits: IndexMap<(String, String), Visit> = IndexMap::new();
    let mut sexes: HashMap<String, String> = HashMap::new();
    for (idx, rec) in rdr.records().enumerate() {
        let n = idx + 2;
        if n > MAX_ROWS {
            return Err(format!("more than {MAX_ROWS} rows"));
        }
        let rec = rec.map_err(|e| e.to_string())?;
        let field = |i: usize| rec.get(i).unwrap_or("").to_string();
        let pid = field(0);
        let sex = field(1);
        let d = field(2);
        let code = field(3);
        let raw = field(4);
        if !pid_ok(&pid) {
            return Err(format!("line {n}: bad patient_id"));
        }
        if !SEXES.contains(&sex.as_str()) {
            return Err(format!("line {n}: sex must be one of ('F', 'M')"));
        }
        if let Some(prev) = sexes.get(&pid) {
            if prev != &sex {
                return Err(format!("line {n}: sex changes for {pid}"));
            }
        } else {
            sexes.insert(pid.clone(), sex.clone());
        }
        if !iso_date(&d) {
            return Err(format!("line {n}: visit_date must be YYYY-MM-DD"));
        }
        if !MEASURED.contains(&code.as_str()) {
            let shown: String = code.chars().take(12).collect();
            return Err(format!("line {n}: unknown analyte {shown:?}"));
        }
        let v: f64 = raw
            .parse()
            .map_err(|_| format!("line {n}: value is not a number"))?;
        if !v.is_finite() || !(0.0..=MAX_VALUE).contains(&v) {
            return Err(format!("line {n}: value out of bounds"));
        }
        let key = (pid.clone(), d.clone());
        let vis = visits.entry(key).or_insert_with(|| Visit {
            patient: pid.clone(),
            sex: sex.clone(),
            date: d.clone(),
            values: IndexMap::new(),
        });
        if vis.values.contains_key(&code) {
            return Err(format!("line {n}: duplicate {code} for {pid} {d}"));
        }
        vis.values.insert(code, v);
    }
    if visits.is_empty() {
        return Err("no data rows".into());
    }
    let mut keys: Vec<_> = visits.keys().cloned().collect();
    keys.sort();
    Ok(keys
        .into_iter()
        .map(|k| visits.shift_remove(&k).unwrap())
        .collect())
}
