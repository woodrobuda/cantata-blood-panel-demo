// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Minimal Cantata workspace parser and executor matching the Python
//! `HistoricalWorkspaceParser` / `WorkspaceExecutor` path used by this demo.
//! Glyph registration uses toolbox LABS and the same port lists as `glyphs.py`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value};

#[derive(Clone, Debug)]
pub struct HistoricalGlyph {
    pub toolbox: String,
    pub oname: String,
    pub name: String,
    pub ident: i64,
    pub x: i64,
    pub y: i64,
    pub variables: String,
    pub command: String,
}

#[derive(Clone, Debug)]
pub struct HistoricalConnection {
    pub out_id: i64,
    pub out_port: String,
    pub in_id: i64,
    pub in_port: String,
}

#[derive(Clone, Debug, Default)]
pub struct HistoricalWorkspace {
    pub glyphs: Vec<HistoricalGlyph>,
    pub connections: Vec<HistoricalConnection>,
}

pub fn parse_workspace_text(text: &str) -> HistoricalWorkspace {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = HistoricalWorkspace::default();
    let mut i = 0;
    let mut mode: Option<&str> = None;
    let conn_re = Regex::new(r"^\d+:").unwrap();
    while i < lines.len() {
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() {
            continue;
        }
        if line == "#GlyphBegin" || line == "#ConnectionBegin" {
            mode = Some(if line.contains("Glyph") {
                "glyph"
            } else {
                "connection"
            });
            continue;
        }
        if line == "#ConnectionEnd" || line == "#GlyphEnd" {
            mode = None;
            continue;
        }
        if line.starts_with('#')
            && !line.starts_with("#Annotations")
            && !line.starts_with("#Variables")
        {
            continue;
        }
        if line.starts_with("Glyph:") {
            let q: Vec<&str> = line.splitn(9, ':').collect();
            if q.len() >= 8 && !is_signed_int(q[3]) && is_signed_int(q[4]) {
                if let (Ok(ident), Ok(x), Ok(y)) = (q[4].parse(), q[5].parse(), q[6].parse()) {
                    out.glyphs.push(HistoricalGlyph {
                        toolbox: q[1].into(),
                        oname: q[2].into(),
                        name: if q[3].is_empty() {
                            q[2].into()
                        } else {
                            q[3].into()
                        },
                        ident,
                        x,
                        y,
                        variables: q[7].into(),
                        command: q.get(8).copied().unwrap_or("").into(),
                    });
                    continue;
                }
            }
            let p: Vec<&str> = line.splitn(9, ':').collect();
            if p.len() >= 8 {
                let rest = if p.len() == 8 {
                    p[7]
                } else {
                    // splitn keeps remainder in last field when using splitn(9)
                    p.get(7).copied().unwrap_or("")
                };
                let command = if p.len() > 8 {
                    format!("{}:{}", p[7], p[8])
                } else {
                    rest.to_string()
                };
                // Explicit historical form: Glyph:TB:ONAME:ID:X:Y:VARS:COMMAND
                if let (Ok(ident), Ok(x), Ok(y)) = (p[3].parse(), p[4].parse(), p[5].parse()) {
                    out.glyphs.push(HistoricalGlyph {
                        toolbox: p[1].into(),
                        oname: p[2].into(),
                        name: p[2].into(),
                        ident,
                        x,
                        y,
                        variables: p[6].into(),
                        command: if p.len() > 7 {
                            p[7..].join(":")
                        } else {
                            command
                        },
                    });
                }
            }
            continue;
        }
        if line.starts_with("Connection:") || (mode == Some("connection") && conn_re.is_match(line))
        {
            let s = line.strip_prefix("Connection:").unwrap_or(line);
            let p: Vec<&str> = s.split(':').collect();
            if p.len() >= 4 {
                if let (Ok(out_id), Ok(in_id)) = (p[0].parse(), p[2].parse()) {
                    out.connections.push(HistoricalConnection {
                        out_id,
                        out_port: p[1].into(),
                        in_id,
                        in_port: p[3].into(),
                    });
                }
            }
        }
    }
    out
}

