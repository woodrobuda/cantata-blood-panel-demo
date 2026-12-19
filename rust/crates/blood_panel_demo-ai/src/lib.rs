// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Advisory features for the educational synthetic blood-panel demo.
//! Each one returns a proposal a person must approve. With AI disabled, these
//! functions return [`AiError::Disabled`] and do not call a model.
//!
//! NOT MEDICAL ADVICE. Synthetic data only.

#![forbid(unsafe_code)]

use std::sync::Arc;

use ai_access::backend::ChatBackend;
use ai_access::chat::run_chat;
use ai_access::config::AiConfig;
use ai_access::error::AiError;
use ai_access::proposal::Proposal;
use ai_access::tools::{Tool, ToolRegistry};
use blood_panel_demo::panels::load_panels;
use blood_panel_demo::runtime::{PanelPipeline, WORKSPACE_TEXT};
use blood_panel_demo::workspace::parse_workspace_text;
use blood_panel_demo::DISCLAIMER;
use serde_json::{json, Value};

pub const SYSTEM_PROMPT: &str = "\
You answer questions about an educational synthetic blood-panel demo. \
NOT MEDICAL ADVICE. This is an educational software demo that uses entirely synthetic (made-up) lab values and illustrative reference ranges. \
It does not diagnose, screen for or treat anything. Do not enter real patient data. Talk to a qualified clinician about real lab results. \
You are advisory and read-only. You never interpret results medically, never write files, and never change anything. \
A human approves every draft. Use only the facts JSON. Keep the wording 'not medical advice'. If you are unsure, say so.";

fn sample_snapshot() -> Result<Value, AiError> {
    let visits = load_panels("sample").map_err(ai_access::msg_err)?;
    let mut pipe = PanelPipeline::new().map_err(ai_access::msg_err)?;
    pipe.run(&visits).map_err(ai_access::msg_err)?;
    Ok(pipe.snapshot())
}

pub fn list_panels() -> Value {
    match sample_snapshot() {
        Ok(snap) => {
            let mut rows = Vec::new();
            if let Some(patients) = snap.get("patients").and_then(|x| x.as_object()) {
                for (pid, recs) in patients {
                    if let Some(arr) = recs.as_array() {
                        for r in arr {
                            rows.push(json!({
                                "patient": pid,
                                "date": r.get("date"),
                                "sex": r.get("sex"),
                            }));
                        }
                    }
                }
            }
            json!({"panels": rows, "synthetic": true, "disclaimer": DISCLAIMER})
        }
        Err(e) => json!({"error": e.to_string()}),
    }
}

pub fn get_panel(patient: &str, visit: Option<&str>) -> Value {
    match sample_snapshot() {
        Ok(snap) => {
            let recs = snap
                .get("patients")
                .and_then(|p| p.get(patient))
                .cloned()
                .unwrap_or(Value::Null);
            let filtered = if let (Some(v), Some(arr)) = (visit, recs.as_array()) {
                Value::Array(
                    arr.iter()
                        .filter(|r| r.get("date").and_then(|d| d.as_str()) == Some(v))
                        .cloned()
                        .collect(),
                )
            } else {
                recs
            };
            json!({
                "patient": patient,
                "visit": visit,
                "records": filtered,
                "disclaimer": DISCLAIMER,
                "synthetic": true,
            })
        }
        Err(e) => json!({"error": e.to_string()}),
    }
}

pub fn glyph_wiring() -> Value {
    let ws = parse_workspace_text(WORKSPACE_TEXT);
    json!({
        "glyphs": ws.glyphs.iter().map(|g| json!({
            "toolbox": g.toolbox,
            "oname": g.oname,
            "ident": g.ident,
            "command": g.command,
        })).collect::<Vec<_>>(),
        "connections": ws.connections.iter().map(|c| json!({
            "out_id": c.out_id,
            "out_port": c.out_port,
            "in_id": c.in_id,
            "in_port": c.in_port,
        })).collect::<Vec<_>>(),
        "path": "lsource -> lderived -> lflag -> ldelta/lsummary -> lchart",
        "disclaimer": DISCLAIMER,
    })
}

pub fn chart_data(patient: Option<&str>) -> Value {
    match sample_snapshot() {
        Ok(snap) => {
            let patients = if let Some(pid) = patient {
                json!({ pid: snap.get("patients").and_then(|p| p.get(pid)).cloned().unwrap_or(Value::Null) })
            } else {
                snap.get("patients").cloned().unwrap_or(Value::Null)
            };
            json!({
                "analytes": snap.get("analytes"),
                "patients": patients,
                "disclaimer": DISCLAIMER,
                "synthetic": true,
            })
        }
        Err(e) => json!({"error": e.to_string()}),
    }
}

pub fn narrate_facts(patient: &str, visit: Option<&str>) -> Value {
    let panel = get_panel(patient, visit);
    json!({
        "patient": patient,
        "visit": visit,
        "panel": panel,
        "glyph_path": glyph_wiring(),
        "narration_hint": "Describe where each synthetic value sits relative to its illustrative range and how it moved since the previous visit. Keep NOT MEDICAL ADVICE.",
        "disclaimer": DISCLAIMER,
    })
}

