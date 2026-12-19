// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let out = blood_panel_demo_cli::invoke(&argv);
    let started = blood_panel_demo_cli::run_server_if_needed(&argv, &out);
    if started.stdout.is_empty() && started.stderr.is_empty() && started.code == 0 {
        std::process::exit(0);
    }
    if started.stdout != out.stdout || started.stderr != out.stderr || started.code != out.code {
        print!("{}", started.stdout);
        eprint!("{}", started.stderr);
        std::process::exit(started.code);
    }
    print!("{}", out.stdout);
    if !out.stdout.is_empty() && !out.stdout.ends_with('\n') {
        println!();
    }
    eprint!("{}", out.stderr);
    std::process::exit(out.code);
}
