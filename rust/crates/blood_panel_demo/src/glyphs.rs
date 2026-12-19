// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Stateful analysis glyphs (toolbox LABS). One *visit* per tick.
//!
//! A visit is `{"patient","sex","date","values":{code: number}}`. Glyphs only
//! describe where a value sits relative to an illustrative reference range
//! (`below range` / `within range` / `above range`) and how it moved since
//! the previous visit. They never interpret results medically.
//! NOT MEDICAL ADVICE.

use std::collections::{HashMap, VecDeque};

use indexmap::IndexMap;
use serde_json::{json, Map, Value};

use crate::analytes::{analyte, analytes};
use crate::DISCLAIMER;

pub const STATUS: [&str; 3] = ["below range", "within range", "above range"];
pub const DIRECTIONS: [&str; 4] = ["up", "down", "steady", "first visit"];
pub const MAX_PATIENTS: usize = 500;

pub fn param(
    params: &Map<String, Value>,
    key: &str,
    default: f64,
    lo: f64,
    hi: f64,
) -> Result<f64, String> {
    let v = params.get(key).cloned().unwrap_or(json!(default));
    if v.is_boolean() {
        return Err(format!("-{key} must be a number between {lo} and {hi}"));
    }
    let n = match v {
        Value::Number(num) => num.as_f64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    };
    match n {
        Some(x) if (lo..=hi).contains(&x) => Ok(x),
        _ => Err(format!("-{key} must be a number between {lo} and {hi}")),
    }
}

pub trait Glyph {
    fn inputs(&self) -> &'static [&'static str];
    fn outputs(&self) -> &'static [&'static str];
    fn step(&mut self, inputs: &IndexMap<String, Value>)
        -> Result<IndexMap<String, Value>, String>;
    fn as_source(&mut self) -> Option<&mut Source> {
        None
    }
    fn as_chart(&mut self) -> Option<&mut ChartSink> {
        None
    }
    fn as_chart_ref(&self) -> Option<&ChartSink> {
        None
    }
}

pub struct Source {
    pub current: Option<Value>,
}

impl Source {
    pub fn new(_params: Map<String, Value>) -> Self {
        Self { current: None }
    }
}

impl Glyph for Source {
    fn inputs(&self) -> &'static [&'static str] {
        &[]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &["o"]
    }
    fn step(
        &mut self,
        _inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let Some(cur) = self.current.clone() else {
            return Err("source has no visit loaded".into());
        };
        let mut out = IndexMap::new();
        out.insert("o".into(), cur);
        Ok(out)
    }
    fn as_source(&mut self) -> Option<&mut Source> {
        Some(self)
    }
}

pub struct Derived;

impl Derived {
    pub fn new(_params: Map<String, Value>) -> Self {
        Self
    }
}

impl Glyph for Derived {
    fn inputs(&self) -> &'static [&'static str] {
        &["i"]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &["o"]
    }
    fn step(
        &mut self,
        inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let visit = inputs.get("i").cloned().unwrap_or(Value::Null);
        let mut values = visit
            .get("values")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let num = |k: &str| values.get(k).and_then(|x| x.as_f64());
        let na = num("NA");
        let cl = num("CL");
        let co2 = num("CO2");
        let bun = num("BUN");
        let creat = num("CREAT");
        if let (Some(na), Some(cl), Some(co2)) = (na, cl, co2) {
            values.insert("AGAP".into(), json!(na - cl - co2));
        }
        if let (Some(bun), Some(creat)) = (bun, creat) {
            if creat != 0.0 {
                values.insert("BUNCR".into(), json!(bun / creat));
            }
        }
        let mut out_visit = visit.as_object().cloned().unwrap_or_default();
        out_visit.insert("values".into(), Value::Object(values));
        let mut out = IndexMap::new();
        out.insert("o".into(), Value::Object(out_visit));
        Ok(out)
    }
}

pub struct Flag {
    pub margin: f64,
}

impl Flag {
    pub fn new(params: Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            margin: param(&params, "margin", 0.10, 0.0, 0.5)?,
        })
    }
}

