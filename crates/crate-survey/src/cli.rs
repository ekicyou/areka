//! 副手続きと引数を読み、順に動かして、終わり方を決める。

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use crate::ascii::{os_error, to_ascii};
use crate::diff;
use crate::error::SurveyError;
use crate::gate::{self, Verdict};
use crate::io::{read_utf8, relative_path, write_replacing};
use crate::limits;
use crate::report::Report;
use crate::summary::{render_gate, render_measure};
use crate::workspace;

const USAGE: &str = "\
usage: crate-survey measure [--out <path>] [--baseline <path>]
       crate-survey gate [--limits <path>]
       crate-survey --help

measure   count the structure of the workspace crates and write the detail file
  --out <path>       detail file (default: <workspace root>/target/crate-survey/survey.json)
  --baseline <path>  earlier detail file to compare with

gate      measure again and compare with the limits table; writes no file
  --limits <path>    limits table (default: <workspace root>/crates/crate-survey/limits.toml)

exit codes: 0 success, 1 a limit is exceeded, 2 usage error,
            3 measurement or limits table error
";

/// 終わり方。値は終了コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Success = 0,
    /// 上限を超えた行がある。
    GateFailed = 1,
    Usage = 2,
    Failed = 3,
}

enum Command {
    Help,
    Measure(MeasureArgs),
    Gate(GateArgs),
}

#[derive(Default)]
struct MeasureArgs {
    out: Option<PathBuf>,
    baseline: Option<PathBuf>,
}

#[derive(Default)]
struct GateArgs {
    limits: Option<PathBuf>,
}

/// 実行ファイルの名前を除いた引数を読んで動かす。相対のパスは `current_dir` から読む。
pub fn run(
    args: &[OsString],
    current_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let done = match parse(args) {
        Ok(Command::Help) => Ok((USAGE.to_owned(), Exit::Success)),
        Ok(Command::Measure(args)) => measure(&args, current_dir).map(|text| (text, Exit::Success)),
        Ok(Command::Gate(args)) => gate(&args, current_dir),
        Err(reason) => {
            complain(&format!("{reason}\n\n{USAGE}"), err);
            return Exit::Usage;
        }
    };
    match done.and_then(|(text, exit)| print(&text, out).map(|()| exit)) {
        Ok(exit) => exit,
        Err(error) => fail(&error, err),
    }
}

/// 失敗を標準エラーに出す。
pub fn fail(error: &SurveyError, err: &mut dyn Write) -> Exit {
    complain(&format!("{error}\n"), err);
    Exit::Failed
}

fn complain(text: &str, err: &mut dyn Write) {
    // 標準エラーにも書けなければ、伝える先が無い。終了コードだけで伝える。
    let _ = err.write_all(to_ascii(&format!("crate-survey: error: {text}")).as_bytes());
}

fn print(text: &str, out: &mut dyn Write) -> Result<(), SurveyError> {
    (out.write_all(text.as_bytes()))
        .and_then(|()| out.flush())
        .map_err(|error| SurveyError::Stdout {
            reason: os_error(&error),
        })
}

/// 誤りは、使い方の誤りの理由。
fn parse(args: &[OsString]) -> Result<Command, String> {
    let (name, rest) = args.split_first().ok_or("no subcommand")?;
    match name.to_str() {
        Some("--help") => match rest.first() {
            None => Ok(Command::Help),
            Some(extra) => Err(unknown_argument(extra)),
        },
        Some("measure") => parse_measure(rest).map(Command::Measure),
        Some("gate") => parse_gate(rest).map(Command::Gate),
        _ => Err(format!("unknown subcommand: {}", name.display())),
    }
}

fn parse_measure(args: &[OsString]) -> Result<MeasureArgs, String> {
    let mut parsed = MeasureArgs::default();
    let paths = &mut [
        ("--out", &mut parsed.out),
        ("--baseline", &mut parsed.baseline),
    ];
    read_paths(args, paths)?;
    Ok(parsed)
}

