// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//
//! Append-only audit log. Entries are redacted before they are written.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

use crate::error::{msg_err, AiError};
use crate::redact::redact;

pub struct AuditLog {
    path: std::path::PathBuf,
    secrets: Vec<String>,
}

impl AuditLog {
    pub fn new(path: impl AsRef<Path>, secrets: Vec<String>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            secrets,
        }
    }

    pub fn record(&self, event: &str, fields: Value) -> Result<(), AiError> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| msg_err(e.to_string()))?;
            }
        }
        let preview = fields.to_string();
        let redacted = redact(&preview, &self.secrets);
        let line = json!({
            "ts": utc_now(),
            "event": event,
            "redacted": serde_json::from_str::<Value>(&redacted).unwrap_or(Value::String(redacted)),
        });
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| msg_err(e.to_string()))?;
        writeln!(f, "{line}").map_err(|e| msg_err(e.to_string()))?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let tod = secs % 86400;
    let h = tod / 3600;
    let m = (tod % 3600) / 60;
    let s = tod % 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    if mo <= 2 {
        y += 1;
    }
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}
