//! 見張りと受け口を、実機で測る道具。

use std::path::PathBuf;
use std::process::ExitCode;

use areka_session::boot_guard::facts;

const USAGE: &str = "usage:
  guard_facts hold <profile-dir>
  guard_facts ask <profile-dir> [--count N] [--archive]
  guard_facts ask <profile-dir> --close
  guard_facts crash <profile-dir>
  guard_facts name <path>";

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Some(true) => ExitCode::SUCCESS,
        Some(false) => ExitCode::FAILURE,
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// 引数が正しくなければ None。
fn run(args: Vec<std::ffi::OsString>) -> Option<bool> {
    let [verb, path, options @ ..] = args.as_slice() else {
        return None;
    };
    let path = PathBuf::from(path);
    let (mut close, mut archive, mut count) = (false, false, None);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match option.to_str()? {
            "--close" => close = true,
            "--archive" => archive = true,
            "--count" => count = Some(options.next()?.to_str()?.parse().ok().filter(|n| *n > 0)?),
            _ => return None,
        }
    }
    let bare = !close && !archive && count.is_none();
    Some(match verb.to_str()? {
        "hold" if bare => facts::hold(&path),
        "crash" if bare => facts::crash(&path),
        "name" if bare => facts::name(&path),
        "ask" if !(close && (archive || count.is_some())) => {
            facts::ask(&path, close, count.unwrap_or(1), archive)
        }
        _ => return None,
    })
}