impl Glyph for Flag {
    fn inputs(&self) -> &'static [&'static str] {
        &["i"]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &["o"]
    }
    fn step(
        &mut self,
        inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let visit = inputs.get("i").cloned().unwrap_or(Value::Null);
        let sex = visit.get("sex").and_then(|s| s.as_str()).unwrap_or("");
        let values = visit
            .get("values")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let mut flags = Map::new();
        for (code, val) in &values {
            let val = val.as_f64().unwrap_or(0.0);
            let a = analyte(code).ok_or_else(|| format!("unknown analyte {code}"))?;
            let (lo, hi) = a.range_for(sex);
            let width = hi - lo;
            let pos = (val - lo) / width;
            let status = if val < lo {
                STATUS[0]
            } else if val > hi {
                STATUS[2]
            } else {
                STATUS[1]
            };
            flags.insert(
                code.clone(),
                json!({
                    "value": val,
                    "low": lo,
                    "high": hi,
                    "status": status,
                    "pos": pos,
                    "near_edge": status == STATUS[1] && (pos < self.margin || pos > 1.0 - self.margin),
                }),
            );
        }
        let mut out = IndexMap::new();
        out.insert(
            "o".into(),
            json!({
                "patient": visit.get("patient"),
                "sex": visit.get("sex"),
                "date": visit.get("date"),
                "flags": flags,
            }),
        );
        Ok(out)
    }
}

#[derive(Clone)]
struct Prev {
    value: f64,
    streak: i64,
}

pub struct Delta {
    pub steady: f64,
    prev: HashMap<String, HashMap<String, Prev>>,
}

impl Delta {
    pub fn new(params: Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            steady: param(&params, "steady", 2.0, 0.0, 50.0)?,
            prev: HashMap::new(),
        })
    }
}

impl Glyph for Delta {
    fn inputs(&self) -> &'static [&'static str] {
        &["flags"]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &["o"]
    }
    fn step(
        &mut self,
        inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let f = inputs.get("flags").cloned().unwrap_or(Value::Null);
        let pid = f
            .get("patient")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        if !self.prev.contains_key(&pid) && self.prev.len() >= MAX_PATIENTS {
            return Err("too many patients".into());
        }
        let before = self.prev.get(&pid).cloned().unwrap_or_default();
        let flags = f
            .get("flags")
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default();
        let mut out_deltas = Map::new();
        let mut stored = HashMap::new();
        for (code, cur) in &flags {
            let val = cur.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let status = cur.get("status").and_then(|x| x.as_str()).unwrap_or("");
            let outside = status != STATUS[1];
            let rec = if let Some(p) = before.get(code) {
                let change = val - p.value;
                let pct = if p.value != 0.0 {
                    100.0 * change / p.value
                } else {
                    0.0
                };
                let direction = if pct.abs() <= self.steady {
                    DIRECTIONS[2]
                } else if change > 0.0 {
                    DIRECTIONS[0]
                } else {
                    DIRECTIONS[1]
                };
                let streak = if outside { p.streak + 1 } else { 0 };
                json!({
                    "change": change,
                    "pct": pct,
                    "direction": direction,
                    "streak": streak,
                })
            } else {
                json!({
                    "change": Value::Null,
                    "pct": Value::Null,
                    "direction": DIRECTIONS[3],
                    "streak": if outside { 1 } else { 0 },
                })
            };
            let streak = rec.get("streak").and_then(|x| x.as_i64()).unwrap_or(0);
            stored.insert(code.clone(), Prev { value: val, streak });
            out_deltas.insert(code.clone(), rec);
        }
        self.prev.insert(pid.clone(), stored);
        let mut out = IndexMap::new();
        out.insert(
            "o".into(),
            json!({
                "patient": pid,
                "date": f.get("date"),
                "deltas": out_deltas,
            }),
        );
        Ok(out)
    }
}

pub struct Summary;

impl Summary {
    pub fn new(_params: Map<String, Value>) -> Self {
        Self
    }
}

impl Glyph for Summary {
    fn inputs(&self) -> &'static [&'static str] {
        &["flags", "deltas"]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &["o"]
    }
    fn step(
        &mut self,
        inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let flags = inputs.get("flags").cloned().unwrap_or(Value::Null);
        let deltas = inputs.get("deltas").cloned().unwrap_or(Value::Null);
        let mut counts = Map::new();
        for s in STATUS {
            counts.insert(s.into(), json!(0));
        }
        let mut outside = Vec::new();
        let flag_map = flags
            .get("flags")
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default();
        let delta_map = deltas
            .get("deltas")
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default();
        for (code, fl) in &flag_map {
            let status = fl.get("status").and_then(|x| x.as_str()).unwrap_or("");
            if let Some(n) = counts.get_mut(status) {
                *n = json!(n.as_i64().unwrap_or(0) + 1);
            }
            if status != STATUS[1] {
                let streak = delta_map
                    .get(code)
                    .and_then(|d| d.get("streak"))
                    .cloned()
                    .unwrap_or(json!(0));
                outside.push(json!({"code": code, "status": status, "streak": streak}));
            }
        }
        let mut out = IndexMap::new();
        out.insert(
            "o".into(),
            json!({
                "counts": counts,
                "outside": outside,
                "total": flag_map.len(),
            }),
        );
        Ok(out)
    }
}

