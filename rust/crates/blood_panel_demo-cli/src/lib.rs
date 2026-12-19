// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! CLI: blood_panel_demo [--csv FILE] [--patient ID] [--no-server] [--json]

use blood_panel_demo::fmtutil::python_indent1;
use blood_panel_demo::panels::load_panels;
use blood_panel_demo::report::format_report;
use blood_panel_demo::runtime::PanelPipeline;
use blood_panel_demo::DISCLAIMER;
use clap::{Arg, ArgAction, Command};

pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    fn out(code: i32, stdout: impl Into<String>) -> Self {
        Self {
            code,
            stdout: stdout.into(),
            stderr: String::new(),
        }
    }
    fn err(code: i32, stderr: impl Into<String>) -> Self {
        Self {
            code,
            stdout: String::new(),
            stderr: stderr.into(),
        }
    }
}

pub fn command() -> Command {
    Command::new("blood_panel_demo")
        .about(format!(
            "Educational synthetic blood-panel viewer on Cantata glyphs. {DISCLAIMER}"
        ))
        .arg(
            Arg::new("csv")
                .long("csv")
                .default_value("sample")
                .help("'sample' (built-in synthetic data) or a SYNTHETIC panel CSV. Never use real patient data."),
        )
        .arg(
            Arg::new("patient")
                .long("patient")
                .help("limit the text report to one patient id"),
        )
        .arg(
            Arg::new("port")
                .long("port")
                .value_parser(clap::value_parser!(u16))
                .default_value("8766")
                .help("viewer port on 127.0.0.1"),
        )
        .arg(
            Arg::new("no-server")
                .long("no-server")
                .action(ArgAction::SetTrue)
                .help("print the text report and exit"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("print the full analysis as JSON and exit"),
        )
}

pub fn invoke(args: &[String]) -> Outcome {
    if args.first().map(String::as_str) == Some("ai") {
        return ai_dispatch(&args[1..]);
    }
    let mut argv = vec!["blood_panel_demo".to_string()];
    argv.extend(args.iter().cloned());
    let matches = match command().try_get_matches_from(&argv) {
        Ok(m) => m,
        Err(e) => {
            let code = if e.kind() == clap::error::ErrorKind::DisplayHelp
                || e.kind() == clap::error::ErrorKind::DisplayVersion
            {
                0
            } else {
                2
            };
            let text = e.to_string();
            return if code == 0 {
                Outcome::out(0, text)
            } else {
                Outcome::err(2, text)
            };
        }
    };
    let csv = matches
        .get_one::<String>("csv")
        .cloned()
        .unwrap_or_else(|| "sample".into());
    let patient = matches.get_one::<String>("patient").cloned();
    let port = *matches.get_one::<u16>("port").unwrap_or(&8766);
    let no_server = matches.get_flag("no-server");
    let json = matches.get_flag("json");

    let visits = match load_panels(&csv) {
        Ok(v) => v,
        Err(e) => return Outcome::err(2, format!("error: {e}\n")),
    };
    if let Some(pid) = &patient {
        if !visits.iter().any(|v| v.patient == *pid) {
            return Outcome::err(2, format!("error: unknown patient {pid:?}\n"));
        }
    }
    let mut pipe = match PanelPipeline::new() {
        Ok(p) => p,
        Err(e) => return Outcome::err(2, format!("error: {e}\n")),
    };
    if let Err(e) = pipe.run(&visits) {
        return Outcome::err(2, format!("error: {e}\n"));
    }
    let mut stderr = String::new();
    if csv != "sample" {
        stderr
            .push_str("WARNING: use synthetic data only; do not load real patient information.\n");
    }
    let snap = pipe.snapshot();
    if json {
        return Outcome {
            code: 0,
            stdout: format!("{}\n", python_indent1(&snap)),
            stderr,
        };
    }
    let stdout = format!("{}\n", format_report(&snap, patient.as_deref()));
    if no_server {
        return Outcome {
            code: 0,
            stdout,
            stderr,
        };
    }
    let _ = port;
    Outcome {
        code: 0,
        stdout,
        stderr,
    }
}

pub fn run_server_if_needed(args: &[String], outcome: &Outcome) -> Outcome {
    if outcome.code != 0 {
        return Outcome {
            code: outcome.code,
            stdout: outcome.stdout.clone(),
            stderr: outcome.stderr.clone(),
        };
    }
    if args.first().map(String::as_str) == Some("ai") {
        return Outcome {
            code: outcome.code,
            stdout: outcome.stdout.clone(),
            stderr: outcome.stderr.clone(),
        };
    }
    let mut argv = vec!["blood_panel_demo".to_string()];
    argv.extend(args.iter().cloned());
    let Ok(matches) = command().try_get_matches_from(&argv) else {
        return Outcome {
            code: outcome.code,
            stdout: outcome.stdout.clone(),
            stderr: outcome.stderr.clone(),
        };
    };
    let no_server = matches.get_flag("no-server");
    let json = matches.get_flag("json");
    if no_server || json {
        return Outcome {
            code: outcome.code,
            stdout: outcome.stdout.clone(),
            stderr: outcome.stderr.clone(),
        };
    }
    let csv = matches
        .get_one::<String>("csv")
        .cloned()
        .unwrap_or_else(|| "sample".into());
    let port = *matches.get_one::<u16>("port").unwrap_or(&8766);
    let visits = load_panels(&csv).unwrap();
    let mut pipe = PanelPipeline::new().unwrap();
    pipe.run(&visits).unwrap();
    let snap = pipe.snapshot();
    print!("{}", outcome.stdout);
    if !outcome.stdout.ends_with('\n') {
        println!();
    }
    eprint!("{}", outcome.stderr);
    if let Err(e) = blood_panel_demo::server::serve_blocking(snap, port) {
        return Outcome::err(1, format!("{e}\n"));
    }
    Outcome::out(0, "")
}

fn ai_dispatch(args: &[String]) -> Outcome {
    #[cfg(not(feature = "ai"))]
    {
        let _ = args;
        Outcome::err(
            2,
            "AI is disabled in this build (cargo feature `ai` is off). Nothing is listening.\n",
        )
    }
    #[cfg(feature = "ai")]
    {
        ai_on(args)
    }
}

#[cfg(feature = "ai")]
fn ai_on(args: &[String]) -> Outcome {
    let cfg = match blood_panel_demo_ai::load_config() {
        Ok(c) => c,
        Err(e) => return Outcome::err(2, format!("{e}\n")),
    };
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    if !cfg.enabled && cmd != "status" {
        return Outcome::err(
            2,
            "AI is disabled (BLOOD_PANEL_DEMO_AI is off and no config enables it). Nothing is listening.\n",
        );
    }
    fn show<E: std::fmt::Display>(result: Result<String, E>) -> Outcome {
        match result {
            Ok(body) => Outcome::out(0, format!("{body}\n")),
            Err(e) => Outcome::err(2, format!("{e}\n")),
        }
    }
    match cmd {
        "status" => Outcome::out(
            0,
            format!(
                "{{\"enabled\":{},\"listening\":false}}\n",
                if cfg.enabled { "true" } else { "false" }
            ),
        ),
        "serve" => match blood_panel_demo_ai::serve(&cfg) {
            Ok(()) => Outcome::out(0, ""),
            Err(e) => Outcome::err(2, format!("{e}\nNothing is listening.\n")),
        },
        "mcp" => match blood_panel_demo_ai::mcp_stdio(&cfg) {
            Ok(()) => Outcome::out(0, ""),
            Err(e) => Outcome::err(2, format!("{e}\nNothing is listening.\n")),
        },
        "narrate" => {
            let patient = args.get(1).map(String::as_str).unwrap_or("SYNTH-A");
            show(blood_panel_demo_ai::narrate_live(&cfg, patient, None))
        }
        "explain" => {
            let patient = args.get(1).map(String::as_str).unwrap_or("SYNTH-A");
            show(blood_panel_demo_ai::explain_live(&cfg, patient, None))
        }
        _ => Outcome::err(
            2,
            "usage: blood_panel_demo ai status|narrate|explain|mcp|serve\n",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_has_notice() {
        let h = invoke(&["--help".into()]);
        assert_eq!(h.code, 0);
        assert!(h.stdout.contains("NOT MEDICAL ADVICE"), "{}", h.stdout);
    }

    #[test]
    fn ai_off_does_not_listen() {
        let o = invoke(&["ai".into(), "serve".into()]);
        assert_ne!(o.code, 0);
        let blob = format!("{}{}", o.stdout, o.stderr);
        assert!(
            blob.contains("Nothing is listening") || blob.contains("disabled"),
            "{blob}"
        );
    }

    #[test]
    fn cli_report_and_json() {
        let o = invoke(&["--no-server".into()]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert!(o.stdout.contains("NOT MEDICAL ADVICE"));
        assert!(o.stdout.contains("SYNTH-B"));
        assert!(o.stdout.trim_end().ends_with("Not medical advice."));
        let j = invoke(&["--json".into()]);
        assert_eq!(j.code, 0);
        let v: serde_json::Value = serde_json::from_str(&j.stdout).unwrap();
        assert!(v["patients"]["SYNTH-A"].is_array());
        let c = invoke(&["--no-server".into(), "--patient".into(), "SYNTH-C".into()]);
        assert!(!c.stdout.contains("SYNTH-A"));
    }

    #[test]
    fn cli_rejects_bad_input() {
        let a = invoke(&[
            "--csv".into(),
            "/no/such/file.csv".into(),
            "--no-server".into(),
        ]);
        assert_ne!(a.code, 0);
        let b = invoke(&[
            "--patient".into(),
            "REAL-PERSON".into(),
            "--no-server".into(),
        ]);
        assert_ne!(b.code, 0);
    }
}
