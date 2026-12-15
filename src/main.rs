#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-im - input method CLI (fcitx5 backend).
//!
//! Usage:
//!   sigmaos-im status      # running? + methods
//!   sigmaos-im methods     # configured input methods
//!   sigmaos-im addons      # addon conf files
//!   sigmaos-im dirs        # config search dirs
//!   sigmaos-im validate    # profile findings

use fcitx5 as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str).unwrap_or("status") {
        "status" => {
            println!("running: {}", lib::running());
            let ims = lib::input_methods();
            println!("input methods: {}", ims.join(", "));
            if let Some((p, prof)) = lib::load_profile() {
                println!("profile: {}", p.display());
                println!("groups: {}", prof.groups.len());
            }
            ExitCode::SUCCESS
        }
        "methods" | "list" => {
            for m in lib::input_methods() {
                println!("{m}");
            }
            ExitCode::SUCCESS
        }
        "addons" => {
            for d in lib::config_dirs() {
                for a in lib::addon_files(&d) {
                    println!("{a}");
                }
            }
            ExitCode::SUCCESS
        }
        "dirs" => {
            for d in lib::config_dirs() {
                println!(
                    "{}{}",
                    d.display(),
                    if d.exists() { "" } else { " (absent)" }
                );
            }
            ExitCode::SUCCESS
        }
        "validate" => match lib::load_profile() {
            Some((p, prof)) => {
                let v = lib::validate(&prof);
                if v.is_empty() {
                    println!("{}: OK", p.display());
                    ExitCode::SUCCESS
                } else {
                    for w in &v {
                        println!("WARN {w}");
                    }
                    ExitCode::FAILURE
                }
            }
            None => {
                println!("no fcitx5 profile found");
                ExitCode::SUCCESS
            }
        },
        _ => {
            eprintln!("usage: sigmaos-im <status|methods|addons|dirs|validate>");
            ExitCode::from(2)
        }
    }
}
