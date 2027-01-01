//! 指示書から crate ごとの Windows の束縛を作り直し、作業木との食い違いを確かめる道具。

use std::path::Path;
use std::process::ExitCode;

const INSTRUCTIONS: &[&str] = &[
    "areka",
    "areka.dev",
    "areka-actor.dev",
    "areka-emo-atlas",
    "areka-emo-present",
    "areka-emo-text",
    "areka-emo-text.dev",
    "areka-emo-text.font_face4",
    "areka-input",
    "areka-placement",
    "areka-reactor",
    "areka-reactor.dev",
    "areka-runtime",
    "areka-runtime.dev",
    "areka-session",
    "areka-shiori-client",
    "areka-shiori-client.dev",
    "areka-shiori-host",
    "areka-shiori-host-ipc",
    "areka-shiori-makoto-testdll",
    "areka-shiori-testdll",
    "areka-shiori-testdll-loadu",
    "areka-shiori-testdll-v4",
    "areka-update",
    "areka-user-data",
    "bindings-api-guard-fixture",
    "crash-report-kit",
    "dola",
    "flele",
    "flele.dev",
    "flele.uncalled",
    "flele.wma",
    "pilot.dev",
    "real-run-kit",
    "wintf",
    "wintf.dev",
    "wintf.display_config",
    "wintf-winmsg-executor",
];

const INSTRUCTION_DIR: &str = "crates/tool-bindings/src";
const CHECK_DIR: &str = "target/tool-bindings-check";

#[derive(Debug, PartialEq)]
enum Mode {
    Generate(Vec<&'static str>),
    Check(Vec<&'static str>),
}

fn parse_args(args: &[String]) -> Result<Mode, String> {
    if args.first().map(String::as_str) == Some("--check") {
        if args.len() > 1 {
            return Err("--check takes no instruction names".to_string());
        }
        return Ok(Mode::Check(INSTRUCTIONS.to_vec()));
    }
    if args.is_empty() {
        return Ok(Mode::Generate(INSTRUCTIONS.to_vec()));
    }
    args.iter()
        .map(|arg| {
            INSTRUCTIONS
                .iter()
                .copied()
                .find(|name| *name == arg)
                .ok_or_else(|| format!("unknown instruction: {arg}"))
        })
        .collect::<Result<_, _>>()
        .map(Mode::Generate)
}

fn out_path(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("--out "))
        .map(str::trim)
}

fn rewrite_out(text: &str, out: &str) -> Option<String> {
    out_path(text)?;
    Some(
        text.split_inclusive('\n')
            .map(|line| {
                if line.trim().starts_with("--out ") {
                    let ending = &line[line.trim_end_matches(['\r', '\n']).len()..];
                    format!("--out {out}{ending}")
                } else {
                    line.to_string()
                }
            })
            .collect(),
    )
}

// io::Error's Display is OS-localized text; terminal output must stay ASCII.
fn io_error_text(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(code) => format!("{:?} (os error {code})", e.kind()),
        None => format!("{:?}", e.kind()),
    }
}

fn instruction_path(name: &str) -> String {
    format!("{INSTRUCTION_DIR}/{name}.txt")
}

fn generate(names: &[&str]) {
    for name in names {
        let path = instruction_path(name);
        windows_bindgen::bindgen(["--etc", &path]);
        println!("generated: {name}");
    }
}

fn check(names: &[&str]) -> Result<usize, String> {
    std::fs::create_dir_all(CHECK_DIR)
        .map_err(|e| format!("cannot create {CHECK_DIR}: {}", io_error_text(&e)))?;
    let mut drift = 0;
    for name in names {
        let path = instruction_path(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {path}: {}", io_error_text(&e)))?;
        let committed = out_path(&text).ok_or_else(|| format!("no --out line in {path}"))?;
        let temp_out = format!("{CHECK_DIR}/{name}.rs");
        let temp_instruction = format!("{CHECK_DIR}/{name}.txt");
        let rewritten =
            rewrite_out(&text, &temp_out).ok_or_else(|| format!("no --out line in {path}"))?;
        std::fs::write(&temp_instruction, rewritten)
            .map_err(|e| format!("cannot write {temp_instruction}: {}", io_error_text(&e)))?;
        let _ = std::fs::remove_file(&temp_out);
        windows_bindgen::bindgen(["--etc", &temp_instruction]);
        let fresh = std::fs::read(&temp_out)
            .map_err(|e| format!("cannot read {temp_out}: {}", io_error_text(&e)))?;
        if std::fs::read(committed).ok().as_deref() != Some(fresh.as_slice()) {
            println!("drift: {name} -> {committed}");
            drift += 1;
        }
    }
    Ok(drift)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match parse_args(&args) {
        Ok(mode) => mode,
        Err(message) => {
            eprintln!("error: {message}");
            eprintln!("usage: tool-bindings [--check | <name>...]");
            eprintln!("names: {}", INSTRUCTIONS.join(" "));
            return ExitCode::from(2);
        }
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if let Err(e) = std::env::set_current_dir(&root) {
        eprintln!(
            "error: cannot enter workspace root {}: {}",
            root.display(),
            io_error_text(&e)
        );
        return ExitCode::from(2);
    }
    match mode {
        Mode::Generate(names) => {
            generate(&names);
            ExitCode::SUCCESS
        }
        Mode::Check(names) => match check(&names) {
            Ok(0) => {
                println!("bindings check: {} instructions, no drift", names.len());
                ExitCode::SUCCESS
            }
            Ok(drift) => {
                println!(
                    "bindings check: {drift} of {} instructions drifted",
                    names.len()
                );
                ExitCode::FAILURE
            }
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::from(2)
            }
        },
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
