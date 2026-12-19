// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Run the saved Cantata workspace once per visit. Glyph registration and
//! workspace wiring match Python `runtime.py` / `glyphs.py`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde_json::{Map, Value};

use crate::glyphs::{make_glyph, Glyph, GLYPH_NAMES};
use crate::panels::Visit;
use crate::workspace::{
    parse_command, parse_workspace_path, parse_workspace_text, restore, NativeOperatorRegistry,
    Workspace,
};

pub const TOOLBOX: &str = "LABS";
pub const WORKSPACE_TEXT: &str = include_str!("../../../../blood_panel_demo/data/lab_panel.wk");

pub fn workspace_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../blood_panel_demo/data/lab_panel.wk")
}

pub fn build_registry() -> NativeOperatorRegistry {
    let mut reg = NativeOperatorRegistry::new();
    for oname in GLYPH_NAMES {
        reg.register(TOOLBOX, oname);
    }
    reg
}

pub struct PanelPipeline {
    pub ws: Workspace,
    glyphs: HashMap<String, Box<dyn Glyph>>,
    source_id: String,
    chart_id: String,
    pub visits: usize,
}

impl PanelPipeline {
    pub fn new() -> Result<Self, String> {
        Self::from_text(WORKSPACE_TEXT)
    }

    pub fn from_path(path: &Path) -> Result<Self, String> {
        let hws = parse_workspace_path(path)?;
        Self::from_parsed(hws)
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        Self::from_parsed(parse_workspace_text(text))
    }

    fn from_parsed(hws: crate::workspace::HistoricalWorkspace) -> Result<Self, String> {
        let _reg = build_registry();
        let ws = restore(&hws);
        let mut glyphs: HashMap<String, Box<dyn Glyph>> = HashMap::new();
        let mut sources = Vec::new();
        let mut sinks = Vec::new();
        for node in ws.nodes.values() {
            let oname = node.oname.to_ascii_lowercase();
            if node.toolbox.to_ascii_uppercase() != TOOLBOX
                || !GLYPH_NAMES.contains(&oname.as_str())
            {
                return Err(format!(
                    "unsupported glyph in workspace: {}:{}",
                    node.toolbox, oname
                ));
            }
            let params = parse_command(&node.command).1;
            let g = make_glyph(&oname, params)?;
            if oname == "lsource" {
                sources.push(node.id.clone());
            }
            if oname == "lchart" {
                sinks.push(node.id.clone());
            }
            glyphs.insert(node.id.clone(), g);
        }
        if sources.len() != 1 || sinks.len() != 1 {
            return Err("workspace needs exactly one lsource and one lchart glyph".into());
        }
        Ok(Self {
            ws,
            glyphs,
            source_id: sources.remove(0),
            chart_id: sinks.remove(0),
            visits: 0,
        })
    }

    pub fn snapshot(&self) -> Value {
        self.glyphs
            .get(&self.chart_id)
            .and_then(|g| g.as_chart_ref())
            .map(|c| c.snapshot())
            .unwrap_or(Value::Null)
    }

    pub fn push(&mut self, visit: &Visit) -> Result<(), String> {
        self.push_value(&visit.to_value())
    }

    pub fn push_value(&mut self, visit: &Value) -> Result<(), String> {
        if let Some(src) = self
            .glyphs
            .get_mut(&self.source_id)
            .and_then(|g| g.as_source())
        {
            src.current = Some(visit.clone());
        }
        self.ws.reset();
        let glyphs = &mut self.glyphs;
        self.ws.run(|node, inputs| {
            let g = glyphs
                .get_mut(&node.id)
                .ok_or_else(|| format!("missing glyph {}", node.id))?;
            g.step(inputs)
        })?;
        self.visits += 1;
        Ok(())
    }

    pub fn run(&mut self, visits: &[Visit]) -> Result<usize, String> {
        for v in visits {
            self.push(v)?;
        }
        Ok(self.visits)
    }
}

pub fn params_from_map(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[allow(dead_code)]
fn _keep() {
    let _ = IndexMap::<String, Value>::new();
}
