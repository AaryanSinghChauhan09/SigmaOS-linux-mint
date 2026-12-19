// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-linux-mint — SigmaOS-linux-mint for SigmaOS.

use std::env;
use std::path::PathBuf;
use std::process::{exit, Command};

const CANDIDATES: &[&str] = &["SigmaOS-linux-mint"];

fn which(prog: &str) -> Option<PathBuf> {
    for dir in env::split_paths(&env::var_os("PATH")?) {
        let cand = dir.join(prog);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn pick() -> Option<PathBuf> {
    CANDIDATES.iter().find_map(|c| which(c))
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-linux-mint <command> [args]");
    eprintln!("commands:");
    eprintln!("  list      candidate applications and install status");
    eprintln!("  launch    launch first available app (args after -- pass through)");
    eprintln!("  status    detection status");
    exit(2);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "list" => {
            for c in CANDIDATES {
                match which(c) {
                    Some(p) => println!("  = {c} ({})", p.display()),
                    None => println!("  - {c}"),
                }
            }
        }
        "status" => match pick() {
            Some(p) => println!("sigmaos-linux-mint: ready — {}", p.display()),
            None => {
                eprintln!(
                    "sigmaos-linux-mint: no backing application found; install one of: {}",
                    CANDIDATES.join(", ")
                );
                exit(1);
            }
        },
        "launch" => {
            let rest: Vec<String> = args
                .iter()
                .skip_while(|a| a.as_str() != "--")
                .skip(1)
                .cloned()
                .collect();
            match pick() {
                Some(p) => match Command::new(&p).args(&rest).status() {
                    Ok(s) => exit(s.code().unwrap_or(1)),
                    Err(e) => {
                        eprintln!("sigmaos-linux-mint: failed to launch {}: {e}", p.display());
                        exit(1);
                    }
                },
                None => {
                    eprintln!("sigmaos-linux-mint: no backing application found");
                    exit(1);
                }
            }
        }
        other => {
            eprintln!("sigmaos-linux-mint: unknown command: {other}");
            usage();
        }
    }
}