pub fn explain_chart(patient: &str, visit: Option<&str>) -> Value {
    json!({
        "patient": patient,
        "visit": visit,
        "elements": {
            "range_bar": "Shaded band is the illustrative reference range; the marker is this visit's value. The view spans 50% of the range width beyond each limit.",
            "status": "Status is always spelled out as below range, within range, or above range. Colour is only a hint.",
            "near_edge": "Near edge of range means the value is within range but inside the margin fraction of the range width from a limit.",
            "sparkline": "Trend across visits plots position in the reference range for visits up to the selected one.",
            "change": "Change vs previous uses a ±2% band treated as steady. First visit has no previous value.",
            "fixture_labels": "SYNTH-A, SYNTH-B and SYNTH-C are fictional ids. Dates are arbitrary. Values are computer-generated.",
        },
        "series": chart_data(Some(patient)),
        "disclaimer": DISCLAIMER,
    })
}

pub fn fixture_labels() -> Value {
    json!({
        "patients": [
            {"id": "SYNTH-A", "sex": "F", "note": "Fictional series. Glucose values were chosen to drift upward across visits."},
            {"id": "SYNTH-B", "sex": "M", "note": "Fictional series. Hemoglobin values were chosen to drift downward across visits."},
            {"id": "SYNTH-C", "sex": "F", "note": "Fictional series. One potassium value was chosen to sit above the illustrative range."},
        ],
        "synthetic": true,
        "disclaimer": DISCLAIMER,
    })
}

pub fn registry() -> ToolRegistry {
    let mut reg = ToolRegistry::default();
    let _ = reg.register(Tool::read_only(
        "list_panels",
        "List synthetic panels. Read-only.",
        json!({"type": "object", "properties": {}}),
        |_| Ok(list_panels()),
    ));
    let _ = reg.register(Tool::read_only(
        "get_panel",
        "Read one synthetic panel. Read-only.",
        json!({"type": "object", "properties": {"patient": {"type": "string"}, "visit": {"type": "string"}}, "required": ["patient"]}),
        |args| {
            let p = args.get("patient").and_then(|v| v.as_str()).unwrap_or("");
            let visit = args.get("visit").and_then(|v| v.as_str());
            Ok(get_panel(p, visit))
        },
    ));
    let _ = reg.register(Tool::read_only(
        "glyph_wiring",
        "Read glyph registration and workspace connections. Read-only.",
        json!({"type": "object", "properties": {}}),
        |_| Ok(glyph_wiring()),
    ));
    let _ = reg.register(Tool::read_only(
        "chart_data",
        "Read chart snapshot data for synthetic patients. Read-only.",
        json!({"type": "object", "properties": {"patient": {"type": "string"}}}),
        |args| {
            let p = args.get("patient").and_then(|v| v.as_str());
            Ok(chart_data(p))
        },
    ));
    let _ = reg.register(Tool::read_only(
        "narrate_panel",
        "Facts for narrating a visualized synthetic panel and the glyph path that produced it. Read-only.",
        json!({"type": "object", "properties": {"patient": {"type": "string"}, "visit": {"type": "string"}}, "required": ["patient"]}),
        |args| {
            let p = args.get("patient").and_then(|v| v.as_str()).unwrap_or("");
            let visit = args.get("visit").and_then(|v| v.as_str());
            Ok(narrate_facts(p, visit))
        },
    ));
    let _ = reg.register(Tool::read_only(
        "explain_chart",
        "Explain chart elements, series, and fixture labels. Read-only.",
        json!({"type": "object", "properties": {"patient": {"type": "string"}, "visit": {"type": "string"}}, "required": ["patient"]}),
        |args| {
            let p = args.get("patient").and_then(|v| v.as_str()).unwrap_or("");
            let visit = args.get("visit").and_then(|v| v.as_str());
            Ok(explain_chart(p, visit))
        },
    ));
    let _ = reg.register(Tool::read_only(
        "fixture_labels",
        "Read fictional fixture labels. Read-only.",
        json!({"type": "object", "properties": {}}),
        |_| Ok(fixture_labels()),
    ));
    reg
}

fn draft(
    cfg: &AiConfig,
    backend: &dyn ChatBackend,
    kind: &str,
    facts: Value,
) -> Result<Proposal, AiError> {
    if !cfg.enabled {
        return Err(AiError::Disabled);
    }
    let user = format!(
        "Write a short answer for a person. Use only these facts:\n{facts}\n\
         Keep NOT MEDICAL ADVICE. Do not interpret results medically."
    );
    let reg = registry();
    let turn = run_chat(
        backend,
        &reg,
        &cfg.model,
        SYSTEM_PROMPT,
        &user,
        facts,
        kind,
        None,
        &cfg.secrets(),
    )?;
    let mut proposal = turn.proposal;
    proposal.applied = false;
    proposal.requires_human_approval = true;
    Ok(proposal)
}