fn parse_gate(args: &[OsString]) -> Result<GateArgs, String> {
    let mut parsed = GateArgs::default();
    read_paths(args, &mut [("--limits", &mut parsed.limits)])?;
    Ok(parsed)
}

/// 引数を全部、`(名前, 入れ先)` の並びに当てはめる。
fn read_paths(args: &[OsString], paths: &mut [(&str, &mut Option<PathBuf>)]) -> Result<(), String> {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let known = paths.iter_mut().find(|(name, _)| arg == *name);
        let (name, slot) = known.ok_or_else(|| unknown_argument(arg))?;
        let value = args.next().filter(|value| is_value(value));
        let value = value.ok_or_else(|| format!("{name} needs a value"))?;
        if slot.replace(value.into()).is_some() {
            return Err(format!("{name} is given twice"));
        }
    }
    Ok(())
}

/// 次の引数の名前を、値に取り違えない。
fn is_value(arg: &OsStr) -> bool {
    !arg.is_empty() && !arg.as_encoded_bytes().starts_with(b"--")
}

fn unknown_argument(arg: &OsStr) -> String {
    format!("unknown argument: {}", arg.display())
}

/// 測って細部のファイルを書き、要約の文を返す。
fn measure(args: &MeasureArgs, current_dir: &Path) -> Result<String, SurveyError> {
    // 出力先と同じファイルでもよいように、書く前に全部読む。
    let baseline = args.baseline.as_deref();
    let baseline = baseline
        .map(|given| read_baseline(given, current_dir))
        .transpose()?;
    let workspace = workspace::load(current_dir)?;
    let (mut report, _) = crate::measure(&workspace)?;
    report.diff = baseline.map(|before| diff::compare(&before, &report));

    let default = || workspace.root.join("target/crate-survey/survey.json");
    let given = args.out.clone().unwrap_or_else(default);
    let path = current_dir.join(&given);
    write_replacing(&path, report.to_json().as_bytes())?;
    let detail = shown_path(&workspace.root, &path, &given);
    Ok(render_measure(&report, &detail))
}

/// 測り直して表と比べ、結果の文と終わり方を返す。
fn gate(args: &GateArgs, current_dir: &Path) -> Result<(String, Exit), SurveyError> {
    let workspace = workspace::load(current_dir)?;
    let default = || workspace.root.join("crates/crate-survey/limits.toml");
    let given = args.limits.clone().unwrap_or_else(default);
    let path = current_dir.join(&given);
    let crates: Vec<&str> = workspace.packages.iter().map(|p| p.name.as_str()).collect();
    let table = read_utf8(&path)
        .map_err(|reason| vec![reason.to_string()])
        .and_then(|text| limits::parse(&text, &crates))
        .map_err(|faults| SurveyError::Limits {
            path: shown_path(&workspace.root, &path, &given),
            faults,
        })?;

    let (report, names) = crate::measure(&workspace)?;
    let results = gate::judge(&report, &names, &table);
    let over = results.iter().any(|row| row.verdict == Verdict::Over);
    let exit = if over {
        Exit::GateFailed
    } else {
        Exit::Success
    };
    Ok((render_gate(&results), exit))
}

fn read_baseline(given: &Path, current_dir: &Path) -> Result<Report, SurveyError> {
    read_utf8(&current_dir.join(given))
        .map_err(|reason| reason.to_string())
        .and_then(|text| diff::parse_baseline(&text))
        .map_err(|reason| SurveyError::Baseline {
            path: given.display().to_string(),
            reason,
        })
}

/// ワークスペースの中なら根からの相対パス、外なら渡されたとおりの文。
fn shown_path(root: &Path, path: &Path, given: &Path) -> String {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            _ => plain.push(part),
        }
    }
    relative_path(root, &plain).unwrap_or_else(|| given.display().to_string())
}

#[cfg(test)]
#[path = "cli_test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cli_measure_tests.rs"]
mod measure_tests;

#[cfg(test)]
#[path = "cli_gate_tests.rs"]
mod gate_tests;
