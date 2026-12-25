//! 副手続きと引数を読み、順に動かして、終わり方を決める。

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use crate::ascii::{os_error, to_ascii};
use crate::diff;
use crate::error::SurveyError;
use crate::io::{read_utf8, relative_path, write_replacing};
use crate::report::Report;
use crate::summary::render_measure;
use crate::workspace;

const USAGE: &str = "\
usage: crate-survey measure [--out <path>] [--baseline <path>]
       crate-survey --help

measure   count the structure of the workspace crates and write the detail file
  --out <path>       detail file (default: <workspace root>/target/crate-survey/survey.json)
  --baseline <path>  earlier detail file to compare with

exit codes: 0 success, 2 usage error, 3 measurement error
";

/// 終わり方。値は終了コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Success = 0,
    Usage = 2,
    Failed = 3,
}

enum Command {
    Help,
    Measure(MeasureArgs),
}

#[derive(Default)]
struct MeasureArgs {
    out: Option<PathBuf>,
    baseline: Option<PathBuf>,
}

/// 実行ファイルの名前を除いた引数を読んで動かす。相対のパスは `current_dir` から読む。
pub fn run(
    args: &[OsString],
    current_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let text = match parse(args) {
        Ok(Command::Help) => Ok(USAGE.to_owned()),
        Ok(Command::Measure(args)) => measure(&args, current_dir),
        Err(reason) => {
            complain(&format!("{reason}\n\n{USAGE}"), err);
            return Exit::Usage;
        }
    };
    match text.and_then(|text| print(&text, out)) {
        Ok(()) => Exit::Success,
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
        _ => Err(format!("unknown subcommand: {}", name.display())),
    }
}

fn parse_measure(args: &[OsString]) -> Result<MeasureArgs, String> {
    let mut parsed = MeasureArgs::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (name, slot) = match arg.to_str() {
            Some(name @ "--out") => (name, &mut parsed.out),
            Some(name @ "--baseline") => (name, &mut parsed.baseline),
            _ => return Err(unknown_argument(arg)),
        };
        let value = args.next().filter(|value| is_value(value));
        let value = value.ok_or_else(|| format!("{name} needs a value"))?;
        if slot.replace(value.into()).is_some() {
            return Err(format!("{name} is given twice"));
        }
    }
    Ok(parsed)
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