pub fn advise_narrate(
    cfg: &AiConfig,
    patient: &str,
    visit: Option<&str>,
    backend: &dyn ChatBackend,
) -> Result<Proposal, AiError> {
    if !cfg.enabled {
        return Err(AiError::Disabled);
    }
    draft(cfg, backend, "narrate_panel", narrate_facts(patient, visit))
}

pub fn advise_explain(
    cfg: &AiConfig,
    patient: &str,
    visit: Option<&str>,
    backend: &dyn ChatBackend,
) -> Result<Proposal, AiError> {
    if !cfg.enabled {
        return Err(AiError::Disabled);
    }
    draft(cfg, backend, "explain_chart", explain_chart(patient, visit))
}

pub fn load_config() -> Result<AiConfig, AiError> {
    AiConfig::from_env()
}

fn live(cfg: &AiConfig) -> Result<ai_access::backend::OpenAiCompatible, AiError> {
    ai_access::backend::OpenAiCompatible::new(
        cfg.base_url.clone(),
        cfg.credential().map(|s| s.to_string()),
        cfg.allow_remote,
    )
}

pub fn proposal_json(p: &Proposal) -> String {
    serde_json::to_string(p).unwrap_or_else(|_| "{}".into())
}

pub fn narrate_live(cfg: &AiConfig, patient: &str, visit: Option<&str>) -> Result<String, AiError> {
    let backend = live(cfg)?;
    Ok(proposal_json(&advise_narrate(
        cfg, patient, visit, &backend,
    )?))
}

pub fn explain_live(cfg: &AiConfig, patient: &str, visit: Option<&str>) -> Result<String, AiError> {
    let backend = live(cfg)?;
    Ok(proposal_json(&advise_explain(
        cfg, patient, visit, &backend,
    )?))
}

pub fn mcp_stdio(cfg: &AiConfig) -> Result<(), AiError> {
    if !cfg.enabled {
        return Err(AiError::Disabled);
    }
    ai_access::mcp::stdio_loop(&registry())
}

pub fn serve(cfg: &AiConfig) -> Result<(), AiError> {
    if !cfg.enabled {
        return Err(AiError::Disabled);
    }
    cfg.validate()?;
    let token = cfg
        .http_token()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ai_access::msg_err("refusing to listen without BLOOD_PANEL_DEMO_AI_HTTP_TOKEN")
        })?
        .to_string();
    let backend = Arc::new(ai_access::backend::OpenAiCompatible::new(
        cfg.base_url.clone(),
        cfg.credential().map(|s| s.to_string()),
        cfg.allow_remote,
    )?);
    let state = Arc::new(ai_access::server::AppState {
        registry: registry(),
        token_hash: ai_access::server::token_hash(&token),
        backend,
        model: cfg.model.clone(),
        system: SYSTEM_PROMPT.into(),
        audit: ai_access::audit::AuditLog::new(&cfg.audit_path, cfg.secrets()),
        secrets: cfg.secrets(),
    });
    let rt = tokio::runtime::Runtime::new().map_err(|e| ai_access::msg_err(e.to_string()))?;
    rt.block_on(ai_access::server::serve(cfg, state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_access::backend::MockBackend;

    fn enabled() -> AiConfig {
        let mut cfg = AiConfig::disabled();
        cfg.enabled = true;
        cfg.base_url = "http://127.0.0.1:9/v1".into();
        cfg.model = "mock".into();
        cfg.http_bind = "127.0.0.1:9".into();
        cfg
    }

    #[test]
    fn mock_features_keep_notice() {
        let cfg = enabled();
        let backend =
            MockBackend::new("Draft for an educator. NOT MEDICAL ADVICE. A person reviews it.");
        let narrate = advise_narrate(&cfg, "SYNTH-A", None, &backend).unwrap();
        assert!(narrate.requires_human_approval);
        assert!(!narrate.applied);
        let blob = narrate.facts.to_string();
        assert!(blob.contains("SYNTH-A"));
        assert!(blob.contains("lsource"));
        assert!(blob.contains("NOT MEDICAL ADVICE"));
        let explain = advise_explain(&cfg, "SYNTH-B", None, &backend).unwrap();
        assert!(explain.facts.to_string().contains("range_bar"));
        assert!(explain.draft.contains("NOT MEDICAL ADVICE"));
        let off = AiConfig::disabled();
        assert!(matches!(
            advise_narrate(&off, "SYNTH-A", None, &backend).unwrap_err(),
            AiError::Disabled
        ));
    }

    #[test]
    fn mcp_tools_are_read_only() {
        let reg = registry();
        let listed = reg.list();
        assert!(listed.iter().all(|t| t["read_only"] == true));
        let names: Vec<_> = listed
            .iter()
            .filter_map(|t| t["name"].as_str().map(|s| s.to_string()))
            .collect();
        for need in [
            "list_panels",
            "get_panel",
            "glyph_wiring",
            "chart_data",
            "narrate_panel",
            "explain_chart",
            "fixture_labels",
        ] {
            assert!(names.iter().any(|n| n == need), "{need}");
        }
        let v = reg.call("glyph_wiring", json!({})).unwrap();
        assert!(v.to_string().contains("lchart"));
    }
}
