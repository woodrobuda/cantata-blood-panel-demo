// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//
//! Runtime configuration. Secrets are never included in Debug output.

use std::fs;
use std::path::{Path, PathBuf};

use crate::backend::endpoint_allowed;
use crate::error::{msg_err, AiError};

#[derive(Clone)]
pub struct AiConfig {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    credential: Option<String>,
    pub allow_remote: bool,
    pub audit_path: PathBuf,
    pub http_bind: String,
    http_token: Option<String>,
}

impl std::fmt::Debug for AiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiConfig")
            .field("enabled", &self.enabled)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field(
                "credential",
                &self.credential.as_ref().map(|_| "[REDACTED]"),
            )
            .field("allow_remote", &self.allow_remote)
            .field("audit_path", &self.audit_path)
            .field("http_bind", &self.http_bind)
            .field(
                "http_token",
                &self.http_token.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

impl AiConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            base_url: String::new(),
            model: String::new(),
            credential: None,
            allow_remote: false,
            audit_path: PathBuf::new(),
            http_bind: "127.0.0.1:8765".into(),
            http_token: None,
        }
    }

    /// `BLOOD_PANEL_DEMO_AI=off` (or unset) disables the layer. `on` enables it.
    pub fn from_env() -> Result<Self, AiError> {
        let flag = std::env::var("BLOOD_PANEL_DEMO_AI").unwrap_or_default();
        let enabled = matches!(flag.as_str(), "on" | "1" | "true" | "TRUE");
        if std::env::var("BLOOD_PANEL_DEMO_AI_CONFIG").is_ok() && flag.is_empty() {
            return Self::from_file(Path::new(
                &std::env::var("BLOOD_PANEL_DEMO_AI_CONFIG").unwrap(),
            ));
        }
        if !enabled {
            return Ok(Self::disabled());
        }
        let base_url = std::env::var("BLOOD_PANEL_DEMO_AI_BASE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:11434/v1".into());
        let model = std::env::var("BLOOD_PANEL_DEMO_AI_MODEL").unwrap_or_else(|_| "local".into());
        let allow_remote = matches!(
            std::env::var("BLOOD_PANEL_DEMO_AI_ALLOW_REMOTE")
                .unwrap_or_default()
                .as_str(),
            "1" | "true" | "on"
        );
        let credential = load_credential()?;
        let audit_path = std::env::var("BLOOD_PANEL_DEMO_AI_AUDIT")
            .map(PathBuf::from)
            .unwrap_or_default();
        let http_bind = std::env::var("BLOOD_PANEL_DEMO_AI_HTTP_BIND")
            .unwrap_or_else(|_| "127.0.0.1:8765".into());
        let http_token = std::env::var("BLOOD_PANEL_DEMO_AI_HTTP_TOKEN")
            .ok()
            .filter(|s| !s.is_empty());
        let cfg = Self {
            enabled: true,
            base_url,
            model,
            credential,
            allow_remote,
            audit_path,
            http_bind,
            http_token,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_file(path: &Path) -> Result<Self, AiError> {
        let text = fs::read_to_string(path).map_err(|e| msg_err(e.to_string()))?;
        let v: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| msg_err(e.to_string()))?;
        if std::env::var("BLOOD_PANEL_DEMO_AI").ok().as_deref() == Some("off") {
            return Ok(Self::disabled());
        }
        let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
        if !enabled {
            return Ok(Self::disabled());
        }
        let base_url = v
            .get("base_url")
            .and_then(|x| x.as_str())
            .unwrap_or("http://127.0.0.1:11434/v1")
            .to_string();
        let model = v
            .get("model")
            .and_then(|x| x.as_str())
            .unwrap_or("local")
            .to_string();
        let allow_remote = v
            .get("allow_remote")
            .and_then(|x| x.as_bool())
            .unwrap_or(false);
        let credential = if let Some(p) = v.get("credential_file").and_then(|x| x.as_str()) {
            Some(read_secret_file(Path::new(p))?)
        } else {
            load_credential()?
        };
        let audit_path = v
            .get("audit_log")
            .and_then(|x| x.as_str())
            .map(PathBuf::from)
            .unwrap_or_default();
        let http_bind = v
            .get("http_bind")
            .and_then(|x| x.as_str())
            .unwrap_or("127.0.0.1:8765")
            .to_string();
        let cfg = Self {
            enabled: true,
            base_url,
            model,
            credential,
            allow_remote,
            audit_path,
            http_bind,
            http_token: std::env::var("BLOOD_PANEL_DEMO_AI_HTTP_TOKEN").ok(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AiError> {
        if !self.enabled {
            return Ok(());
        }
        endpoint_allowed(&self.base_url, self.allow_remote)?;
        if !is_loopback_bind(&self.http_bind) {
            return Err(msg_err(
                "AI HTTP server binds to loopback only; refusing a non-loopback address",
            ));
        }
        Ok(())
    }

    pub fn credential(&self) -> Option<&str> {
        self.credential.as_deref()
    }

    pub fn http_token(&self) -> Option<&str> {
        self.http_token.as_deref()
    }

    pub fn secrets(&self) -> Vec<String> {
        let mut s = Vec::new();
        if let Some(k) = &self.credential {
            if !k.is_empty() {
                s.push(k.clone());
            }
        }
        if let Some(t) = &self.http_token {
            if !t.is_empty() {
                s.push(t.clone());
            }
        }
        s
    }
}

fn load_credential() -> Result<Option<String>, AiError> {
    if let Ok(k) = std::env::var("BLOOD_PANEL_DEMO_AI_CREDENTIAL") {
        if !k.is_empty() {
            return Ok(Some(k));
        }
    }
    if let Ok(p) = std::env::var("BLOOD_PANEL_DEMO_AI_CREDENTIAL_FILE") {
        return Ok(Some(read_secret_file(Path::new(&p))?));
    }
    Ok(None)
}

fn read_secret_file(path: &Path) -> Result<String, AiError> {
    let key = fs::read_to_string(path).map_err(|e| msg_err(e.to_string()))?;
    Ok(key.trim().to_string())
}

pub fn is_loopback_bind(addr: &str) -> bool {
    let host = addr.rsplit_once(':').map(|(h, _)| h).unwrap_or(addr);
    let host = host.trim_matches(['[', ']']);
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_secret() {
        let cfg = AiConfig {
            enabled: true,
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: "local".into(),
            credential: Some("secret-value-here".into()),
            allow_remote: false,
            audit_path: PathBuf::from("a.jsonl"),
            http_bind: "127.0.0.1:9".into(),
            http_token: Some("tok-secret".into()),
        };
        let s = format!("{cfg:?}");
        assert!(!s.contains("secret-value-here"));
        assert!(!s.contains("tok-secret"));
        assert!(s.contains("[REDACTED]"));
    }

    #[test]
    fn refuses_non_loopback_bind() {
        let mut cfg = AiConfig::disabled();
        cfg.enabled = true;
        cfg.base_url = "http://127.0.0.1:11434/v1".into();
        cfg.http_bind = "0.0.0.0:9".into();
        assert!(cfg.validate().is_err());
    }
}