fn is_signed_int(s: &str) -> bool {
    let t = s.strip_prefix('-').unwrap_or(s);
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
}

pub fn parse_workspace_path(path: &Path) -> Result<HistoricalWorkspace, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Ok(parse_workspace_text(&text))
}

pub fn parse_command(command: &str) -> (Vec<String>, Map<String, Value>) {
    if command.trim().is_empty() {
        return (vec![], Map::new());
    }
    let toks = shell_split(command);
    let mut program = String::new();
    let mut args = Vec::new();
    let mut started = false;
    for t in toks {
        if !started && !t.starts_with('-') {
            program = Path::new(&t)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&t)
                .to_string();
            started = true;
            continue;
        }
        started = true;
        args.push(t);
    }
    let mut params = Map::new();
    let mut i = 0;
    let num_re = Regex::new(r"^-\d*\.?\d+([eE][-+]?\d+)?$").unwrap();
    while i < args.len() {
        let t = &args[i];
        if t.starts_with('-') {
            let k = t.trim_start_matches('-').to_string();
            let nxt = args.get(i + 1);
            if let Some(n) = nxt {
                if !n.starts_with('-') || num_re.is_match(n) {
                    params.insert(k, literal_eval(n));
                    i += 2;
                    continue;
                }
            }
            params.insert(k, Value::Bool(true));
            i += 1;
        } else {
            i += 1;
        }
    }
    let programs = if program.is_empty() {
        vec![]
    } else {
        vec![program]
    };
    (programs, params)
}

fn literal_eval(v: &str) -> Value {
    if v == "True" {
        return Value::Bool(true);
    }
    if v == "False" {
        return Value::Bool(false);
    }
    if v == "None" {
        return Value::Null;
    }
    if let Ok(i) = v.parse::<i64>() {
        return json_num_i(i);
    }
    if let Ok(f) = v.parse::<f64>() {
        return serde_json::json!(f);
    }
    Value::String(v.to_string())
}

fn json_num_i(i: i64) -> Value {
    serde_json::json!(i)
}

