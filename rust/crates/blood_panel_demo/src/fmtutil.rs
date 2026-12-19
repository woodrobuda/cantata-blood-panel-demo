// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Python-compatible formatting helpers used by the text report.

/// Match CPython `format(value, 'g')` with the default precision of 6.
pub fn py_g(value: f64) -> String {
    if !value.is_finite() {
        return format!("{value}");
    }
    if value == 0.0 {
        return "0".into();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let x = value.abs();
    let sci = format!("{x:.5e}");
    let (mant, exp_s) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp_s.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let mut m = mant.to_string();
        if m.contains('.') {
            while m.ends_with('0') {
                m.pop();
            }
            if m.ends_with('.') {
                m.pop();
            }
        }
        let exp_fmt = if exp >= 0 {
            format!("e+{exp:02}")
        } else {
            format!("e-{:02}", -exp)
        };
        return format!("{sign}{m}{exp_fmt}");
    }
    let decimals = (5 - exp).max(0) as usize;
    let mut s = format!("{x:.decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    format!("{sign}{s}")
}

/// Python `json.dumps(..., indent=1)` number and layout helper.
pub fn python_indent1(v: &serde_json::Value) -> String {
    let pretty = serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into());
    pretty
        .lines()
        .map(|line| {
            let spaces = line.chars().take_while(|c| *c == ' ').count();
            let rest = &line[spaces..];
            format!("{}{rest}", " ".repeat(spaces / 2))
        })
        .collect::<Vec<_>>()
        .join("\n")
}
