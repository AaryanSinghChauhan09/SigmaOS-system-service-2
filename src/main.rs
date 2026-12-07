// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-system-service-2 — service lifecycle ops tool.

use std::process::ExitCode;
use system_service_2 as lib;

fn usage() -> ! {
    eprintln!("usage: sigmaos-system-service-2 <cmd> [args]");
    eprintln!("  status <unit>                 is-active + is-enabled + is-failed");
    eprintln!("  <op> <unit> [--dry-run]       run lifecycle op");
    eprintln!("    ops: start stop restart reload reload-or-restart");
    eprintln!("         enable disable mask unmask try-restart try-reload-or-restart");
    eprintln!("  check <op> <unit>             precondition check only");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
    }
    let dry = args.iter().any(|a| a == "--dry-run" || a == "-n");
    let positional: Vec<&String> = args[2..]
        .iter()
        .filter(|a| a.as_str() != "--dry-run" && a.as_str() != "-n")
        .collect();

    match args[1].as_str() {
        "status" if positional.len() == 1 => {
            let u = positional[0];
            println!("unit: {u}");
            println!(
                "  active: {}",
                lib::is_active(u).unwrap_or_else(|| "unknown".into())
            );
            println!(
                "  enabled: {}",
                lib::is_enabled(u).unwrap_or_else(|| "unknown".into())
            );
            println!("  failed: {}", lib::is_failed(u));
            ExitCode::SUCCESS
        }
        "check" if positional.len() == 2 => {
            let Some(op) = lib::Op::parse(positional[0]) else {
                eprintln!("error: unknown op {}", positional[0]);
                return ExitCode::FAILURE;
            };
            match lib::precheck(op, positional[1]) {
                Ok(()) => {
                    println!("ok: {} {}", op.verb(), positional[1]);
                    ExitCode::SUCCESS
                }
                Err(r) => {
                    eprintln!("precheck failed: {r}");
                    ExitCode::FAILURE
                }
            }
        }
        op_name => {
            let Some(op) = lib::Op::parse(op_name) else {
                usage();
            };
            if positional.len() != 1 {
                usage();
            }
            let unit = positional[0].as_str();
            // Precheck unless try-* (those are no-ops when inactive anyway).
            if !matches!(op, lib::Op::TryRestart | lib::Op::TryReloadOrRestart) {
                if let Err(r) = lib::precheck(op, unit) {
                    eprintln!("precheck failed: {r}");
                    return ExitCode::FAILURE;
                }
            }
            let r = lib::run_op(op, unit, dry);
            if dry {
                println!("dry-run: {}", r.stdout);
                return ExitCode::SUCCESS;
            }
            print!("{}", r.stdout);
            eprint!("{}", r.stderr);
            match r.verified_active {
                Some(true) => println!("verified: {unit} is active"),
                Some(false) => {
                    eprintln!("warning: {unit} did not reach active state");
                    return ExitCode::FAILURE;
                }
                None => {}
            }
            if r.success {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
