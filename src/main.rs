//! Aurora — terminal beautifier and animator.
//!
//! Entry point: parse args, dispatch to the right subcommand handler.

mod anim;
mod cli;
mod config;
mod engine;
mod env;
mod parser;
mod patterns;
mod pty;
mod rules;
mod runloop;
mod shell;
mod theme;

use anyhow::Result;
use clap::Parser;
use cli::{AllowlistAction, Cli, Command};

fn main() {
    let exit_code = match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("aurora: {e}");
            1
        }
    };
    std::process::exit(exit_code);
}

fn run() -> Result<i32> {
    let cli = Cli::parse();
    match cli.command {
        Command::Wrap(args) => wrap(args),
        Command::Init { shell } => {
            print!("{}", shell::init_script(shell));
            Ok(0)
        }
        Command::Allowlist { action } => allowlist(action),
        Command::Demo => {
            demo();
            Ok(0)
        }
    }
}

fn wrap(args: cli::WrapArgs) -> Result<i32> {
    if args.argv.is_empty() {
        anyhow::bail!("`aurora wrap` requires a command after `--`");
    }

    // Strip a leading `--` if the user passed one explicitly (clap usually
    // consumes it, but be defensive).
    let argv: Vec<String> = if args.argv[0] == "--" {
        args.argv[1..].to_vec()
    } else {
        args.argv
    };

    if argv.is_empty() {
        anyhow::bail!("`aurora wrap` requires a command after `--`");
    }

    // Fast-path bypass: if the user said --no-color or the env says so, exec
    // the child directly. Zero PTY overhead.
    if args.no_color || matches!(env::colorize_mode(), env::ColorizeMode::Bypass) {
        let mut cmd = std::process::Command::new(&argv[0]);
        cmd.args(&argv[1..]);
        let status = cmd.status()?;
        return Ok(status.code().unwrap_or(1));
    }

    // Load config file (silently uses defaults if missing/invalid).
    let _cfg = config::Config::load();

    // Theme: currently all names resolve to `auto` (ANSI-slot theme that
    // adapts to the terminal's active palette). The name-to-theme hook is
    // kept for forward compatibility with future user-defined themes.
    let theme = theme::Theme::by_name(&args.theme);

    runloop::run(argv, theme)
}

fn allowlist(action: AllowlistAction) -> Result<i32> {
    use std::fs;
    let path = shell::allowlist_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let current = if path.exists() {
        fs::read_to_string(&path).unwrap_or_default()
    } else {
        String::new()
    };
    let mut entries: Vec<String> = current
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            // Parse `"name" = true` style.
            l.strip_prefix('"')
                .and_then(|s| s.split('"').next())
                .map(|s| s.to_string())
        })
        .collect();
    match action {
        AllowlistAction::Add { cmd } => {
            if !entries.contains(&cmd) {
                entries.push(cmd);
            }
        }
        AllowlistAction::Remove { cmd } => {
            entries.retain(|c| c != &cmd);
        }
        AllowlistAction::List => {
            for e in &entries {
                println!("{e}");
            }
            return Ok(0);
        }
    }
    let body: String = entries
        .iter()
        .map(|e| format!("\"{e}\" = true\n"))
        .collect();
    fs::write(&path, body)?;
    Ok(0)
}

fn demo() {
    let theme = theme::auto();
    let rules = rules::RuleSet::for_command("demo");
    let lines = [
        "INFO: aurora is starting up at 2026-04-08T12:34:56Z",
        "Compiling aurora v0.1.0 (/Users/you/Desktop/aurora)",
        "  src/main.rs:42:15: error: cannot find value `foo` in this scope",
        "warning: unused variable `bar` in src/lib.rs:101",
        "Traceback (most recent call last):",
        "  File \"/path/to/script.py\", line 17, in <module>",
        "    raise ValueError(\"something went wrong\")",
        "ValueError: something went wrong",
        "thread 'main' panicked at src/main.rs:88:9",
        "[1/4] Building target...",
        "[BUILD] linking aurora",
        "[ERROR] failed to link: undefined symbol",
        "Finished release [optimized] target(s) in 12.34s",
        "fetched 1.2 MB from https://crates.io/api/v1/crates/aurora",
        "GET /api/users 200 OK in 42ms",
        "POST /api/login 401 Unauthorized in 8ms",
        "POST /api/payments 500 Internal Server Error in 1.5s",
        "connected to 192.168.1.42:5432",
        "session id: 7c3f8b2a-1d4e-4a9f-b8c7-3e2d1f0a9b8c",
        "commit a3b1c4d5e6f7890 — initial release",
    ];
    let mut out = Vec::new();
    println!("\x1b[1maurora demo\x1b[0m — theme: {}", theme.name);
    println!();
    for line in lines {
        out.clear();
        engine::colorize_line(line, &rules, &theme, &mut out);
        out.push(b'\n');
        std::io::Write::write_all(&mut std::io::stdout(), &out).ok();
    }
}
