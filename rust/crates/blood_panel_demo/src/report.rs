// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Text report matching Python `format_report`.

use serde_json::Value;

use crate::fmtutil::py_g;
use crate::DISCLAIMER;

pub fn format_report(snap: &Value, patient: Option<&str>) -> String {
    let mut out = vec![DISCLAIMER.to_string(), String::new()];
    if let Some(patients) = snap.get("patients").and_then(|p| p.as_object()) {
        for (pid, recs) in patients {
            if patient.is_some_and(|p| p != pid) {
                continue;
            }
            let recs = recs.as_array().cloned().unwrap_or_default();
            if recs.is_empty() {
                continue;
            }
            let sex = recs[0].get("sex").and_then(|s| s.as_str()).unwrap_or("");
            out.push(format!(
                "== {pid} ({sex}), {} synthetic visits ==",
                recs.len()
            ));
            let last = recs.last().unwrap();
            let date = last.get("date").and_then(|s| s.as_str()).unwrap_or("");
            let counts = last
                .pointer("/summary/counts")
                .and_then(|c| c.as_object())
                .cloned()
                .unwrap_or_default();
            let count_txt = counts
                .iter()
                .map(|(s, n)| format!("{} {s}", n.as_i64().unwrap_or(0)))
                .collect::<Vec<_>>()
                .join(", ");
            out.push(format!("latest visit {date}: {count_txt}"));
            if let Some(analytes) = last.get("analytes").and_then(|a| a.as_object()) {
                for (code, a) in analytes {
                    let meta = snap
                        .get("analytes")
                        .and_then(|m| m.get(code))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let status = a.get("status").and_then(|s| s.as_str()).unwrap_or("");
                    let mark = match status {
                        "below range" => "v",
                        "above range" => "^",
                        _ => " ",
                    };
                    let name = meta.get("name").and_then(|s| s.as_str()).unwrap_or(code);
                    let unit = meta.get("unit").and_then(|s| s.as_str()).unwrap_or("");
                    let decimals =
                        meta.get("decimals").and_then(|d| d.as_u64()).unwrap_or(1) as usize;
                    let value = a.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let low = a.get("low").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let high = a.get("high").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let direction = a.get("direction").and_then(|s| s.as_str()).unwrap_or("");
                    let pct = a.get("pct").and_then(|v| v.as_f64());
                    let arrow = match direction {
                        "up" => "+",
                        "down" => "-",
                        _ => "=",
                    };
                    let d = match pct {
                        None => String::new(),
                        Some(p) => format!(" ({arrow}{:.1}% vs previous)", p.abs()),
                    };
                    let value_txt = format!("{value:>8.decimals$}");
                    out.push(format!(
                        "  {mark} {name:<28} {value_txt} {unit:<8} [{}-{}] {status}{d}",
                        py_g(low),
                        py_g(high)
                    ));
                }
            }
            out.push(String::new());
        }
    }
    out.push("Not medical advice.".into());
    out.join("\n")
}