fn shell_split(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars = command.chars();
    let mut quote: Option<char> = None;
    for c in chars {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[derive(Clone, Debug)]
pub struct PortVal {
    pub dav: bool,
    pub data: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub toolbox: String,
    pub oname: String,
    pub command: String,
    pub inputs: IndexMap<String, PortVal>,
    pub outputs: IndexMap<String, PortVal>,
    pub modified: bool,
}

pub struct Workspace {
    pub nodes: IndexMap<String, Node>,
    pub connections: Vec<HistoricalConnection>,
}

impl Workspace {
    pub fn reset(&mut self) {
        for n in self.nodes.values_mut() {
            n.modified = true;
            for p in n.inputs.values_mut().chain(n.outputs.values_mut()) {
                p.dav = false;
                p.data = None;
            }
        }
    }

    pub fn run<F>(&mut self, mut execute: F) -> Result<(), String>
    where
        F: FnMut(&Node, &IndexMap<String, Value>) -> Result<IndexMap<String, Value>, String>,
    {
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 10_000 {
                return Err("workspace stalled".into());
            }
            let ready: Vec<String> = self
                .nodes
                .iter()
                .filter(|(_, n)| n.modified && n.inputs.values().all(|p| p.dav))
                .filter(|(id, n)| {
                    n.inputs.keys().all(|port| {
                        self.connections.iter().all(|c| {
                            if c.in_id.to_string() != **id || c.in_port != *port {
                                return true;
                            }
                            self.nodes
                                .get(&c.out_id.to_string())
                                .map(|src| !src.modified)
                                .unwrap_or(true)
                        })
                    })
                })
                .map(|(id, _)| id.clone())
                .collect();
            if ready.is_empty() {
                break;
            }
            for id in ready {
                let node = self.nodes.get(&id).unwrap().clone();
                let mut vals = IndexMap::new();
                for (k, p) in &node.inputs {
                    if p.dav {
                        if let Some(v) = &p.data {
                            vals.insert(k.clone(), v.clone());
                        }
                    }
                }
                let result = execute(&node, &vals)?;
                {
                    let n = self.nodes.get_mut(&id).unwrap();
                    n.modified = false;
                    for (name, val) in result {
                        n.outputs.insert(
                            name,
                            PortVal {
                                dav: true,
                                data: Some(val),
                            },
                        );
                    }
                }
                let published: Vec<(String, Value)> = self
                    .nodes
                    .get(&id)
                    .unwrap()
                    .outputs
                    .iter()
                    .filter(|(_, p)| p.dav)
                    .filter_map(|(k, p)| p.data.clone().map(|d| (k.clone(), d)))
                    .collect();
                let out_id: i64 = id.parse().unwrap_or(0);
                for (port, val) in published {
                    for c in &self.connections {
                        if c.out_id == out_id && c.out_port == port {
                            if let Some(dst) = self.nodes.get_mut(&c.in_id.to_string()) {
                                dst.inputs.insert(
                                    c.in_port.clone(),
                                    PortVal {
                                        dav: true,
                                        data: Some(val.clone()),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        let unresolved: Vec<_> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.modified)
            .map(|(id, _)| id.clone())
            .collect();
        if !unresolved.is_empty() {
            return Err(format!(
                "workspace stalled; unresolved nodes: {unresolved:?}"
            ));
        }
        Ok(())
    }
}

pub fn restore(hws: &HistoricalWorkspace) -> Workspace {
    let mut nodes = IndexMap::new();
    for g in &hws.glyphs {
        nodes.insert(
            g.ident.to_string(),
            Node {
                id: g.ident.to_string(),
                toolbox: g.toolbox.clone(),
                oname: g.oname.clone(),
                command: g.command.clone(),
                inputs: IndexMap::new(),
                outputs: IndexMap::new(),
                modified: true,
            },
        );
    }
    for c in &hws.connections {
        if let Some(n) = nodes.get_mut(&c.out_id.to_string()) {
            n.outputs.entry(c.out_port.clone()).or_insert(PortVal {
                dav: false,
                data: None,
            });
        }
        if let Some(n) = nodes.get_mut(&c.in_id.to_string()) {
            n.inputs.entry(c.in_port.clone()).or_insert(PortVal {
                dav: false,
                data: None,
            });
        }
    }
    Workspace {
        nodes,
        connections: hws.connections.clone(),
    }
}

pub struct NativeOperatorRegistry {
    ops: HashSet<(String, String)>,
}

impl NativeOperatorRegistry {
    pub fn new() -> Self {
        Self {
            ops: HashSet::new(),
        }
    }

    pub fn register(&mut self, toolbox: &str, oname: &str) {
        self.ops
            .insert((toolbox.to_ascii_uppercase(), oname.to_ascii_lowercase()));
    }

    pub fn resolve(&self, toolbox: &str, oname: &str) -> bool {
        self.ops
            .contains(&(toolbox.to_ascii_uppercase(), oname.to_ascii_lowercase()))
    }

    /// Unbound operators raise, matching Python `build_registry`.
    pub fn call_unbound(&self, toolbox: &str, oname: &str) -> Result<(), String> {
        if self.resolve(toolbox, oname) {
            Err(format!(
                "{}:{oname} must be bound to a stateful glyph instance",
                toolbox.to_ascii_uppercase()
            ))
        } else {
            Err(format!("no native operator for {toolbox}:{oname}"))
        }
    }
}

impl Default for NativeOperatorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
fn _keep_hashmap() {
    let _ = HashMap::<String, String>::new();
}