pub struct ChartSink {
    pub maxlen: usize,
    pub records: VecDeque<Value>,
}

impl ChartSink {
    pub fn new(params: Map<String, Value>) -> Result<Self, String> {
        let maxlen = param(&params, "maxlen", 2000.0, 1.0, 20000.0)? as usize;
        Ok(Self {
            maxlen,
            records: VecDeque::new(),
        })
    }

    pub fn snapshot(&self) -> Value {
        let mut patients = Map::new();
        for r in &self.records {
            let pid = r
                .get("patient")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            patients
                .entry(pid)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(r.clone());
        }
        let mut meta = Map::new();
        for (code, a) in analytes() {
            meta.insert(
                (*code).into(),
                json!({
                    "name": a.name,
                    "unit": a.unit,
                    "group": a.group,
                    "decimals": a.decimals,
                    "derived": a.derived,
                }),
            );
        }
        json!({
            "disclaimer": DISCLAIMER,
            "analytes": meta,
            "patients": patients,
        })
    }
}

impl Glyph for ChartSink {
    fn inputs(&self) -> &'static [&'static str] {
        &["visit", "flags", "deltas", "summary"]
    }
    fn outputs(&self) -> &'static [&'static str] {
        &[]
    }
    fn step(
        &mut self,
        inputs: &IndexMap<String, Value>,
    ) -> Result<IndexMap<String, Value>, String> {
        let v = inputs.get("visit").cloned().unwrap_or(Value::Null);
        let f = inputs.get("flags").cloned().unwrap_or(Value::Null);
        let d = inputs.get("deltas").cloned().unwrap_or(Value::Null);
        let s = inputs.get("summary").cloned().unwrap_or(Value::Null);
        let flags = f
            .get("flags")
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default();
        let deltas = d
            .get("deltas")
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default();
        let mut rec_analytes = Map::new();
        for (code, fl) in &flags {
            let mut merged = fl.as_object().cloned().unwrap_or_default();
            if let Some(delta) = deltas.get(code).and_then(|x| x.as_object()) {
                for (k, val) in delta {
                    merged.insert(k.clone(), val.clone());
                }
            }
            rec_analytes.insert(code.clone(), Value::Object(merged));
        }
        let rec = json!({
            "patient": v.get("patient"),
            "sex": v.get("sex"),
            "date": v.get("date"),
            "analytes": rec_analytes,
            "summary": s,
        });
        if self.records.len() == self.maxlen {
            self.records.pop_front();
        }
        self.records.push_back(rec);
        Ok(IndexMap::new())
    }
    fn as_chart(&mut self) -> Option<&mut ChartSink> {
        Some(self)
    }
    fn as_chart_ref(&self) -> Option<&ChartSink> {
        Some(self)
    }
}

pub fn glyph_ports(oname: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match oname {
        "lsource" => Some((&[], &["o"])),
        "lderived" => Some((&["i"], &["o"])),
        "lflag" => Some((&["i"], &["o"])),
        "ldelta" => Some((&["flags"], &["o"])),
        "lsummary" => Some((&["flags", "deltas"], &["o"])),
        "lchart" => Some((&["visit", "flags", "deltas", "summary"], &[])),
        _ => None,
    }
}

pub fn make_glyph(oname: &str, params: Map<String, Value>) -> Result<Box<dyn Glyph>, String> {
    match oname {
        "lsource" => Ok(Box::new(Source::new(params))),
        "lderived" => Ok(Box::new(Derived::new(params))),
        "lflag" => Ok(Box::new(Flag::new(params)?)),
        "ldelta" => Ok(Box::new(Delta::new(params)?)),
        "lsummary" => Ok(Box::new(Summary::new(params))),
        "lchart" => Ok(Box::new(ChartSink::new(params)?)),
        other => Err(format!("unknown glyph {other}")),
    }
}

pub const GLYPH_NAMES: &[&str] = &[
    "lsource", "lderived", "lflag", "ldelta", "lsummary", "lchart",
];
